use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

const MAX_REQUEST_LINE: usize = 8 * 1024;
const MAX_HEADER_LINE: usize = 8 * 1024;
const MAX_HEADERS: usize = 100;
const MAX_REQUEST_BODY: usize = 1024 * 1024;
const MAX_SERVER_MET_BYTES: usize = MAX_REQUEST_BODY;
const SESSION_COOKIE: &str = "lphant_session";
const MAX_SESSIONS: usize = 64;
static SERVER_MET_UPLOAD_COUNTER: AtomicU64 = AtomicU64::new(0);
const LPHANT_LOGO_SVG: &str = include_str!("../assets/lphant-logo.svg");

/// Extracts a named cookie value from the raw `Cookie` header.
fn session_token(cookie: &str) -> Option<&str> {
    cookie.split(';').find_map(|part| {
        let (name, value) = part.trim().split_once('=')?;
        (name == SESSION_COOKIE).then_some(value.trim())
    })
}

/// Creates an unpredictable per-login token (16 random bytes from the OS,
/// hashed to hex) and records it in `WebState::sessions`.
fn issue_session(state: &Arc<RwLock<WebState>>) -> String {
    let token = random_token();
    let mut state = state
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if state.sessions.len() >= MAX_SESSIONS {
        state.sessions.remove(0);
    }
    state.sessions.push(token.clone());
    token
}

fn random_token() -> String {
    use std::io::Read;
    let mut bytes = [0u8; 16];
    let ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .is_ok();
    if !ok {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let seed = format!("{}-{nanos}-{:?}", std::process::id(), bytes);
        bytes = lphant_core::md4::md4(seed.as_bytes());
    }
    lphant_core::md5::md5_hex(&bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Network {
    #[default]
    Ed2k,
    Kad,
    Torrent,
}

impl Network {
    pub fn key(self) -> &'static str {
        match self {
            Self::Ed2k => "ed2k",
            Self::Kad => "kad",
            Self::Torrent => "torrent",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ed2k => "eDonkey",
            Self::Kad => "Kad",
            Self::Torrent => "Torrent",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "ed2k" | "edonkey" => Some(Self::Ed2k),
            "kad" | "kademlia" => Some(Self::Kad),
            "torrent" | "bittorrent" | "bt" => Some(Self::Torrent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadRow {
    pub name: String,
    pub size: u64,
    pub progress: u64,
    /// Current download speed in bytes/second.
    pub speed: u64,
    pub network: Network,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerRow {
    pub name: String,
    pub address: String,
    pub users: u32,
    pub files: u32,
    pub priority: u8,
    pub connected: bool,
    pub ping: Option<u32>,
    pub description: String,
}

/// One shared eDonkey file shown on `/files`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedRow {
    pub name: String,
    pub size: u64,
    pub hash: String,
    pub priority: u8,
    pub path: String,
    pub uploading: u32,
    pub waiting: u32,
}

/// eDonkey connection summary shown on the Server page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ed2kConnectionRow {
    /// True when an eDonkey service/direct connection is configured.
    pub active: bool,
    pub connected: bool,
    pub server_name: Option<String>,
    pub server_address: Option<String>,
    pub high_id: bool,
    pub client_id: Option<u32>,
    pub reconnects: u64,
    pub last_error: Option<String>,
}

/// One peer in the upload queue, as rendered on `/uploads`.
///
/// Mirrors the ed2k upload model (`UploadPeer` + `UploadSlot`): the peer
/// name, how many bytes it requested, how many were granted so far, and
/// whether it is `waiting` or `uploading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRow {
    pub peer_name: String,
    pub requested: u64,
    pub granted: u64,
    pub status: String,
    pub network: Network,
}

/// One search result shown by `/search` (eDonkey server or Kad keyword).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchRow {
    pub name: String,
    pub size: u64,
    pub hash: String,
    pub sources: u32,
}

/// Sort key available on `/search` (`size` or `availability`, i.e. sources).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SearchSort {
    Size,
    Availability,
}

impl SearchSort {
    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "size" => Some(Self::Size),
            "availability" | "sources" => Some(Self::Availability),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Size => "size",
            Self::Availability => "availability",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SortDir {
    #[default]
    Asc,
    Desc,
}

impl SortDir {
    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "asc" | "ascending" => Some(Self::Asc),
            "desc" | "descending" => Some(Self::Desc),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}

/// Ordering requested by the `/search` query string.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SearchOrder {
    sort: Option<SearchSort>,
    dir: SortDir,
}

impl SearchOrder {
    fn from_request(request: &Request) -> Self {
        let sort =
            request_param(request, &["sort", "order"]).and_then(|value| SearchSort::parse(&value));
        let dir = request_param(request, &["dir", "direction"])
            .and_then(|value| SortDir::parse(&value))
            .unwrap_or_default();
        Self { sort, dir }
    }

    /// Query string (starting with `?`) that reproduces this ordering, or an
    /// empty string when no sort was requested.
    fn query_string(self) -> String {
        match self.sort {
            Some(sort) => format!("?sort={}&dir={}", sort.key(), self.dir.key()),
            None => String::new(),
        }
    }
}

/// Kad node status shown by `/kad`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KadRow {
    pub addr: String,
    pub id: String,
    pub nodes: usize,
    pub value_keys: usize,
    pub error: Option<String>,
}

/// One BitTorrent torrent shown by `/bittorrent`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BtRow {
    pub id: usize,
    pub name: String,
    pub state: String,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub info_hash: String,
    pub download_bytes_per_sec: u64,
    pub upload_bytes_per_sec: u64,
    pub finished: bool,
}

pub struct WebState {
    pub version: String,
    pub downloads: Vec<DownloadRow>,
    pub servers: Vec<ServerRow>,
    pub ed2k_connection: Ed2kConnectionRow,
    pub shared_files: Vec<SharedRow>,
    pub uploads: Vec<UploadRow>,
    /// MD5 (uppercase hex) of the web password, matching the kernel's
    /// `RemotePassword` property.
    pub password: Option<String>,
    /// Active login session tokens accepted in `lphant_session` cookies.
    pub sessions: Vec<String>,
    pub config: Vec<(String, String)>,
    /// Types aligned with [`WebState::config`] (`int`, `bool`, `string[]`, ...).
    pub config_types: Vec<(String, String)>,
    pub kad: Option<KadRow>,
    pub bittorrent: Vec<BtRow>,
    pub ed2k_search_query: String,
    pub ed2k_search_results: Vec<SearchRow>,
    pub ed2k_search_error: Option<String>,
    pub kad_search_query: String,
    pub kad_search_results: Vec<SearchRow>,
    pub kad_search_error: Option<String>,
    /// Combined eDonkey + Kad search waiting for foreground commands.
    pub search_pending: bool,
    /// Unix control socket of the daemon that `POST /control` forwards
    /// commands to. `None` in the foreground, where commands are queued in
    /// [`WebState::pending_commands`] for the REPL loop. Kept as a plain
    /// path (instead of depending on the CLI crate) so `lphant-web` stays
    /// free of dependency cycles.
    pub control_socket: Option<PathBuf>,
    /// Foreground control commands waiting for the REPL loop.
    pub pending_commands: Vec<String>,
}

impl Default for WebState {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            downloads: Vec::new(),
            servers: Vec::new(),
            ed2k_connection: Ed2kConnectionRow::default(),
            shared_files: Vec::new(),
            uploads: Vec::new(),
            password: None,
            sessions: Vec::new(),
            config: Vec::new(),
            config_types: Vec::new(),
            kad: None,
            bittorrent: Vec::new(),
            ed2k_search_query: String::new(),
            ed2k_search_results: Vec::new(),
            ed2k_search_error: None,
            kad_search_query: String::new(),
            kad_search_results: Vec::new(),
            kad_search_error: None,
            search_pending: false,
            control_socket: None,
            pending_commands: Vec::new(),
        }
    }
}

impl WebState {
    /// Web controls are always available: daemon mode forwards to the
    /// control socket, foreground mode queues the command for the REPL
    /// loop (see [`WebState::take_commands`]).
    pub fn control_enabled(&self) -> bool {
        true
    }

    /// Drains commands queued by foreground `POST /control` requests.
    pub fn take_commands(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_commands)
    }
}

pub struct WebServer {
    listener: TcpListener,
    state: Arc<RwLock<WebState>>,
}

impl WebServer {
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self> {
        Ok(Self {
            listener: TcpListener::bind(addr)?,
            state: Arc::new(RwLock::new(WebState::default())),
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub fn state(&self) -> Arc<RwLock<WebState>> {
        Arc::clone(&self.state)
    }

    pub fn serve_once(&self) -> io::Result<()> {
        let (stream, _) = self.listener.accept()?;
        handle_connection(stream, &self.state)
    }

    pub fn serve_forever(&self) -> io::Result<()> {
        for stream in self.listener.incoming() {
            match stream {
                Ok(stream) => {
                    let state = Arc::clone(&self.state);
                    std::thread::spawn(move || {
                        let _ = handle_connection(stream, &state);
                    });
                }
                Err(_) => break,
            }
        }
        Ok(())
    }
}

struct Request {
    method: String,
    path: String,
    /// Raw query string (without `?`), kept for the amuleweb-style
    /// `?op=addelink&elink=...` / `?psw=...` parameters (1.09 parsed its
    /// variables from the query string).
    query: String,
    cookie: String,
    body: Vec<u8>,
}

pub fn handle_connection(mut stream: TcpStream, state: &Arc<RwLock<WebState>>) -> io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let request = match read_request(&mut stream) {
        Ok(Some(request)) => request,
        Ok(None) => return Ok(()),
        Err(_) => {
            return respond(
                &mut stream,
                400,
                "text/plain; charset=utf-8",
                "bad request\n",
            );
        }
    };

    if request.path == "/assets/lphant-logo.svg" {
        return respond(
            &mut stream,
            200,
            "image/svg+xml; charset=utf-8",
            LPHANT_LOGO_SVG,
        );
    }

    if let Some(location) = legacy_redirect_target(&request) {
        return redirect(&mut stream, &location, None);
    }

    let (stored_password, authenticated) = {
        let state = state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let stored_password = state.password.clone();
        let authenticated = stored_password.is_none()
            || session_token(&request.cookie)
                .is_some_and(|token| state.sessions.iter().any(|known| known == token));
        (stored_password, authenticated)
    };

    if is_login_path(&request.path) {
        // `Password` (3.51 form), `password` (clean form) or `psw` (1.09
        // logon template, submitted as a GET query parameter).
        let submitted = request_param(&request, &["Password", "psw"]);
        if let Some(password) = submitted {
            let candidate = lphant_core::md5::md5_hex(password.as_bytes());
            if stored_password
                .as_deref()
                .is_some_and(|stored| stored.eq_ignore_ascii_case(&candidate))
            {
                let token = issue_session(state);
                let cookie = format!("{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict");
                return redirect(&mut stream, "/", Some(&cookie));
            }
            return respond(
                &mut stream,
                200,
                "text/html; charset=utf-8",
                &render_login(true),
            );
        }
        // Already validated sessions skip the form (1.09 `m_ProcessLogonScreen`).
        if request.method == "GET" && authenticated {
            return redirect(&mut stream, "/", None);
        }
        return respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_login(request.method == "POST"),
        );
    }

    if request.path == "/logout" {
        if let Some(token) = session_token(&request.cookie) {
            state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .sessions
                .retain(|known| known != token);
        }
        return redirect(
            &mut stream,
            "/login",
            Some("lphant_session=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict"),
        );
    }

    if !authenticated {
        return redirect(&mut stream, "/login", None);
    }

    if request.path == "/servers/load-url" && request.method == "POST" {
        return handle_servers_load_url(&mut stream, &request, state);
    }
    if request.path == "/servers/load-file" && request.method == "POST" {
        return handle_servers_load_file(&mut stream, &request, state);
    }
    if request.path == "/status/username" && request.method == "POST" {
        return handle_status_username(&mut stream, &request, state);
    }

    // Add link: `POST /addlink` (clean form), `POST /DownloadsPage.asp`
    // with `op=addelink&elink=...` (3.51), or the 1.09 GET query form.
    let is_addelink =
        request_param(&request, &["op"]).is_some_and(|op| op.eq_ignore_ascii_case("addelink"));
    if (is_addlink_path(&request.path)
        || (is_downloads_path(&request.path) && (request.method == "POST" || is_addelink)))
        && (request.method == "POST" || is_addelink)
    {
        if let Some(link) = request_param(&request, &["elink"]) {
            let link = link.trim();
            if !link.is_empty() {
                const MAX_LINK_LEN: usize = 4096;
                if link.len() > MAX_LINK_LEN
                    || link.contains(['\r', '\n'])
                    || lphant_core::ed2k::parse_link(link).is_err()
                {
                    return respond(
                        &mut stream,
                        400,
                        "text/plain; charset=utf-8",
                        "invalid eDonkey link\n",
                    );
                }
                match dispatch_web_command(state, link) {
                    Ok(Some(reply)) if reply.starts_with("addlink:") => {
                        return respond(&mut stream, 400, "text/plain; charset=utf-8", &reply);
                    }
                    Ok(_) => {}
                    Err(error) => {
                        return respond(
                            &mut stream,
                            502,
                            "text/plain; charset=utf-8",
                            &format!("addlink failed: {error}\n"),
                        );
                    }
                }
            }
        }
        return redirect(&mut stream, "/downloads", None);
    }

    if is_config_path(&request.path) && request.method == "POST" {
        let key = request_param(&request, &["key"]).unwrap_or_default();
        let key = key.trim();
        if !key.is_empty() {
            let value = request_param(&request, &["value"]).unwrap_or_default();
            let value = value.trim();
            const MAX_KEY_LEN: usize = 128;
            const MAX_VALUE_LEN: usize = 4096;
            if key.len() > MAX_KEY_LEN
                || key.chars().any(|c| c.is_whitespace() || c.is_control())
                || value.is_empty()
                || value.len() > MAX_VALUE_LEN
                || value.chars().any(char::is_control)
            {
                return respond(
                    &mut stream,
                    400,
                    "text/plain; charset=utf-8",
                    "invalid configuration value\n",
                );
            }
            let command = format!("setconfig {key} {value}");
            match dispatch_web_command(state, &command) {
                Ok(Some(reply)) if reply.starts_with("setconfig:") => {
                    return respond(&mut stream, 400, "text/plain; charset=utf-8", &reply);
                }
                Ok(_) => {}
                Err(error) => {
                    return respond(
                        &mut stream,
                        502,
                        "text/plain; charset=utf-8",
                        &format!("setconfig failed: {error}\n"),
                    );
                }
            }
        }
        return redirect(&mut stream, "/config", None);
    }

    // Daemon controls: `POST /control` forwards an allow-listed command
    // (`stop`/`resume`/`cancel`, `bt add/pause/resume/remove`) to the
    // daemon control socket. In the foreground there is no socket, so the
    // same notice shown on the pages tells the user to use the CLI.
    if request.path == "/control" {
        return handle_control(&mut stream, &request, state);
    }
    if is_search_path(&request.path) && request.method == "POST" {
        return handle_search_submit(&mut stream, &request, state);
    }
    if request.path == "/search-download" && request.method == "POST" {
        return handle_search_download(&mut stream, &request, state);
    }

    let state = state
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut html = |body: String| respond(&mut stream, 200, "text/html; charset=utf-8", &body);
    let network_filter =
        request_param(&request, &["network"]).and_then(|value| HomeFilter::parse(&value));
    if is_search_path(&request.path) {
        html(render_search(&state, SearchOrder::from_request(&request)))
    } else if is_welcome_path(&request.path)
        || is_downloads_path(&request.path)
        || is_uploads_path(&request.path)
        || is_kad_path(&request.path)
        || is_bittorrent_path(&request.path)
    {
        let filter = network_filter.or_else(|| {
            if is_kad_path(&request.path) {
                Some(HomeFilter::Edk)
            } else if is_bittorrent_path(&request.path) {
                Some(HomeFilter::Torrent)
            } else {
                None
            }
        });
        html(render_home(&state, filter))
    } else if is_status_path(&request.path) {
        html(render_status(&state))
    } else if is_servers_path(&request.path) {
        html(render_server(&state))
    } else if is_files_path(&request.path) {
        html(render_files(&state))
    } else if is_config_path(&request.path) {
        html(render_config(&state))
    } else if request.path == "/api/status" {
        respond(
            &mut stream,
            200,
            "application/json; charset=utf-8",
            &render_json(&state),
        )
    } else {
        respond(&mut stream, 404, "text/plain; charset=utf-8", "not found")
    }
}

/// Handles `POST /control`: validates the requested command against the
/// allow-list, forwards it as one line to the daemon control socket and
/// redirects back to the originating page.
fn handle_control(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    if request.method != "POST" {
        return respond(
            stream,
            405,
            "text/plain; charset=utf-8",
            "method not allowed\n",
        );
    }
    let Some(command) = build_control_command(request) else {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "invalid control command\n",
        );
    };
    match dispatch_web_command(state, &command) {
        Ok(_) => redirect(stream, control_return_to(request, &command), None),
        Err(error) => respond(
            stream,
            502,
            "text/plain; charset=utf-8",
            &format!("control socket error: {error}\n"),
        ),
    }
}

/// Sends a validated web command to the daemon control socket when one is
/// configured, or queues it for the foreground REPL loop otherwise.
fn dispatch_web_command(
    state: &Arc<RwLock<WebState>>,
    command: &str,
) -> io::Result<Option<String>> {
    let socket = state
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .control_socket
        .clone();
    match socket {
        Some(socket) => forward_control_command(&socket, command).map(Some),
        None => {
            state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .pending_commands
                .push(command.to_string());
            Ok(None)
        }
    }
}

/// Handles `POST /servers/load-url`: fetches and validates a `server.met`
/// from an HTTP(S) URL, saves the URL in `ServerMetUri`, and dispatches the
/// import through the daemon socket or foreground command queue.
fn handle_servers_load_url(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    let url = request_param(request, &["url", "uri"])
        .unwrap_or_default()
        .trim()
        .to_string();
    if !valid_server_met_url(&url) {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "invalid server.met URL (use http:// or https://)\n",
        );
    }
    let bytes = match fetch_server_met(&url) {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("{error}\n"),
            );
        }
    };
    let count = match lphant_ed2k::servermet::parse_server_met(&bytes) {
        Ok(entries) => entries.len(),
        Err(error) => {
            return respond(
                stream,
                400,
                "text/plain; charset=utf-8",
                &format!("invalid server.met: {error}\n"),
            );
        }
    };
    apply_server_met(stream, state, &bytes, count, Some(&url))
}

/// Handles `POST /servers/load-file`: the body is the raw `server.met` file
/// uploaded by the browser. Validates and imports it through the same
/// session command path.
fn handle_servers_load_file(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    if request.body.is_empty() {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "empty server.met file\n",
        );
    }
    if request.body.len() > MAX_SERVER_MET_BYTES {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "server.met file too large\n",
        );
    }
    let count = match lphant_ed2k::servermet::parse_server_met(&request.body) {
        Ok(entries) => entries.len(),
        Err(error) => {
            return respond(
                stream,
                400,
                "text/plain; charset=utf-8",
                &format!("invalid server.met: {error}\n"),
            );
        }
    };
    apply_server_met(stream, state, &request.body, count, None)
}

fn valid_server_met_url(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://"))
        && url.len() <= 2048
        && !url.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

fn fetch_server_met(url: &str) -> Result<Vec<u8>, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|error| format!("http client: {error}"))?;
    let response = client
        .get(url)
        .send()
        .map_err(|error| format!("fetch {url}: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("fetch {url}: HTTP {}", response.status()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_SERVER_MET_BYTES as u64)
    {
        return Err(format!("server.met exceeds {MAX_SERVER_MET_BYTES} bytes"));
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_SERVER_MET_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("read {url}: {error}"))?;
    if bytes.len() > MAX_SERVER_MET_BYTES {
        return Err(format!("server.met exceeds {MAX_SERVER_MET_BYTES} bytes"));
    }
    Ok(bytes)
}

fn apply_server_met(
    stream: &mut TcpStream,
    state: &Arc<RwLock<WebState>>,
    bytes: &[u8],
    count: usize,
    save_url: Option<&str>,
) -> io::Result<()> {
    let counter = SERVER_MET_UPLOAD_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "lphant-servermet-{}-{counter}.met",
        std::process::id()
    ));
    if let Err(error) = std::fs::write(&path, bytes) {
        return respond(
            stream,
            500,
            "text/plain; charset=utf-8",
            &format!("cannot stage server.met: {error}\n"),
        );
    }
    if let Some(url) = save_url {
        if let Err(error) = dispatch_web_command(state, &format!("setconfig ServerMetUri {url}")) {
            let _ = std::fs::remove_file(&path);
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("save ServerMetUri failed: {error}\n"),
            );
        }
    }
    let command = format!("servers import {}", path.display());
    match dispatch_web_command(state, &command) {
        Ok(Some(reply)) if !reply.starts_with("servers loaded:") => {
            let _ = std::fs::remove_file(&path);
            let message = if reply.ends_with('\n') {
                reply
            } else {
                format!("{reply}\n")
            };
            respond(stream, 400, "text/plain; charset=utf-8", &message)
        }
        Ok(_) => {
            let message = format!("servers loaded: {count} server(s)\n");
            respond(stream, 200, "text/plain; charset=utf-8", &message)
        }
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("servers load failed: {error}\n"),
            )
        }
    }
}

fn handle_status_username(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    const MAX_USERNAME_LEN: usize = 256;
    let username = request_param(request, &["username", "UserName"])
        .unwrap_or_default()
        .trim()
        .to_string();
    if username.is_empty()
        || username.chars().count() > MAX_USERNAME_LEN
        || username.chars().any(char::is_control)
    {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "invalid eDonkey username\n",
        );
    }
    let command = format!("setconfig UserName {username}");
    match dispatch_web_command(state, &command) {
        Ok(Some(reply)) if reply.starts_with("setconfig:") => {
            return respond(stream, 400, "text/plain; charset=utf-8", &reply);
        }
        Ok(_) => {}
        Err(error) => {
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("setconfig failed: {error}\n"),
            );
        }
    }
    redirect(stream, "/status", None)
}

/// Handles `POST /search`: validates the query and always forwards both an
/// eDonkey server search and a Kad keyword lookup (MD4 in wire order).
fn handle_search_submit(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    const MAX_QUERY_CHARS: usize = 200;
    let query = request_param(request, &["query"])
        .map(|value| value.trim().to_string())
        .filter(|value| {
            !value.is_empty()
                && value.chars().count() <= MAX_QUERY_CHARS
                && !value.chars().any(char::is_control)
        });
    let Some(query) = query else {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "bad search request\n",
        );
    };
    let commands = [
        format!("search {query}"),
        format!("kad searchkey {}", kad_keyword_key(&query)),
    ];
    let socket = {
        let mut state = state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.ed2k_search_query = query.clone();
        state.kad_search_query = query;
        state.ed2k_search_results.clear();
        state.ed2k_search_error = None;
        state.kad_search_results.clear();
        state.kad_search_error = None;
        state.search_pending = true;
        state.control_socket.clone()
    };
    if let Some(socket) = socket {
        let mut failure = None;
        for command in &commands {
            if let Err(error) = forward_control_command(&socket, command) {
                failure = Some(error);
                break;
            }
        }
        let mut state = state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.search_pending = false;
        if let Some(error) = failure {
            let message = format!("control socket error: {error}");
            state.ed2k_search_error = Some(message.clone());
            state.kad_search_error = Some(message);
        }
    } else {
        state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pending_commands
            .extend(commands);
    }
    redirect(stream, "/search", None)
}

/// Handles the Download button of a search result (`POST /search-download`).
fn handle_search_download(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    let engine = request_param(request, &["engine"])
        .and_then(|value| Network::parse(&value))
        .filter(|network| matches!(network, Network::Ed2k | Network::Kad));
    let index =
        request_param(request, &["index"]).and_then(|value| value.trim().parse::<usize>().ok());
    let (Some(engine), Some(index)) = (engine, index) else {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "bad download result request\n",
        );
    };
    let command = match engine {
        Network::Ed2k => format!("download {index}"),
        Network::Kad => format!("kad download {index}"),
        Network::Torrent => unreachable!(),
    };
    match dispatch_web_command(state, &command) {
        Ok(Some(reply)) if reply.starts_with("download:") || reply.starts_with("kad download:") => {
            return respond(stream, 400, "text/plain; charset=utf-8", &reply);
        }
        Ok(_) => {}
        Err(error) => {
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("download failed: {error}\n"),
            );
        }
    }
    redirect(
        stream,
        &format!("/?network={}", HomeFilter::Edk.key()),
        None,
    )
}

/// Computes the Kad keyword target: MD4 of the UTF-8 keyword with each
/// 32-bit word in little-endian wire order.
fn kad_keyword_key(query: &str) -> String {
    let digest = lphant_core::md4::md4(query.as_bytes());
    let mut bytes = [0u8; 16];
    for index in 0..4 {
        let base = index * 4;
        bytes[base..base + 4].copy_from_slice(&[
            digest[base + 3],
            digest[base + 2],
            digest[base + 1],
            digest[base],
        ]);
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Builds the daemon command line for a `/control` request, either from a
/// raw `command` parameter or from the structured `action`/`index`/
/// `target` fields posted by the Downloads/BitTorrent buttons.
fn build_control_command(request: &Request) -> Option<String> {
    if let Some(raw) = request_param(request, &["command"]) {
        return validate_control_command(&raw);
    }
    let action = request_param(request, &["action"])?
        .trim()
        .to_ascii_lowercase();
    let index = request_param(request, &["index", "id"])
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.trim().parse::<usize>())
        .transpose()
        .ok()?;
    let command = match action.as_str() {
        "stop" | "resume" => match index {
            Some(index) => format!("{action} {index}"),
            None => action.clone(),
        },
        "cancel" => format!("cancel {}", index?),
        "connect" => format!("connect {}", index?),
        "disconnect" => "disconnect".to_string(),
        "servers-refresh" => "servers refresh".to_string(),
        "server-priority" => {
            let priority = request_param(request, &["value", "priority"])?
                .trim()
                .parse::<u8>()
                .ok()?;
            format!("priority servers {priority} {}", index?)
        }
        "shared-priority" => {
            let hash = request_param(request, &["hash"])?
                .trim()
                .to_ascii_lowercase();
            let priority = request_param(request, &["value", "priority"])?
                .trim()
                .parse::<u8>()
                .ok()?;
            format!("sharedpriority {hash} {priority}")
        }
        "bt-add" => {
            let target = request_param(request, &["target"])?.trim().to_string();
            if target.is_empty() || target.contains(['\r', '\n']) {
                return None;
            }
            format!("bt add {target}")
        }
        "bt-pause" => format!("bt pause {}", index?),
        "bt-resume" => format!("bt resume {}", index?),
        "bt-remove" => {
            let base = format!("bt remove {}", index?);
            let delete = request_param(request, &["delete"])
                .is_some_and(|value| matches!(value.trim(), "1" | "true" | "on" | "/delete"));
            if delete {
                format!("{base} /delete")
            } else {
                base
            }
        }
        _ => return None,
    };
    validate_control_command(&command)
}

/// Allow-list for commands forwarded over the daemon control socket: the
/// download controls (`stop`/`resume`/`cancel`) and the BitTorrent ones
/// (`bt add/pause/resume/remove`). Anything else — including embedded
/// newlines that would smuggle extra lines into the socket protocol — is
/// rejected.
fn validate_control_command(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(['\r', '\n']) {
        return None;
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let head = tokens[0].to_ascii_lowercase();
    let is_index = |token: &str| token.parse::<usize>().is_ok();
    match head.as_str() {
        "stop" | "resume" => match tokens.len() {
            1 => Some(head),
            2 if tokens[1] == "/all" || is_index(tokens[1]) => {
                Some(format!("{head} {}", tokens[1]))
            }
            _ => None,
        },
        "cancel" if tokens.len() == 2 && is_index(tokens[1]) => {
            Some(format!("cancel {}", tokens[1]))
        }
        "connect" if tokens.len() == 2 && is_index(tokens[1]) => {
            Some(format!("connect {}", tokens[1]))
        }
        "disconnect" if tokens.len() == 1 => Some("disconnect".to_string()),
        "servers" if tokens.len() == 2 && tokens[1] == "refresh" => {
            Some("servers refresh".to_string())
        }
        "servers" if tokens.len() >= 3 && matches!(tokens[1], "load" | "import") => {
            Some(format!("servers {} {}", tokens[1], tokens[2..].join(" ")))
        }
        "priority" if tokens.len() == 4 && tokens[1] == "servers" && is_index(tokens[3]) => {
            let priority: u8 = tokens[2].parse().ok()?;
            if matches!(priority, 0 | 1 | 2 | 3 | 5) {
                Some(format!("priority servers {priority} {}", tokens[3]))
            } else {
                None
            }
        }
        "sharedpriority"
            if tokens.len() == 3
                && tokens[1].len() == 32
                && tokens[1].bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            let priority: u8 = tokens[2].parse().ok()?;
            if matches!(priority, 0 | 1 | 2 | 3 | 5) {
                Some(format!(
                    "sharedpriority {} {priority}",
                    tokens[1].to_ascii_lowercase()
                ))
            } else {
                None
            }
        }
        "bt" => {
            let sub = tokens.get(1)?.to_ascii_lowercase();
            match sub.as_str() {
                "add" if tokens.len() >= 3 => Some(format!("bt add {}", tokens[2..].join(" "))),
                "pause" | "resume" | "start" if tokens.len() == 3 && is_index(tokens[2]) => {
                    Some(format!("bt {sub} {}", tokens[2]))
                }
                "remove" if tokens.len() == 3 && is_index(tokens[2]) => {
                    Some(format!("bt remove {}", tokens[2]))
                }
                "remove" if tokens.len() == 4 && is_index(tokens[2]) && tokens[3] == "/delete" => {
                    Some(format!("bt remove {} /delete", tokens[2]))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Sends one command line to the daemon at `socket` and reads its reply
/// until the daemon closes the connection.
fn forward_control_command(socket: &Path, command: &str) -> io::Result<String> {
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        let mut stream = UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(Duration::from_secs(12)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        stream.write_all(command.as_bytes())?;
        stream.write_all(b"\n")?;
        stream.flush()?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply)?;
        Ok(reply)
    }
    #[cfg(not(unix))]
    {
        let _ = (socket, command);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "control socket requires unix",
        ))
    }
}

/// Page a successful `/control` POST redirects back to. Only the known
/// Downloads/BitTorrent pages are honoured (no open redirects); `bt ...`
/// commands default to BitTorrent, the rest to Downloads.
fn control_return_to(request: &Request, command: &str) -> &'static str {
    if let Some(target) = request_param(request, &["return_to", "next"]) {
        match target.as_str() {
            "/bittorrent"
            | "/BittorrentPage.asp"
            | "/BitTorrentPage.asp"
            | "/BitTorrentPage.html" => return "/bittorrent",
            "/downloads" | "/DownloadsPage.asp" | "/DownloadsPage.html" => return "/downloads",
            "/server" | "/servers" | "/ServerPage.asp" | "/ServersPage.asp" => return "/server",
            "/files" | "/FilesPage.asp" | "/FilesPage.html" | "/shared" | "/SharedPage.asp" => {
                return "/files"
            }
            _ => {}
        }
    }
    if command.starts_with("bt ") {
        "/bittorrent"
    } else if command.starts_with("connect")
        || command == "disconnect"
        || command.starts_with("servers ")
        || command.starts_with("priority servers ")
    {
        "/server"
    } else if command.starts_with("sharedpriority ") {
        "/files"
    } else {
        "/downloads"
    }
}

fn read_line_limited<R: BufRead>(reader: &mut R, limit: usize) -> io::Result<Option<String>> {
    let mut buf = Vec::new();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if buf.is_empty() {
                return Ok(None);
            }
            break;
        }
        if let Some(position) = available.iter().position(|&byte| byte == b'\n') {
            if buf.len() + position + 1 > limit {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "request line or header too long",
                ));
            }
            buf.extend_from_slice(&available[..=position]);
            reader.consume(position + 1);
            break;
        }
        if buf.len() + available.len() > limit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request line or header too long",
            ));
        }
        let length = available.len();
        buf.extend_from_slice(available);
        reader.consume(length);
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn read_request(stream: &mut TcpStream) -> io::Result<Option<Request>> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let Some(request_line) = read_line_limited(&mut reader, MAX_REQUEST_LINE)? else {
        return Ok(None);
    };
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing request method"))?
        .to_string();
    let target = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing request target"))?;
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_string(), query.to_string()),
        None => (target.to_string(), String::new()),
    };

    let mut content_length: Option<usize> = None;
    let mut cookie = String::new();
    let mut header_count = 0usize;
    loop {
        let header = read_line_limited(&mut reader, MAX_HEADER_LINE)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "truncated headers"))?;
        header_count += 1;
        if header_count > MAX_HEADERS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "too many headers",
            ));
        }
        if header == "\r\n" || header == "\n" {
            break;
        }
        let lower = header.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            let parsed: usize = value.trim().parse().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid content-length")
            })?;
            if content_length.is_some_and(|previous| previous != parsed) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "conflicting content-length",
                ));
            }
            if parsed > MAX_REQUEST_BODY {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "request body too large",
                ));
            }
            content_length = Some(parsed);
        } else if lower.starts_with("cookie:") {
            cookie = header["cookie:".len()..].trim().to_string();
        }
    }

    let body_length = content_length.unwrap_or(0);
    let mut body = vec![0u8; body_length];
    if body_length > 0 {
        reader.read_exact(&mut body)?;
    }

    Ok(Some(Request {
        method,
        path,
        query,
        cookie,
        body,
    }))
}

fn form_value(body: &[u8], key: &str) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    for pair in text.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        // Field names differ across generations (`password` here, `Password`
        // in the 3.51 login form, `psw` in the 1.09 logon template), so the
        // comparison is ASCII case-insensitive.
        if url_decode(name).eq_ignore_ascii_case(key) {
            return Some(url_decode(value));
        }
    }
    None
}

/// First present parameter among `keys`, looking in the POST body first and
/// then in the query string (amuleweb forms mix both).
fn request_param(request: &Request, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(value) = form_value(&request.body, key) {
            return Some(value);
        }
    }
    for key in keys {
        if let Some(value) = form_value(request.query.as_bytes(), key) {
            return Some(value);
        }
    }
    None
}

// --- amuleweb page names (1.09 templates / 3.51 `.asp` pages) ---------------

/// Clean routes are canonical; historical amuleweb `.asp` URLs redirect.
fn legacy_redirect_target(request: &Request) -> Option<String> {
    let base = if matches!(
        request.path.as_str(),
        "/LoginPage.asp" | "/LoginPage.html" | "/logon.asp"
    ) {
        "/login"
    } else if matches!(
        request.path.as_str(),
        "/index.html" | "/WelcomePage.asp" | "/WelcomePage.html" | "/main.asp"
    ) {
        "/"
    } else {
        return None;
    };
    if request.query.is_empty() {
        Some(base.to_string())
    } else {
        Some(format!("{base}?{}", request.query))
    }
}

fn is_login_path(path: &str) -> bool {
    path == "/login"
}

fn is_welcome_path(path: &str) -> bool {
    path == "/"
}

fn is_search_path(path: &str) -> bool {
    matches!(path, "/search" | "/SearchPage.asp" | "/SearchPage.html")
}

fn is_downloads_path(path: &str) -> bool {
    matches!(
        path,
        "/downloads" | "/DownloadsPage.asp" | "/DownloadsPage.html"
    )
}

fn is_servers_path(path: &str) -> bool {
    matches!(
        path,
        "/server"
            | "/servers"
            | "/ServerPage.asp"
            | "/ServerPage.html"
            | "/ServersPage.asp"
            | "/ServersPage.html"
    )
}

fn is_uploads_path(path: &str) -> bool {
    matches!(path, "/uploads" | "/UploadsPage.asp" | "/UploadsPage.html")
}

fn is_config_path(path: &str) -> bool {
    matches!(
        path,
        "/config" | "/ConfigurationPage.asp" | "/ConfigurationPage.html" | "/preferences.asp"
    )
}

fn is_files_path(path: &str) -> bool {
    matches!(
        path,
        "/files"
            | "/FilesPage.asp"
            | "/FilesPage.html"
            | "/shared"
            | "/SharedPage.asp"
            | "/SharedPage.html"
    )
}

fn is_status_path(path: &str) -> bool {
    matches!(path, "/status" | "/StatusPage.asp" | "/StatusPage.html")
}

fn is_addlink_path(path: &str) -> bool {
    matches!(path, "/addlink" | "/addlink.asp")
}

fn is_kad_path(path: &str) -> bool {
    matches!(
        path,
        "/kad" | "/KadPage.asp" | "/KadPage.html" | "/kademlia.asp"
    )
}

fn is_bittorrent_path(path: &str) -> bool {
    matches!(
        path,
        "/bittorrent" | "/BittorrentPage.asp" | "/BitTorrentPage.asp" | "/BitTorrentPage.html"
    )
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn url_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                if let (Some(high), Some(low)) =
                    (hex_nibble(bytes[index + 1]), hex_nibble(bytes[index + 2]))
                {
                    out.push((high << 4) | low);
                    index += 3;
                } else {
                    out.push(bytes[index]);
                    index += 1;
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn respond(stream: &mut TcpStream, code: u16, content_type: &str, body: &str) -> io::Result<()> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "OK",
    };
    let response = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn redirect(stream: &mut TcpStream, location: &str, cookie: Option<&str>) -> io::Result<()> {
    let mut response = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n"
    );
    if let Some(cookie) = cookie {
        response.push_str(&format!("Set-Cookie: {cookie}\r\n"));
    }
    response.push_str("\r\n");
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

/// Inline stylesheet shared by every template. The routes, form field names
/// and amuleweb page titles stay compatible with the 1.09/3.51 templates;
/// the presentation uses a small neutral/accent system, a four-step type
/// scale, 44 px controls and responsive tables for the webview.
const PAGE_STYLE: &str = r#"<style>
:root{--bg:#f3f5f7;--surface:#fff;--surface-subtle:#f7f9fb;--row-hover:#fafbfc;--ink:#1f2933;--muted:#5a6675;--line:#d7dee5;--accent:#1f4e79;--accent-strong:#173b5c;--accent-soft:#e8f0f8;--ok:#17643b;--ok-soft:#e7f4ec;--ok-line:#b9dcc9;--danger:#a12622;--danger-soft:#fdf2f2;--danger-line:#e3bcbc;--radius:12px;--radius-sm:8px;--shadow:0 1px 2px rgba(16,24,40,.06)}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font-family:system-ui,-apple-system,'Segoe UI',Roboto,Arial,sans-serif;font-size:16px;line-height:1.5}
a{color:var(--accent);text-decoration:none}
a:hover{text-decoration:underline}
h1{margin:0 0 24px;font-size:28px;font-weight:700;line-height:1.2}
h2{margin:0 0 16px;font-size:20px;font-weight:600;line-height:1.3}
p{margin:0 0 16px}
code{padding:2px 6px;border-radius:4px;background:var(--accent-soft);font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:14px}
.toolbar{display:flex;flex-wrap:wrap;align-items:center;gap:4px;padding:12px 24px;background:var(--surface);border-bottom:1px solid var(--line)}
.toolbar nav{display:flex;flex-wrap:wrap;align-items:center;gap:4px}
.toolbar .brand{display:inline-flex;align-items:center;min-height:44px;margin-right:16px;padding:0 8px;color:var(--ink);font-size:20px;font-weight:700}
.brand-logo{display:block;height:36px;width:auto}
.login-logo{display:block;width:104px;height:auto;margin:0 0 16px}
.toolbar .brand:hover{text-decoration:none}
.normal{display:inline-flex;align-items:center;gap:6px;min-height:44px;padding:8px 12px;border-radius:var(--radius-sm);color:var(--muted);font-size:14px;font-weight:600}
.nav-icon{width:18px;height:18px;flex:none;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.normal:hover,.normal.active{background:var(--accent-soft);color:var(--accent);text-decoration:none}
.toolbar a[href='/logout']{margin-left:auto;color:var(--danger)}
.toolbar a[href='/logout']:hover{background:var(--danger-soft);border-color:var(--danger-line);color:var(--danger)}
.shell{max-width:1120px;margin:0 auto;padding:32px 24px 48px}
.lead{color:var(--muted)}
.muted{color:var(--muted);font-size:14px}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:16px;margin:0 0 24px}
.stat{padding:20px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:var(--shadow)}
.stat-label{display:block;margin-bottom:4px;color:var(--muted);font-size:14px;font-weight:600}
.stat strong{display:block;overflow-wrap:anywhere;font-size:28px;line-height:1.1}
.card{margin:0 0 24px;padding:24px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:var(--shadow)}
.card>:last-child{margin-bottom:0}
.tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:16px;margin:0 0 24px;padding:0;list-style:none}
.tiles a{display:flex;min-height:112px;flex-direction:column;justify-content:space-between;gap:16px;padding:20px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:var(--shadow);color:var(--ink);font-size:16px;font-weight:600}
.tiles a:hover{border-color:var(--accent);text-decoration:none}
.tiles .count{color:var(--accent);font-size:28px;font-weight:700;line-height:1}
.field{display:flex;flex:1 1 260px;flex-direction:column;gap:6px;min-width:0}
.card>form{display:flex;flex-wrap:wrap;align-items:flex-end;gap:12px;margin:0}
.card>form+form{margin-top:12px}
label{display:block;color:var(--ink);font-size:14px;font-weight:600}
input,select{width:100%;min-height:44px;padding:0 12px;border:1px solid var(--line);border-radius:var(--radius-sm);background:var(--surface);color:var(--ink);font:inherit;font-size:16px}
input::placeholder{color:var(--muted)}
input[readonly]{background:var(--bg);color:var(--muted)}
input[aria-invalid="true"]{border-color:var(--danger)}
input:focus-visible,select:focus-visible,button:focus-visible,a:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
.config-list{display:grid;gap:12px}
.tabs{display:flex;flex-wrap:wrap;gap:8px;margin:0 0 24px;padding:0;border-bottom:1px solid var(--line)}
.tab{min-height:44px;padding:0 16px;border:1px solid var(--line);border-radius:var(--radius-sm) var(--radius-sm) 0 0;background:var(--surface);color:var(--muted);font-size:14px;font-weight:600;cursor:pointer}
.tab:hover{border-color:var(--accent);background:var(--accent-soft);color:var(--accent)}
.tab[aria-selected="true"]{border-color:var(--accent);background:var(--accent);color:var(--surface)}
.config-item{display:grid;grid-template-columns:minmax(220px,1.1fr) minmax(200px,1fr);gap:12px;align-items:center;margin:0;padding:12px;border:1px solid var(--line);border-radius:var(--radius-sm);background:var(--surface-subtle)}
.config-item .config-info{display:flex;flex-direction:column;gap:4px;min-width:0}
.config-item .config-meta{display:flex;flex-wrap:wrap;align-items:center;gap:8px}
.config-item .config-meta code{overflow-wrap:anywhere}
.input-with-unit{display:flex;align-items:center;gap:8px;min-width:0}
.input-with-unit input{flex:1 1 auto;min-width:0}
.input-with-unit .unit{color:var(--muted);font-size:14px;font-weight:600;white-space:nowrap}
.config-status{color:var(--muted);font-size:14px;font-weight:600;text-align:right;white-space:nowrap}
.config-status.saved{color:var(--accent)}
.config-status.error-text{color:var(--danger);white-space:normal}
.config-toast{position:fixed;right:24px;bottom:24px;z-index:1000;max-width:min(360px,calc(100vw - 32px));padding:10px 16px;border:1px solid var(--line);border-radius:999px;background:var(--surface);color:var(--muted);font-size:14px;font-weight:600;white-space:nowrap;box-shadow:0 8px 24px rgba(16,24,40,.16);opacity:0;transform:translateY(8px);pointer-events:none;transition:opacity .15s ease,transform .15s ease}
.config-toast:not(:empty){opacity:1;transform:translateY(0)}
.config-toast.saving{color:var(--accent);border-color:var(--accent);background:var(--accent-soft)}
.config-toast.saved{color:var(--ok);border-color:var(--ok-line);background:var(--ok-soft)}
.config-toast.error-text{color:var(--danger);border-color:var(--danger-line);background:var(--danger-soft);border-radius:12px;white-space:normal}
.form-status{flex-basis:100%;min-height:0;margin:0;color:var(--muted);font-size:14px;font-weight:600}
.form-status.saving{color:var(--accent)}
.form-status.saved{color:var(--ok)}
.form-status.error-text{color:var(--danger)}
.config-item button{min-width:80px;min-height:40px;padding:0 12px;font-size:14px}
.priority-cell{display:flex;align-items:center;gap:8px}
.priority-select{min-width:112px;min-height:36px;padding:0 8px;font-size:14px}
.server-actions{margin-top:16px;align-items:center}
.status-head{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px;margin:0 0 16px}
.status-kicker{margin:0 0 4px}
.status-title{margin:0}
.status-title.connected{color:var(--ok)}
.status-title.disconnected{color:var(--muted)}
button{min-height:44px;padding:0 16px;border:1px solid var(--accent);border-radius:var(--radius-sm);background:var(--accent);color:var(--surface);font:inherit;font-size:16px;font-weight:600;cursor:pointer}
button:hover{border-color:var(--accent-strong);background:var(--accent-strong)}
button:disabled{opacity:.6;cursor:not-allowed}
button.secondary{border-color:var(--line);background:var(--surface);color:var(--ink)}
button.secondary:hover{border-color:var(--accent);background:var(--accent-soft);color:var(--accent)}
button.danger{border-color:var(--danger-line);background:var(--surface);color:var(--danger)}
button.danger:hover{border-color:var(--danger);background:var(--danger-soft)}
.control{display:inline-flex;margin:0}
.controls{display:flex;flex-wrap:wrap;gap:8px}
.controls button{min-height:44px;padding:0 12px;font-size:14px}
.table-wrap{overflow-x:auto;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:var(--shadow)}
table{width:100%;min-width:640px;border-collapse:collapse;font-size:14px}
th,td{padding:12px 16px;border-bottom:1px solid var(--line);text-align:left;vertical-align:middle}
th{background:var(--surface-subtle);color:var(--muted);font-size:14px;font-weight:600;white-space:nowrap}
tr:last-child td{border-bottom:0}
.data-table tbody tr:hover{background:var(--row-hover)}
.status-table{min-width:0}
.status-table th{width:160px;white-space:normal}
.status-table td{overflow-wrap:anywhere}
.inline-form{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin:0}
.inline-form input{flex:1 1 220px;min-width:0;min-height:40px}
.empty{padding:24px 16px;color:var(--muted);text-align:center}
.error{margin:0 0 16px;color:var(--danger);font-weight:600}
.filters{display:flex;flex-wrap:wrap;gap:8px;margin:0 0 24px}
.filter{display:inline-flex;align-items:center;min-height:44px;padding:0 16px;border:1px solid var(--line);border-radius:999px;background:var(--surface);color:var(--ink);font-size:14px;font-weight:600}
.filter:hover{border-color:var(--accent);text-decoration:none}
.filter.active{border-color:var(--accent);background:var(--accent);color:var(--surface)}
.forms-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:16px;margin:0 0 24px}
.forms-grid .card{margin:0}
.badge{display:inline-flex;align-items:center;min-height:24px;padding:0 8px;border-radius:999px;background:var(--accent-soft);color:var(--accent);font-size:14px;font-weight:600;white-space:nowrap}
.badge.ok{background:var(--ok-soft);color:var(--ok)}
.login-wrap{display:grid;min-height:100vh;place-items:center;padding:24px}
.login-card{width:min(100%,420px);padding:32px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:var(--shadow)}
.login-card h1{margin-bottom:8px}
.login-card .lead{margin-bottom:24px}
.login-card form{display:flex;flex-direction:column;align-items:stretch;gap:16px;margin:24px 0 0}
.login-card .field{flex:none}
.login-card button{width:100%}
.sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0}
@media(max-width:640px){.toolbar{padding:8px 16px}.toolbar .brand{width:100%;margin:0}.toolbar a[href='/logout']{margin-left:0}.shell{padding:24px 16px 40px}.card,.login-card{padding:20px}.config-item{grid-template-columns:1fr}.empty-table{display:block;min-width:0;width:100%}.empty-table thead{display:none}.empty-table tbody,.empty-table tr{display:block}.empty-table td.empty{display:block;width:100%;text-align:left;overflow-wrap:anywhere}}
</style>"#;

const FORM_BUSY_SCRIPT: &str = r#"<script>
(function () {
  document.querySelectorAll('form').forEach(function (form) {
    form.addEventListener('submit', function (event) {
      if (event.defaultPrevented) return;
      var button = form.querySelector('button[type="submit"], button:not([type])');
      if (!button || button.disabled) return;
      setTimeout(function () {
        if (!button.disabled) {
          button.disabled = true;
          button.textContent = 'Working…';
        }
      }, 0);
    });
  });
})();
</script>"#;

/// Common amuleweb chrome: toolbar nav to every page under its `.asp` name.
/// `refresh` mirrors the auto-reload `<meta>` of the 1.09 `status.asp`
/// (20 s) and `uploads.asp` (30 s) templates.
fn nav_icon(name: &str) -> &'static str {
    match name {
        "home" => {
            r#"<svg class="nav-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M9.5 21v-6h5v6"/></svg>"#
        }
        "search" => {
            r#"<svg class="nav-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>"#
        }
        "files" => {
            r#"<svg class="nav-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>"#
        }
        "servers" => {
            r#"<svg class="nav-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><rect x="3" y="4" width="18" height="6" rx="1.5"/><rect x="3" y="14" width="18" height="6" rx="1.5"/><path d="M7 7h.01M7 17h.01"/></svg>"#
        }
        "config" => {
            r#"<svg class="nav-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M4 6h8M16 6h4M4 12h2M10 12h10M4 18h10M18 18h2"/><circle cx="14" cy="6" r="2"/><circle cx="8" cy="12" r="2"/><circle cx="16" cy="18" r="2"/></svg>"#
        }
        "status" => {
            r#"<svg class="nav-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M3 12h4l2.5-7 5 14 2.5-7h4"/></svg>"#
        }
        "logout" => {
            r#"<svg class="nav-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M10 4H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h5"/><path d="m15 8 4 4-4 4"/><path d="M19 12H9"/></svg>"#
        }
        _ => "",
    }
}

fn page_shell(title: &str, active: &str, refresh: Option<(u32, &str)>, content: &str) -> String {
    let links = [
        ("/", "Home", "home"),
        ("/search", "Search", "search"),
        ("/files", "Files", "files"),
        ("/servers", "Servers", "servers"),
        ("/config", "Config", "config"),
        ("/status", "Status", "status"),
        ("/logout", "Logout", "logout"),
    ];
    let nav = links
        .iter()
        .map(|(href, label, icon)| {
            let class = if *label == active {
                "normal active"
            } else {
                "normal"
            };
            format!(
                "<a href=\"{href}\" class=\"{class}\">{}<span>{label}</span></a>",
                nav_icon(icon)
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let refresh_meta = match refresh {
        Some((seconds, url)) => {
            format!(
                "<meta http-equiv=\"Refresh\" content=\"{seconds};URL={}\">",
                escape(url)
            )
        }
        None => String::new(),
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{}</title><link rel=\"icon\" type=\"image/svg+xml\" href=\"/assets/lphant-logo.svg\">{refresh_meta}{PAGE_STYLE}</head>\
         <body><header class=\"toolbar\"><a class=\"brand\" href=\"/\" aria-label=\"lphant home\">\
         <img class=\"brand-logo\" src=\"/assets/lphant-logo.svg\" alt=\"lphant\"></a>\
         <nav aria-label=\"Primary\">{nav}</nav></header>\
         <main class=\"shell\">{content}</main>{FORM_BUSY_SCRIPT}</body></html>",
        escape(title)
    )
}

/// 1.09 `logon.asp` / 3.51 `LoginPage.asp`: sign-in form posting `Password`
/// to `/login`.
fn render_login(error: bool) -> String {
    let message = if error {
        "<p class=\"error\" role=\"alert\">Incorrect password. Try again.</p>"
    } else {
        ""
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Login</title><link rel=\"icon\" type=\"image/svg+xml\" href=\"/assets/lphant-logo.svg\">{PAGE_STYLE}</head>\
         <body><main class=\"login-wrap\"><section class=\"login-card\">\
         <img class=\"login-logo\" src=\"/assets/lphant-logo.svg\" alt=\"lphant\">\
         <p class=\"lead\">Sign in to manage your downloads.</p>{message}\
         <form method=\"post\" action=\"/login\" autocomplete=\"on\">\
         <input id=\"username\" class=\"sr-only\" type=\"text\" name=\"username\" value=\"lphant\" autocomplete=\"username\" tabindex=\"-1\" aria-hidden=\"true\" readonly>\
         <div class=\"field\"><label for=\"password\">Password</label>\
         <input id=\"password\" type=\"password\" name=\"Password\" autocomplete=\"current-password\" autofocus></div>\
         <button type=\"submit\">Sign in</button></form></section></main>{FORM_BUSY_SCRIPT}</body></html>"
    )
}

/// One `POST /control` button form (hidden structured fields).
fn control_form(action: &str, index: usize, return_to: &str, label: &str) -> String {
    let class = match action {
        "cancel" | "bt-remove" => "danger",
        _ => "secondary",
    };
    format!(
        "<form method=\"post\" action=\"/control\" class=\"control\">\
         <input type=\"hidden\" name=\"action\" value=\"{action}\">\
         <input type=\"hidden\" name=\"index\" value=\"{index}\">\
         <input type=\"hidden\" name=\"return_to\" value=\"{return_to}\">\
         <button type=\"submit\" class=\"{class}\">{label}</button></form>"
    )
}

/// `Stop`/`Resume`/`Cancel` buttons for the download at `index`.
fn download_controls(index: usize) -> String {
    format!(
        "<div class=\"controls\">{} {} {}</div>",
        control_form("stop", index, "/downloads", "Stop"),
        control_form("resume", index, "/downloads", "Resume"),
        control_form("cancel", index, "/downloads", "Cancel")
    )
}

/// `Pause`/`Resume`/`Remove` buttons for torrent `id`.
fn bt_controls(id: usize) -> String {
    format!(
        "<div class=\"controls\">{} {} {}</div>",
        control_form("bt-pause", id, "/bittorrent", "Pause"),
        control_form("bt-resume", id, "/bittorrent", "Resume"),
        control_form("bt-remove", id, "/bittorrent", "Remove")
    )
}

fn render_addlink_form() -> &'static str {
    "<form method=\"post\" action=\"/addlink\">\
     <input type=\"hidden\" name=\"op\" value=\"addelink\">\
     <div class=\"field\"><label for=\"elink\">eDonkey link</label>\
     <input id=\"elink\" name=\"elink\" type=\"text\" placeholder=\"ed2k://|file|...\"></div>\
     <button type=\"submit\">Add link</button>\
     <p id=\"addlink-status\" class=\"form-status\" role=\"status\" aria-live=\"polite\"></p></form>"
}

fn stat(label: &str, value: &str) -> String {
    format!(
        "<div class=\"stat\"><span class=\"stat-label\">{}</span><strong>{}</strong></div>",
        escape(label),
        escape(value)
    )
}

fn render_kad_details(state: &WebState) -> String {
    match &state.kad {
        Some(row) => {
            if let Some(error) = &row.error {
                format!(
                    "<p class=\"error\" role=\"alert\">Kad error: {}</p>",
                    escape(error)
                )
            } else {
                format!(
                    "<div class=\"table-wrap\"><table class=\"status-table\">\
                     <tbody><tr><th>Listening</th><td>{}</td></tr>\
                     <tr><th>Node ID</th><td>{}</td></tr>\
                     <tr><th>Nodes</th><td>{}</td></tr>\
                     <tr><th>Value keys</th><td>{}</td></tr></tbody></table></div>",
                    escape(&row.addr),
                    escape(&row.id),
                    row.nodes,
                    row.value_keys
                )
            }
        }
        None => "<p class=\"muted\">Kad is disabled. Start lphant-engine with <code>--kad-port</code> to enable it.</p>".to_string(),
    }
}

fn network_badge(network: Network) -> String {
    format!("<span class=\"badge\">{}</span>", escape(network.label()))
}

/// Home network filter: eDonkey and Kad share one filter, BitTorrent has its
/// own. `None` means all networks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HomeFilter {
    Edk,
    Torrent,
}

impl HomeFilter {
    const fn key(self) -> &'static str {
        match self {
            Self::Edk => "edk",
            Self::Torrent => "torrent",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Edk => "eDonkey / Kad",
            Self::Torrent => "Torrent",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "edk" | "edonkeykad" | "edonkey-kad" | "ed2k" | "edonkey" | "kad" | "kademlia" => {
                Some(Self::Edk)
            }
            "torrent" | "bittorrent" | "bt" => Some(Self::Torrent),
            _ => None,
        }
    }

    fn matches(self, network: Network) -> bool {
        match self {
            Self::Edk => matches!(network, Network::Ed2k | Network::Kad),
            Self::Torrent => network == Network::Torrent,
        }
    }
}

fn filter_matches(filter: Option<HomeFilter>, network: Network) -> bool {
    filter.is_none_or(|selected| selected.matches(network))
}

fn render_home(state: &WebState, filter: Option<HomeFilter>) -> String {
    let filters = [
        ("all", "All", None),
        ("edk", "eDonkey / Kad", Some(HomeFilter::Edk)),
        ("torrent", "Torrent", Some(HomeFilter::Torrent)),
    ];
    let filter_nav = filters
        .iter()
        .map(|(key, label, value)| {
            let active = if *value == filter { " active" } else { "" };
            let href = if *key == "all" {
                "/".to_string()
            } else {
                format!("/?network={key}")
            };
            format!("<a href=\"{href}\" class=\"filter{active}\">{label}</a>")
        })
        .collect::<String>();
    let controls = state.control_enabled();
    let mut downloads = String::new();
    for (index, download) in state.downloads.iter().enumerate() {
        if !filter_matches(filter, download.network) {
            continue;
        }
        let actions = if controls {
            format!("<td>{}</td>", download_controls(index))
        } else {
            String::new()
        };
        let state_label = if download.size > 0 && download.progress >= download.size {
            "complete"
        } else {
            "active"
        };
        downloads.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} ({} / {})</td><td>{}</td><td>{}</td><td>—</td>{actions}</tr>",
            escape(&download.name),
            network_badge(download.network),
            download.size,
            percent(download.progress, download.size),
            download.progress,
            download.size,
            speed_label(download.speed),
            state_label
        ));
    }
    for torrent in &state.bittorrent {
        if !filter_matches(filter, Network::Torrent) {
            continue;
        }
        let actions = if controls {
            format!("<td>{}</td>", bt_controls(torrent.id))
        } else {
            String::new()
        };
        downloads.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} ({} / {})</td><td>{}</td><td>{}</td><td>{}</td>{actions}</tr>",
            escape(&torrent.name),
            network_badge(Network::Torrent),
            torrent.total_bytes,
            percent(torrent.progress_bytes, torrent.total_bytes),
            torrent.progress_bytes,
            torrent.total_bytes,
            speed_label(torrent.download_bytes_per_sec),
            escape(&torrent.state),
            torrent.uploaded_bytes
        ));
    }
    let download_colspan = if controls { 8 } else { 7 };
    let downloads_empty = downloads.is_empty();
    if downloads_empty {
        let message = match filter {
            None => "No downloads yet. Add an eDonkey link or a torrent above.".to_string(),
            Some(network) => format!("No {} downloads yet.", network.label()),
        };
        downloads.push_str(&format!(
            "<tr><td class=\"empty\" colspan=\"{download_colspan}\">{}</td></tr>",
            escape(&message)
        ));
    }
    let downloads_class = if downloads_empty {
        "data-table empty-table"
    } else {
        "data-table"
    };
    let download_header = if controls {
        "<tr><th>Name</th><th>Network</th><th>Size</th><th>Progress</th><th>Speed</th><th>State</th><th>Uploaded</th><th>Controls</th></tr>"
    } else {
        "<tr><th>Name</th><th>Network</th><th>Size</th><th>Progress</th><th>Speed</th><th>State</th><th>Uploaded</th></tr>"
    };

    let mut uploads = String::new();
    for upload in &state.uploads {
        if !filter_matches(filter, upload.network) {
            continue;
        }
        uploads.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(&upload.peer_name),
            network_badge(upload.network),
            upload.granted,
            upload.requested,
            escape(&upload.status)
        ));
    }
    for torrent in &state.bittorrent {
        if !filter_matches(filter, Network::Torrent) {
            continue;
        }
        uploads.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>—</td><td>{}</td></tr>",
            escape(&torrent.name),
            network_badge(Network::Torrent),
            torrent.uploaded_bytes,
            escape(&torrent.state)
        ));
    }
    let uploads_empty = uploads.is_empty();
    if uploads_empty {
        let message = match filter {
            None => "No uploads right now.".to_string(),
            Some(network) => format!("No {} uploads right now.", network.label()),
        };
        uploads.push_str(&format!(
            "<tr><td class=\"empty\" colspan=\"5\">{}</td></tr>",
            escape(&message)
        ));
    }
    let uploads_class = if uploads_empty {
        "data-table empty-table"
    } else {
        "data-table"
    };

    let show_addlink = filter.is_none_or(|home| home == HomeFilter::Edk);
    let show_torrent = filter.is_none_or(|home| home == HomeFilter::Torrent);
    let mut forms = String::new();
    if show_addlink {
        forms.push_str(&format!(
            "<section class=\"card\"><h2>Add eDonkey/Kad link</h2>{}</section>",
            render_addlink_form()
        ));
    }
    if show_torrent {
        forms.push_str(&format!(
            "<section class=\"card\"><h2>Add torrent</h2>{}</section>",
            render_bt_add_form()
        ));
    }
    let forms = if forms.is_empty() {
        String::new()
    } else {
        format!("<div class=\"forms-grid\">{forms}</div>")
    };
    let kad_panel = if filter == Some(HomeFilter::Edk) {
        format!(
            "<section class=\"card\"><h2>Kad network</h2>{}</section>",
            render_kad_details(state)
        )
    } else {
        String::new()
    };

    let content = format!(
        "<h1>Home</h1>\
         <nav class=\"filters\" aria-label=\"Network filter\">{filter_nav}</nav>\
         {forms}{kad_panel}\
         <section class=\"card\"><h2>Downloads</h2>\
         <div class=\"table-wrap\"><table class=\"{downloads_class}\">\
         <thead>{download_header}</thead><tbody>{downloads}</tbody></table></div></section>\
         <section class=\"card\"><h2>Uploads</h2>\
         <div class=\"table-wrap\"><table class=\"{uploads_class}\">\
         <thead><tr><th>Peer / Torrent</th><th>Network</th><th>Uploaded</th><th>Requested</th><th>Status</th></tr></thead>\
         <tbody>{uploads}</tbody></table></div></section>{HOME_SCRIPT}"
    );
    page_shell("Home", "Home", None, &content)
}

const HOME_SCRIPT: &str = r#"<script>
(function () {
  function setStatus(status, text, kind) {
    if (!status) return;
    status.textContent = text;
    status.className = 'form-status' + (kind ? ' ' + kind : '');
  }
  function enhance(form, endpoint, status, input, invalidMessage, successUrl) {
    if (!form) return;
    form.addEventListener('submit', function (event) {
      event.preventDefault();
      if (!input) return;
      var button = form.querySelector('button[type="submit"]');
      if (button && button.disabled) return;
      var original = button ? button.textContent : '';
      if (button) {
        button.disabled = true;
        button.textContent = 'Working…';
      }
      input.removeAttribute('aria-invalid');
      setStatus(status, 'Sending…', 'saving');
      var body = new URLSearchParams();
      new FormData(form).forEach(function (value, key) { body.set(key, value); });
      fetch(endpoint, {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: body.toString()
      }).then(function (response) {
        if (!response.ok) {
          if (response.status === 400) throw new Error(invalidMessage);
          return response.text().then(function (text) {
            throw new Error(text.trim() || response.statusText);
          });
        }
        return response.text();
      }).then(function () {
        setStatus(status, 'Added', 'saved');
        setTimeout(function () { window.location.href = successUrl; }, 500);
      }).catch(function (error) {
        if (button) {
          button.disabled = false;
          button.textContent = original;
        }
        input.setAttribute('aria-invalid', 'true');
        setStatus(status, 'Error: ' + error.message, 'error-text');
      });
    });
  }
  var addlinkForm = document.querySelector('form[action="/addlink"]');
  if (addlinkForm) {
    enhance(
      addlinkForm,
      '/addlink',
      document.getElementById('addlink-status'),
      addlinkForm.querySelector('input[name="elink"]'),
      'Use an eDonkey link like ed2k://|file|<name>|<size>|<32-character hash>|/.',
      '/downloads'
    );
  }
  var btForm = document.getElementById('bt-add-form');
  if (btForm) {
    enhance(
      btForm,
      '/control',
      document.getElementById('bt-add-status'),
      btForm.querySelector('input[name="target"]'),
      'Enter a magnet link, a .torrent URL or a local .torrent path.',
      '/'
    );
  }
})();
</script>"#;

fn render_search_sort_controls(order: SearchOrder) -> String {
    let options = [
        (SearchSort::Size, SortDir::Asc, "Size ascending"),
        (SearchSort::Size, SortDir::Desc, "Size descending"),
        (
            SearchSort::Availability,
            SortDir::Asc,
            "Availability ascending",
        ),
        (
            SearchSort::Availability,
            SortDir::Desc,
            "Availability descending",
        ),
    ];
    let links = options
        .iter()
        .map(|&(sort, dir, label)| {
            let active = if order.sort == Some(sort) && order.dir == dir {
                " active"
            } else {
                ""
            };
            let href = escape(
                &SearchOrder {
                    sort: Some(sort),
                    dir,
                }
                .query_string(),
            );
            format!("<a href=\"/search{href}\" class=\"filter{active}\">{label}</a>")
        })
        .collect::<String>();
    format!("<nav class=\"filters\" aria-label=\"Sort search results\">{links}</nav>")
}

fn search_query(state: &WebState) -> &str {
    if state.ed2k_search_query.is_empty() {
        &state.kad_search_query
    } else {
        &state.ed2k_search_query
    }
}

fn render_search_feedback(state: &WebState) -> String {
    let mut out = String::new();
    if state.search_pending {
        out.push_str("<p class=\"muted\" role=\"status\">Searching eDonkey + Kad…</p>");
    }
    if let Some(error) = &state.ed2k_search_error {
        out.push_str(&format!(
            "<p class=\"error\" role=\"alert\">eDonkey search error: {}</p>",
            escape(error)
        ));
    }
    if let Some(error) = &state.kad_search_error {
        out.push_str(&format!(
            "<p class=\"error\" role=\"alert\">Kad search error: {}</p>",
            escape(error)
        ));
    }
    out
}

fn render_search_results(state: &WebState, order: SearchOrder) -> String {
    let mut ordered = state
        .ed2k_search_results
        .iter()
        .enumerate()
        .map(|(index, row)| (Network::Ed2k, index, row))
        .chain(
            state
                .kad_search_results
                .iter()
                .enumerate()
                .map(|(index, row)| (Network::Kad, index, row)),
        )
        .collect::<Vec<_>>();
    if let Some(sort) = order.sort {
        ordered.sort_by(|(_, _, left), (_, _, right)| {
            let ordering = match sort {
                SearchSort::Size => left.size.cmp(&right.size),
                SearchSort::Availability => left.sources.cmp(&right.sources),
            };
            match order.dir {
                SortDir::Asc => ordering,
                SortDir::Desc => ordering.reverse(),
            }
        });
    }
    if ordered.is_empty() {
        let query = search_query(state);
        let has_error = state.ed2k_search_error.is_some() || state.kad_search_error.is_some();
        if !state.search_pending && !has_error && !query.is_empty() {
            return "<p class=\"muted\">No results.</p>".to_string();
        }
        return String::new();
    }
    let mut rows = String::new();
    for (network, index, row) in ordered {
        let sources = if network == Network::Ed2k {
            format!("<td>{}</td>", row.sources)
        } else {
            "<td>—</td>".to_string()
        };
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td>{sources}<td>{}</td><td><form method=\"post\" action=\"/search-download\" class=\"control\"><input type=\"hidden\" name=\"engine\" value=\"{}\"><input type=\"hidden\" name=\"index\" value=\"{index}\"><button type=\"submit\" class=\"secondary\">Download</button></form></td></tr>",
            escape(&row.name),
            network_badge(network),
            row.size,
            escape(&row.hash),
            network.key()
        ));
    }
    format!(
        "<div class=\"table-wrap\"><table class=\"data-table\">\
         <thead><tr><th>Name</th><th>Network</th><th>Size</th><th>Sources</th><th>Hash</th><th>Action</th></tr></thead>\
         <tbody>{rows}</tbody></table></div>"
    )
}

fn render_search(state: &WebState, order: SearchOrder) -> String {
    let refresh_url = format!("/search{}", order.query_string());
    let refresh = state.search_pending.then_some((2, refresh_url.as_str()));
    let kad_note = if state.kad.is_none() {
        "<p class=\"muted\">Kad is disabled. Start lphant-engine with <code>--kad-port</code> to use Kad search; eDonkey search still runs.</p>"
    } else {
        ""
    };
    let sort_controls = render_search_sort_controls(order);
    let feedback = render_search_feedback(state);
    let results = render_search_results(state, order);
    let query = search_query(state);
    let content = format!(
        "<h1>Search</h1>{sort_controls}\
         <section class=\"card\"><h2>Search eDonkey + Kad</h2>\
         <p class=\"muted\">Runs eDonkey server search and Kad keyword search together.</p>{kad_note}\
         <form method=\"post\" action=\"/search\">\
         <div class=\"field\"><label for=\"search-query\">File name or keyword</label>\
         <input id=\"search-query\" name=\"query\" type=\"text\" value=\"{}\" placeholder=\"ubuntu\" required></div>\
         <button type=\"submit\">Search</button></form>\
         {feedback}{results}</section>",
        escape(query)
    );
    page_shell("Search", "Search", refresh, &content)
}

fn json_optional_string(value: Option<&str>) -> String {
    match value {
        Some(text) => format!("\"{}\"", escape_json(text)),
        None => "null".to_string(),
    }
}

fn server_priority_select(index: usize, priority: u8, name: &str) -> String {
    const OPTIONS: [(u8, &str); 5] = [
        (0, "Low"),
        (1, "Normal"),
        (2, "High"),
        (3, "VeryHigh"),
        (5, "Auto"),
    ];
    let mut options = String::new();
    let mut matched = false;
    for (value, label) in OPTIONS {
        let selected = value == priority;
        matched |= selected;
        options.push_str(&format!(
            "<option value=\"{value}\"{}>{label}</option>",
            if selected { " selected" } else { "" }
        ));
    }
    if !matched {
        options.push_str(&format!(
            "<option value=\"{priority}\" selected>{priority}</option>"
        ));
    }
    format!(
        "<div class=\"priority-cell\">\
         <select class=\"priority-select\" data-server-priority data-index=\"{index}\" data-current=\"{priority}\" aria-label=\"Priority for {}\">{options}</select>\
         <span class=\"config-status\" aria-live=\"polite\"></span></div>",
        escape(name)
    )
}

fn server_action_form(action: &str, label: &str, class: &str) -> String {
    format!(
        "<form method=\"post\" action=\"/control\" class=\"control\">\
         <input type=\"hidden\" name=\"action\" value=\"{action}\">\
         <input type=\"hidden\" name=\"return_to\" value=\"/server\">\
         <button type=\"submit\" class=\"{class}\">{label}</button></form>"
    )
}

fn render_connection_details(state: &WebState, include_status: bool) -> String {
    let connection = &state.ed2k_connection;
    let mut details = String::new();
    if include_status {
        let status_badge = if connection.connected {
            "<span class=\"badge ok\">Connected</span>"
        } else {
            "<span class=\"badge\">Not Connected</span>"
        };
        details.push_str(&format!("<tr><th>Status</th><td>{status_badge}</td></tr>"));
    }
    if let Some(name) = &connection.server_name {
        details.push_str(&format!(
            "<tr><th>Server</th><td>{}</td></tr>",
            escape(name)
        ));
    }
    if let Some(address) = &connection.server_address {
        details.push_str(&format!(
            "<tr><th>Address</th><td>{}</td></tr>",
            escape(address)
        ));
    }
    if connection.connected {
        details.push_str(&format!(
            "<tr><th>ID</th><td>{}</td></tr>",
            if connection.high_id {
                "HighID"
            } else {
                "LowID"
            }
        ));
        if let Some(client_id) = connection.client_id {
            details.push_str(&format!("<tr><th>Client ID</th><td>{client_id}</td></tr>"));
        }
    }
    if connection.reconnects > 0 {
        details.push_str(&format!(
            "<tr><th>Reconnects</th><td>{}</td></tr>",
            connection.reconnects
        ));
    }
    if let Some(error) = &connection.last_error {
        details.push_str(&format!(
            "<tr><th>Last error</th><td class=\"error\" role=\"alert\">{}</td></tr>",
            escape(error)
        ));
    }
    details
}

fn render_server(state: &WebState) -> String {
    let connection = &state.ed2k_connection;
    let details = render_connection_details(state, true);
    let server_met_uri = config_state_value(state, "ServerMetUri").unwrap_or("");
    let server_met_uri = escape(server_met_uri);
    let mut actions = String::new();
    if connection.connected {
        actions.push_str(&server_action_form("disconnect", "Disconnect", "danger"));
        actions.push_str(&server_action_form(
            "servers-refresh",
            "Refresh list",
            "secondary",
        ));
    } else {
        actions.push_str(
            "<button type=\"button\" class=\"secondary\" disabled title=\"Connect to a server first\">Refresh list</button>",
        );
    }

    let mut server_rows = String::new();
    for (index, server) in state.servers.iter().enumerate() {
        let status = if server.connected {
            "<span class=\"badge ok\">Connected</span>"
        } else {
            "<span class=\"muted\">Idle</span>"
        };
        let ping = match server.ping {
            Some(ping) => format!("{ping} ms"),
            None => "—".to_string(),
        };
        let description = if server.description.is_empty() {
            "—".to_string()
        } else {
            escape(&server.description)
        };
        server_rows.push_str(&format!(
            "<tr><td>{index}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{ping}</td><td>{description}</td><td>{}</td><td>{status}</td><td>{}</td></tr>",
            escape(&server.name),
            escape(&server.address),
            server.users,
            server.files,
            server_priority_select(index, server.priority, &server.name),
            control_form("connect", index, "/server", "Connect")
        ));
    }
    let server_rows_empty = server_rows.is_empty();
    if server_rows_empty {
        server_rows.push_str(
            "<tr><td class=\"empty\" colspan=\"10\">No servers loaded yet. Load a server.met from URL or file above, or start with <code>--server-met PATH</code>.</td></tr>",
        );
    }
    let server_rows_class = if server_rows_empty {
        "data-table empty-table"
    } else {
        "data-table"
    };
    let content = format!(
        "<h1>Servers</h1>\
         <section class=\"card\"><h2>Connection</h2>\
         <div class=\"table-wrap\"><table class=\"status-table\"><tbody>{details}</tbody></table></div>\
         <div class=\"controls server-actions\">{actions}\
         <span id=\"server-action-status\" class=\"config-status\" role=\"status\" aria-live=\"polite\"></span></div></section>\
         <section class=\"card\"><h2>Load server list</h2>\
         <form id=\"server-load-url-form\" method=\"post\" action=\"/servers/load-url\">\
         <div class=\"field\"><label for=\"server-met-uri\">server.met URI</label>\
         <input id=\"server-met-uri\" name=\"url\" type=\"url\" value=\"{server_met_uri}\" placeholder=\"https://upd.emule-security.org/server.met\" required></div>\
         <button type=\"submit\">Load from URL</button></form>\
         <form id=\"server-load-file-form\" method=\"post\" action=\"/servers/load-file\">\
         <div class=\"field\"><label for=\"server-met-file\">server.met file</label>\
         <input id=\"server-met-file\" name=\"file\" type=\"file\" accept=\".met,application/octet-stream\" required></div>\
         <button type=\"submit\" class=\"secondary\">Load from File</button></form>\
         <p id=\"server-load-status\" class=\"config-status\" role=\"status\" aria-live=\"polite\"></p></section>\
         <section class=\"card\"><h2>eDonkey servers</h2>\
         <div class=\"table-wrap\"><table class=\"{server_rows_class}\">\
         <thead><tr><th>#</th><th>Name</th><th>Address</th><th>Users</th><th>Files</th><th>Ping</th><th>Description</th><th>Priority</th><th>Status</th><th>Action</th></tr></thead>\
         <tbody>{server_rows}</tbody></table></div></section>{SERVER_SCRIPT}"
    );
    page_shell("Servers", "Servers", Some((20, "/servers")), &content)
}

const SERVER_SCRIPT: &str = r#"<script>
(function () {
  var actionStatus = document.getElementById('server-action-status');
  function setActionStatus(text, kind) {
    if (!actionStatus) return;
    actionStatus.textContent = text;
    actionStatus.className = 'config-status' + (kind ? ' ' + kind : '');
  }
  document.querySelectorAll('form[action="/control"]').forEach(function (form) {
    form.addEventListener('submit', function (event) {
      event.preventDefault();
      var button = form.querySelector('button[type="submit"]');
      if (!button || button.disabled) return;
      var original = button.textContent;
      button.disabled = true;
      button.textContent = 'Working…';
      setActionStatus('Working…', 'saving');
      var body = new URLSearchParams();
      new FormData(form).forEach(function (value, key) { body.set(key, value); });
      fetch('/control', {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: body.toString()
      }).then(function (response) {
        if (!response.ok) {
          return response.text().then(function (text) {
            throw new Error(text.trim() || response.statusText);
          });
        }
        setActionStatus('Done', 'saved');
        setTimeout(function () { window.location.reload(); }, 400);
      }).catch(function (error) {
        button.disabled = false;
        button.textContent = original;
        setActionStatus('Error: ' + error.message, 'error-text');
      });
    });
  });
  document.querySelectorAll('[data-server-priority]').forEach(function (select) {
    var last = select.getAttribute('data-current') || select.value;
    var cell = select.closest('.priority-cell');
    var status = cell ? cell.querySelector('.config-status') : null;
    function setStatus(text, kind) {
      if (!status) return;
      status.textContent = text;
      status.className = 'config-status' + (kind ? ' ' + kind : '');
    }
    select.addEventListener('change', function () {
      var value = select.value;
      setStatus('Saving…', 'saving');
      var body = new URLSearchParams();
      body.set('action', 'server-priority');
      body.set('index', select.getAttribute('data-index'));
      body.set('value', value);
      fetch('/control', {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: body.toString()
      }).then(function (response) {
        if (!response.ok) {
          return response.text().then(function (text) {
            throw new Error(text.trim() || response.statusText);
          });
        }
        last = value;
        select.setAttribute('data-current', value);
        setStatus('Saved', 'saved');
        setTimeout(function () { if (status && status.textContent === 'Saved') setStatus('', ''); }, 1500);
      }).catch(function (error) {
        setStatus('Error: ' + error.message, 'error-text');
        select.value = last;
      });
    });
  });
  var loadStatus = document.getElementById('server-load-status');
  function setLoadStatus(text, kind) {
    if (!loadStatus) return;
    loadStatus.textContent = text;
    loadStatus.className = 'config-status' + (kind ? ' ' + kind : '');
  }
  function loadServerMet(form, submit) {
    form.addEventListener('submit', function (event) {
      event.preventDefault();
      var button = form.querySelector('button[type="submit"]');
      if (!button || button.disabled) return;
      var original = button.textContent;
      button.disabled = true;
      button.textContent = 'Working…';
      setLoadStatus('Working…', 'saving');
      submit().then(function (response) {
        if (!response.ok) {
          return response.text().then(function (text) {
            throw new Error(text.trim() || response.statusText);
          });
        }
        return response.text().then(function (text) {
          setLoadStatus(text.trim() || 'Done', 'saved');
          setTimeout(function () { window.location.reload(); }, 500);
        });
      }).catch(function (error) {
        button.disabled = false;
        button.textContent = original;
        setLoadStatus('Error: ' + error.message, 'error-text');
      });
    });
  }
  var loadUrlForm = document.getElementById('server-load-url-form');
  if (loadUrlForm) {
    loadServerMet(loadUrlForm, function () {
      var body = new URLSearchParams();
      var input = loadUrlForm.querySelector('input[name="url"]');
      body.set('url', input ? input.value : '');
      return fetch('/servers/load-url', {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: body.toString()
      });
    });
  }
  var loadFileForm = document.getElementById('server-load-file-form');
  if (loadFileForm) {
    loadServerMet(loadFileForm, function () {
      var input = loadFileForm.querySelector('input[type="file"]');
      var file = input && input.files ? input.files[0] : null;
      if (!file) return Promise.reject(new Error('Choose a server.met file'));
      return fetch('/servers/load-file', {
        method: 'POST',
        headers: { 'Content-Type': 'application/octet-stream' },
        body: file
      });
    });
  }
})();
</script>"#;

fn config_state_value<'a>(state: &'a WebState, key: &str) -> Option<&'a str> {
    state
        .config
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

fn render_runtime_details(state: &WebState) -> String {
    let ed2k_id = state
        .ed2k_connection
        .client_id
        .map(|id| id.to_string())
        .or_else(|| config_state_value(state, "ID").map(str::to_string))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "—".to_string());
    let ed2k_username = escape(config_state_value(state, "UserName").unwrap_or(""));
    let kad_id = state
        .kad
        .as_ref()
        .map(|kad| kad.id.as_str())
        .filter(|value| !value.is_empty())
        .or_else(|| config_state_value(state, "KadID").filter(|value| !value.is_empty()))
        .unwrap_or("—")
        .to_string();
    let kad_ip = config_state_value(state, "KadIP")
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| "—".to_string());
    format!(
        "<tr><th>eDonkey ID</th><td>{}</td></tr>\
         <tr><th>eDonkey Username</th><td><form method=\"post\" action=\"/status/username\" class=\"inline-form\">\
         <input id=\"status-username\" name=\"username\" type=\"text\" value=\"{ed2k_username}\" maxlength=\"256\" required autocomplete=\"off\">\
         <button type=\"submit\" class=\"secondary\">Save</button>\
         <p id=\"status-username-status\" class=\"form-status\" role=\"status\" aria-live=\"polite\"></p></form></td></tr>\
         <tr><th>Kad ID</th><td>{}</td></tr>\
         <tr><th>Kad IP</th><td>{}</td></tr>",
        escape(&ed2k_id),
        escape(&kad_id),
        escape(&kad_ip)
    )
}

fn render_status(state: &WebState) -> String {
    let details = render_connection_details(state, false);
    let runtime = render_runtime_details(state);
    let (status_title, status_class) = if state.ed2k_connection.connected {
        ("Connected", "status-title connected")
    } else {
        ("Not Connected", "status-title disconnected")
    };
    let content = format!(
        "<h1>Status</h1>\
         <section class=\"card\"><div class=\"status-head\"><div>\
         <p class=\"muted status-kicker\">Server connection</p>\
         <h2 class=\"{status_class}\">{status_title}</h2></div>\
         <span class=\"badge\">v{}</span></div>\
         <div class=\"table-wrap\"><table class=\"status-table\"><tbody>{details}</tbody></table></div></section>\
         <section class=\"card\"><h2>Runtime</h2>\
         <div class=\"table-wrap\"><table class=\"status-table\"><tbody>{runtime}</tbody></table></div></section>{STATUS_SCRIPT}",
        escape(&state.version)
    );
    page_shell("Status", "Status", Some((20, "/status")), &content)
}

const STATUS_SCRIPT: &str = r#"<script>
(function () {
  var form = document.querySelector('form[action="/status/username"]');
  if (!form) return;
  var input = form.querySelector('input[name="username"]');
  var status = document.getElementById('status-username-status');
  function setStatus(text, kind) {
    if (!status) return;
    status.textContent = text;
    status.className = 'form-status' + (kind ? ' ' + kind : '');
  }
  form.addEventListener('submit', function (event) {
    event.preventDefault();
    if (!input) return;
    var button = form.querySelector('button[type="submit"]');
    if (button && button.disabled) return;
    var original = button ? button.textContent : '';
    if (button) {
      button.disabled = true;
      button.textContent = 'Working…';
    }
    input.removeAttribute('aria-invalid');
    setStatus('Saving…', 'saving');
    var body = new URLSearchParams();
    new FormData(form).forEach(function (value, key) { body.set(key, value); });
    fetch('/status/username', {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: body.toString()
    }).then(function (response) {
      if (!response.ok) {
        if (response.status === 400) {
          throw new Error('Enter a username between 1 and 256 characters.');
        }
        return response.text().then(function (text) {
          throw new Error(text.trim() || response.statusText);
        });
      }
      return response.text();
    }).then(function () {
      setStatus('Saved', 'saved');
      setTimeout(function () { window.location.href = '/status'; }, 500);
    }).catch(function (error) {
      if (button) {
        button.disabled = false;
        button.textContent = original;
      }
      input.setAttribute('aria-invalid', 'true');
      setStatus('Error: ' + error.message, 'error-text');
    });
  });
})();
</script>"#;

fn shared_priority_select(hash: &str, priority: u8, name: &str) -> String {
    const OPTIONS: [(u8, &str); 5] = [
        (0, "Low"),
        (1, "Normal"),
        (2, "High"),
        (3, "VeryHigh"),
        (5, "Auto"),
    ];
    let mut options = String::new();
    let mut matched = false;
    for (value, label) in OPTIONS {
        let selected = value == priority;
        matched |= selected;
        options.push_str(&format!(
            "<option value=\"{value}\"{}>{label}</option>",
            if selected { " selected" } else { "" }
        ));
    }
    if !matched {
        options.push_str(&format!(
            "<option value=\"{priority}\" selected>{priority}</option>"
        ));
    }
    format!(
        "<div class=\"priority-cell\">\
         <select class=\"priority-select\" data-shared-priority data-hash=\"{}\" data-current=\"{priority}\" aria-label=\"Upload priority for {}\">{options}</select>\
         <span class=\"config-status\" aria-live=\"polite\"></span></div>",
        escape(hash),
        escape(name)
    )
}

fn render_files(state: &WebState) -> String {
    let total_size: u64 = state.shared_files.iter().map(|file| file.size).sum();
    let shared_folders = state
        .config
        .iter()
        .find(|(key, _)| key == "SharedFolders")
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let folders_html = if shared_folders.trim().is_empty() {
        "<span class=\"muted\">Not configured</span>".to_string()
    } else {
        shared_folders
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| format!("<code>{}</code>", escape(entry)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut rows = String::new();
    for (index, file) in state.shared_files.iter().enumerate() {
        let path = if file.path.is_empty() {
            "—".to_string()
        } else {
            escape(&file.path)
        };
        rows.push_str(&format!(
            "<tr><td>{index}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{path}</td></tr>",
            escape(&file.name),
            file.size,
            escape(&file.hash),
            shared_priority_select(&file.hash, file.priority, &file.name)
        ));
    }
    let rows_empty = rows.is_empty();
    if rows_empty {
        rows.push_str(
            "<tr><td class=\"empty\" colspan=\"6\">No shared files yet. Completed downloads are shared automatically when an eDonkey service is running.</td></tr>",
        );
    }
    let rows_class = if rows_empty {
        "data-table empty-table"
    } else {
        "data-table"
    };
    let content = format!(
        "<h1>Files</h1>\
         <div class=\"grid\">{}{}</div>\
         <section class=\"card\"><h2>Shared folders</h2><p>{folders_html}</p></section>\
         <section class=\"card\"><h2>Shared files</h2>\
         <div class=\"table-wrap\"><table class=\"{rows_class}\">\
         <thead><tr><th>#</th><th>Name</th><th>Size</th><th>Hash</th><th>Priority</th><th>Path</th></tr></thead>\
         <tbody>{rows}</tbody></table></div></section>{FILES_SCRIPT}",
        stat("Shared files", &state.shared_files.len().to_string()),
        stat("Total size", &format!("{total_size} bytes"))
    );
    page_shell("Files", "Files", Some((20, "/files")), &content)
}

const FILES_SCRIPT: &str = r#"<script>
(function () {
  document.querySelectorAll('[data-shared-priority]').forEach(function (select) {
    var last = select.getAttribute('data-current') || select.value;
    var cell = select.closest('.priority-cell');
    var status = cell ? cell.querySelector('.config-status') : null;
    function setStatus(text, kind) {
      if (!status) return;
      status.textContent = text;
      status.className = 'config-status' + (kind ? ' ' + kind : '');
    }
    select.addEventListener('change', function () {
      var value = select.value;
      setStatus('Saving…', 'saving');
      var body = new URLSearchParams();
      body.set('action', 'shared-priority');
      body.set('hash', select.getAttribute('data-hash'));
      body.set('value', value);
      fetch('/control', {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: body.toString()
      }).then(function (response) {
        if (!response.ok) {
          return response.text().then(function (text) {
            throw new Error(text.trim() || response.statusText);
          });
        }
        last = value;
        select.setAttribute('data-current', value);
        setStatus('Saved', 'saved');
        setTimeout(function () { if (status && status.textContent === 'Saved') setStatus('', ''); }, 1500);
      }).catch(function (error) {
        setStatus('Error: ' + error.message, 'error-text');
        select.value = last;
      });
    });
  });
})();
</script>"#;

fn render_bt_add_form() -> &'static str {
    "<form id=\"bt-add-form\" method=\"post\" action=\"/control\">\
     <input type=\"hidden\" name=\"action\" value=\"bt-add\">\
     <input type=\"hidden\" name=\"return_to\" value=\"/\">\
     <div class=\"field\"><label for=\"bt-target\">Magnet link, .torrent URL or path</label>\
     <input id=\"bt-target\" name=\"target\" type=\"text\" placeholder=\"magnet:..., https://... or .torrent path\" required></div>\
     <button type=\"submit\" class=\"secondary\">Add torrent</button>\
     <p id=\"bt-add-status\" class=\"form-status\" role=\"status\" aria-live=\"polite\"></p></form>"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigGroup {
    Ed2k,
    BitTorrent,
    Network,
    Files,
    Advanced,
    Runtime,
    Other,
}

impl ConfigGroup {
    const ORDER: [Self; 6] = [
        Self::Ed2k,
        Self::BitTorrent,
        Self::Network,
        Self::Files,
        Self::Advanced,
        Self::Other,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Ed2k => "eDonkey / Kad",
            Self::BitTorrent => "BitTorrent",
            Self::Network => "Network",
            Self::Files => "Files / Sharing",
            Self::Advanced => "Advanced",
            Self::Runtime => "Runtime",
            Self::Other => "Other",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Ed2k => "ed2k",
            Self::BitTorrent => "bittorrent",
            Self::Network => "network",
            Self::Files => "files",
            Self::Advanced => "advanced",
            Self::Runtime => "runtime",
            Self::Other => "other",
        }
    }
}

fn config_group(key: &str) -> ConfigGroup {
    match key {
        "UseEmuleProtocol"
        | "CompressionMethod"
        | "ICHEnabled"
        | "MaxConnections"
        | "MaxSourcesPerFile"
        | "QueueLength"
        | "StartNextStoppedFile"
        | "AutoExtendSearch"
        | "AutoReconnectKad" => ConfigGroup::Ed2k,
        "BTListenPort"
        | "BTMaxConnectionsTotal"
        | "BTMaxConnectionsPerFile"
        | "BTAutoaddTorrents"
        | "BTAutostartTorrents"
        | "BTCopyToIncoming"
        | "BTSeedRatio"
        | "BTSeedTime" => ConfigGroup::BitTorrent,
        "TCPPort"
        | "UDPPort"
        | "UPNPEnabled"
        | "IPFilterEnabled"
        | "AutoReconnect"
        | "MaxServerFails"
        | "UpdateServerListFromServer"
        | "MaxDownloadRate"
        | "MaxUploadRate" => ConfigGroup::Network,
        "SharedFolders" | "TempFolders" | "AllowViewShared" => ConfigGroup::Files,
        "WebInterfaceEnabled"
        | "WebInterfacePort"
        | "Language"
        | "ClientObfuscationEnabled"
        | "ClientObfuscationRequested"
        | "ServerObfuscationEnabled"
        | "ReceiveMessageFromFriendOnly"
        | "MessageFilter"
        | "DownloadServerMet"
        | "ServerMetUri" => ConfigGroup::Advanced,
        "ID" | "UserName" | "KadID" | "KadIP" => ConfigGroup::Runtime,
        _ => ConfigGroup::Other,
    }
}

fn config_is_readonly(key: &str) -> bool {
    matches!(key, "KadID" | "KadIP" | "ID")
}

fn config_type<'a>(state: &'a WebState, key: &str) -> &'a str {
    state
        .config_types
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, ty)| ty.as_str())
        .unwrap_or("string")
}

/// CamelCase key to a readable label (`MaxConnections` → `Max Connections`).
fn config_label(key: &str) -> String {
    if key == "ID" {
        return "eDonkey ID".to_string();
    }
    if key == "UserName" {
        return "eDonkey Username".to_string();
    }
    if key == "BTListenPort" {
        return "BitTorrent Listen Port".to_string();
    }
    let chars: Vec<char> = key.chars().collect();
    let mut out = String::with_capacity(key.len() + 4);
    for (index, character) in chars.iter().enumerate() {
        if index > 0 && character.is_uppercase() {
            let previous = chars[index - 1];
            let next = chars.get(index + 1).copied();
            let boundary = previous.is_lowercase()
                || previous.is_ascii_digit()
                || (previous.is_uppercase() && next.is_some_and(|ch| ch.is_lowercase()));
            if boundary {
                out.push(' ');
            }
        }
        out.push(*character);
    }
    out
}

fn config_select_html(id: &str, current: &str, options: &[&str]) -> String {
    let mut out = format!("<select id=\"{id}\" name=\"value\" data-config-control>");
    let mut matched = false;
    for option in options {
        let selected = current.eq_ignore_ascii_case(option);
        matched |= selected;
        out.push_str(&format!(
            "<option value=\"{}\"{selected_unused}>{}</option>",
            escape(option),
            escape(option),
            selected_unused = if selected { " selected" } else { "" }
        ));
    }
    if !matched && !current.is_empty() {
        out.push_str(&format!(
            "<option value=\"{}\" selected>{}</option>",
            escape(current),
            escape(current)
        ));
    }
    out.push_str("</select>");
    out
}

fn config_numeric_bounds(
    key: &str,
    ty: &str,
) -> (Option<&'static str>, Option<&'static str>, &'static str) {
    if matches!(
        key,
        "TCPPort" | "UDPPort" | "BTListenPort" | "WebInterfacePort"
    ) {
        return (Some("0"), Some("65535"), "1");
    }
    let step = if ty == "float" { "0.1" } else { "1" };
    let non_negative = matches!(
        key,
        "MaxConnections"
            | "MaxSourcesPerFile"
            | "MaxDownloadRate"
            | "MaxUploadRate"
            | "QueueLength"
            | "MaxServerFails"
            | "BTMaxConnectionsTotal"
            | "BTMaxConnectionsPerFile"
            | "BTSeedRatio"
            | "BTSeedTime"
            | "KadIP"
            | "ID"
    );
    if non_negative || matches!(ty, "uint" | "ushort" | "short") {
        let maximum = if ty == "ushort" { Some("65535") } else { None };
        (Some("0"), maximum, step)
    } else {
        (None, None, step)
    }
}

fn config_unit(key: &str) -> Option<&'static str> {
    match key {
        "MaxDownloadRate" | "MaxUploadRate" => Some("KB/s"),
        "MaxConnections" | "BTMaxConnectionsTotal" => Some("connections"),
        "BTMaxConnectionsPerFile" => Some("connections/file"),
        "MaxSourcesPerFile" => Some("sources"),
        "QueueLength" => Some("files"),
        "MaxServerFails" => Some("fails"),
        "BTSeedRatio" => Some("%"),
        "BTSeedTime" => Some("hours"),
        _ => None,
    }
}

fn config_control(id: &str, key: &str, ty: &str, value: &str, readonly: bool) -> String {
    if readonly {
        return format!(
            "<input id=\"{id}\" type=\"text\" value=\"{}\" readonly aria-readonly=\"true\">",
            escape(value)
        );
    }
    match key {
        "CompressionMethod" => config_select_html(id, value, &["Zip", "GZip"]),
        "AllowViewShared" => config_select_html(id, value, &["Nobody", "Friends", "All"]),
        "Language" => config_select_html(
            id,
            value,
            &[
                "en-US", "es-ES", "ca-ES", "de-DE", "fi-FI", "fr-FR", "gl-ES", "hu-HU", "it-IT",
                "pl-PL", "pt-BR", "ru-RU", "zh-TW", "zh-CN",
            ],
        ),
        _ => match ty {
            "bool" => config_select_html(id, value, &["True", "False"]),
            "int" | "uint" | "short" | "ushort" | "float" => {
                let (minimum, maximum, step) = config_numeric_bounds(key, ty);
                let mut attributes = format!("type=\"number\" step=\"{step}\"");
                if let Some(minimum) = minimum {
                    attributes.push_str(&format!(" min=\"{minimum}\""));
                }
                if let Some(maximum) = maximum {
                    attributes.push_str(&format!(" max=\"{maximum}\""));
                }
                let input = format!(
                    "<input id=\"{id}\" name=\"value\" {attributes} data-config-control value=\"{}\">",
                    escape(value)
                );
                match config_unit(key) {
                    Some(unit) => format!(
                        "<div class=\"input-with-unit\">{input}<span class=\"unit\">{}</span></div>",
                        escape(unit)
                    ),
                    None => input,
                }
            }
            "string[]" => format!(
                "<input id=\"{id}\" name=\"value\" type=\"text\" value=\"{}\" data-config-control placeholder=\"comma-separated list\">",
                escape(value)
            ),
            _ => format!(
                "<input id=\"{id}\" name=\"value\" type=\"text\" value=\"{}\" data-config-control>",
                escape(value)
            ),
        },
    }
}

fn render_config(state: &WebState) -> String {
    let mut content = String::from("<h1>Configuration</h1>");
    if state.config.is_empty() {
        content.push_str(
            "<section class=\"card\"><p class=\"muted\">No configuration values yet.</p></section>",
        );
    }
    let mut tabs = String::new();
    let mut panels = String::new();
    let mut first_panel = true;
    for group in ConfigGroup::ORDER {
        let mut entries: Vec<(usize, &str, &str, String)> = state
            .config
            .iter()
            .enumerate()
            .filter(|(_, (key, _))| key != "ServerMetUri" && config_group(key) == group)
            .map(|(index, (key, value))| (index, key.as_str(), value.as_str(), config_label(key)))
            .collect();
        entries.sort_by(|left, right| {
            left.3
                .to_ascii_lowercase()
                .cmp(&right.3.to_ascii_lowercase())
                .then_with(|| left.1.cmp(right.1))
        });
        let mut items = String::new();
        for (index, key, value, label) in entries {
            let id = format!("cfg-{index}");
            let ty = config_type(state, key);
            let label = escape(&label);
            let key_escaped = escape(key);
            let type_badge = escape(ty);
            let control = config_control(&id, key, ty, value, config_is_readonly(key));
            if config_is_readonly(key) {
                items.push_str(&format!(
                    "<div class=\"config-item\">\
                     <div class=\"config-info\"><label for=\"{id}\">{label}</label>\
                     <div class=\"config-meta\"><code>{key_escaped}</code><span class=\"badge\">{type_badge}</span><span class=\"badge\">Read-only</span></div></div>\
                     <div class=\"config-control\">{control}</div></div>"
                ));
            } else {
                items.push_str(&format!(
                    "<div class=\"config-item\" data-config-key=\"{key_escaped}\">\
                     <div class=\"config-info\"><label for=\"{id}\">{label}</label>\
                     <div class=\"config-meta\"><code>{key_escaped}</code><span class=\"badge\">{type_badge}</span></div></div>\
                     <div class=\"config-control\">{control}</div></div>"
                ));
            }
        }
        if items.is_empty() {
            continue;
        }
        let group_key = group.key();
        let active = first_panel;
        first_panel = false;
        tabs.push_str(&format!(
            "<button type=\"button\" class=\"tab{}\" role=\"tab\" id=\"tab-{group_key}\" aria-controls=\"panel-{group_key}\" aria-selected=\"{}\" data-tab=\"{group_key}\">{}</button>",
            if active { " active" } else { "" },
            if active { "true" } else { "false" },
            group.title()
        ));
        panels.push_str(&format!(
            "<section class=\"card tab-panel\" id=\"panel-{group_key}\" role=\"tabpanel\" aria-labelledby=\"tab-{group_key}\" data-panel=\"{group_key}\"{}>\
             <h2>{}</h2><div class=\"config-list\">{items}</div></section>",
            if active { "" } else { " hidden" },
            group.title()
        ));
    }
    if !tabs.is_empty() {
        content.push_str(&format!(
            "<nav class=\"tabs\" role=\"tablist\" aria-label=\"Configuration sections\">{tabs}</nav>{panels}"
        ));
    }
    content.push_str(
        "<div id=\"config-toast\" class=\"config-toast\" role=\"status\" aria-live=\"polite\"></div>",
    );
    content.push_str(CONFIG_SCRIPT);
    page_shell("Configuration", "Config", None, &content)
}

const CONFIG_SCRIPT: &str = r#"<script>
(function () {
  var tabs = Array.prototype.slice.call(document.querySelectorAll('[role="tab"]'));
  var panels = Array.prototype.slice.call(document.querySelectorAll('[role="tabpanel"]'));
  var status = document.getElementById('config-toast');
  var hideTimer = null;
  function setStatus(text, kind) {
    if (!status) return;
    if (hideTimer) {
      clearTimeout(hideTimer);
      hideTimer = null;
    }
    status.textContent = text;
    status.className = 'config-toast' + (kind ? ' ' + kind : '');
  }
  function scheduleHideSaved() {
    hideTimer = setTimeout(function () {
      if (status && status.textContent === 'Saved') setStatus('', '');
    }, 1500);
  }
  function selectTab(tab) {
    tabs.forEach(function (candidate) {
      var active = candidate === tab;
      candidate.classList.toggle('active', active);
      candidate.setAttribute('aria-selected', active ? 'true' : 'false');
    });
    panels.forEach(function (panel) {
      panel.hidden = panel.id !== tab.getAttribute('aria-controls');
    });
  }
  tabs.forEach(function (tab, index) {
    tab.addEventListener('click', function () { selectTab(tab); });
    tab.addEventListener('keydown', function (event) {
      var next = null;
      if (event.key === 'ArrowRight') next = tabs[(index + 1) % tabs.length];
      else if (event.key === 'ArrowLeft') next = tabs[(index - 1 + tabs.length) % tabs.length];
      else if (event.key === 'Home') next = tabs[0];
      else if (event.key === 'End') next = tabs[tabs.length - 1];
      if (next) {
        event.preventDefault();
        next.focus();
        selectTab(next);
      }
    });
  });
  document.querySelectorAll('.config-item[data-config-key]').forEach(function (item) {
    var key = item.getAttribute('data-config-key');
    var control = item.querySelector('[data-config-control]');
    if (!control) return;
    var lastSaved = control.value;
    var timer = null;
    function save() {
      clearTimeout(timer);
      timer = null;
      if (control.value === lastSaved) return;
      var value = control.value;
      setStatus('Saving…', 'saving');
      var body = new URLSearchParams();
      body.set('key', key);
      body.set('value', value);
      fetch('/config', {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body: body.toString()
      }).then(function (response) {
        if (!response.ok) {
          return response.text().then(function (text) {
            throw new Error(text.trim() || response.statusText);
          });
        }
        lastSaved = value;
        setStatus('Saved', 'saved');
        scheduleHideSaved();
      }).catch(function (error) {
        setStatus('Error: ' + error.message, 'error-text');
        control.value = lastSaved;
      });
    }
    control.addEventListener('change', save);
    if (control.tagName !== 'SELECT') {
      control.addEventListener('input', function () {
        clearTimeout(timer);
        timer = setTimeout(save, 500);
      });
    }
  });
})();
</script>"#;

fn render_json(state: &WebState) -> String {
    let downloads: Vec<String> = state
        .downloads
        .iter()
        .map(|download| {
            format!(
                "{{\"name\":\"{}\",\"size\":{},\"progress\":{},\"speed\":{},\"network\":\"{}\"}}",
                escape_json(&download.name),
                download.size,
                download.progress,
                download.speed,
                download.network.key()
            )
        })
        .collect();
    let servers: Vec<String> = state
        .servers
        .iter()
        .map(|server| {
            let ping = match server.ping {
                Some(ping) => ping.to_string(),
                None => "null".to_string(),
            };
            format!(
                "{{\"name\":\"{}\",\"address\":\"{}\",\"users\":{},\"files\":{},\"priority\":{},\"connected\":{},\"ping\":{ping},\"description\":\"{}\"}}",
                escape_json(&server.name),
                escape_json(&server.address),
                server.users,
                server.files,
                server.priority,
                server.connected,
                escape_json(&server.description)
            )
        })
        .collect();

    let uploads: Vec<String> = state
        .uploads
        .iter()
        .map(|upload| {
            format!(
                "{{\"peer_name\":\"{}\",\"requested\":{},\"granted\":{},\"status\":\"{}\",\"network\":\"{}\"}}",
                escape_json(&upload.peer_name),
                upload.requested,
                upload.granted,
                escape_json(&upload.status),
                upload.network.key()
            )
        })
        .collect();

    let config: Vec<String> = state
        .config
        .iter()
        .map(|(key, value)| format!("\"{}\":\"{}\"", escape_json(key), escape_json(value)))
        .collect();

    let ed2k_search = render_search_json(
        &state.ed2k_search_query,
        &state.ed2k_search_results,
        state.ed2k_search_error.as_deref(),
    );
    let kad_search = render_search_json(
        &state.kad_search_query,
        &state.kad_search_results,
        state.kad_search_error.as_deref(),
    );

    let kad = match &state.kad {
        Some(row) => format!(
            "{{\"addr\":\"{}\",\"id\":\"{}\",\"nodes\":{},\"value_keys\":{},\"error\":{}}}",
            escape_json(&row.addr),
            escape_json(&row.id),
            row.nodes,
            row.value_keys,
            match &row.error {
                Some(error) => format!("\"{}\"", escape_json(error)),
                None => "null".to_string(),
            }
        ),
        None => "null".to_string(),
    };
    let bittorrent: Vec<String> = state
        .bittorrent
        .iter()
        .map(|torrent| {
            format!(
                "{{\"id\":{},\"name\":\"{}\",\"state\":\"{}\",\"progress_bytes\":{},\"total_bytes\":{},\"uploaded_bytes\":{},\"info_hash\":\"{}\",\"download_bytes_per_sec\":{},\"upload_bytes_per_sec\":{},\"finished\":{}}}",
                torrent.id,
                escape_json(&torrent.name),
                escape_json(&torrent.state),
                torrent.progress_bytes,
                torrent.total_bytes,
                torrent.uploaded_bytes,
                escape_json(&torrent.info_hash),
                torrent.download_bytes_per_sec,
                torrent.upload_bytes_per_sec,
                torrent.finished
            )
        })
        .collect();

    let connection = &state.ed2k_connection;
    let ed2k_connection = format!(
        "{{\"active\":{},\"connected\":{},\"server_name\":{},\"server_address\":{},\"high_id\":{},\"client_id\":{},\"reconnects\":{},\"last_error\":{}}}",
        connection.active,
        connection.connected,
        json_optional_string(connection.server_name.as_deref()),
        json_optional_string(connection.server_address.as_deref()),
        connection.high_id,
        connection
            .client_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| "null".to_string()),
        connection.reconnects,
        json_optional_string(connection.last_error.as_deref())
    );

    let shared_files: Vec<String> = state
        .shared_files
        .iter()
        .map(|file| {
            format!(
                "{{\"name\":\"{}\",\"size\":{},\"hash\":\"{}\",\"priority\":{},\"path\":\"{}\",\"uploading\":{},\"waiting\":{}}}",
                escape_json(&file.name),
                file.size,
                escape_json(&file.hash),
                file.priority,
                escape_json(&file.path),
                file.uploading,
                file.waiting
            )
        })
        .collect();

    format!(
        "{{\"version\":\"{}\",\"downloads\":[{}],\"servers\":[{}],\"uploads\":[{}],\"config\":{{{}}},\"ed2k_search\":{},\"kad_search\":{},\"kad\":{},\"bittorrent\":[{}],\"ed2k_connection\":{},\"shared\":[{}]}}",
        escape_json(&state.version),
        downloads.join(","),
        servers.join(","),
        uploads.join(","),
        config.join(","),
        ed2k_search,
        kad_search,
        kad,
        bittorrent.join(","),
        ed2k_connection,
        shared_files.join(",")
    )
}

fn render_search_json(query: &str, results: &[SearchRow], error: Option<&str>) -> String {
    let results: Vec<String> = results
        .iter()
        .map(|row| {
            format!(
                "{{\"name\":\"{}\",\"size\":{},\"hash\":\"{}\",\"sources\":{}}}",
                escape_json(&row.name),
                row.size,
                escape_json(&row.hash),
                row.sources
            )
        })
        .collect();
    let error = match error {
        Some(error) => format!("\"{}\"", escape_json(error)),
        None => "null".to_string(),
    };
    format!(
        "{{\"query\":\"{}\",\"results\":[{}],\"error\":{}}}",
        escape_json(query),
        results.join(","),
        error
    )
}

fn speed_label(bytes_per_sec: u64) -> String {
    if bytes_per_sec == 0 {
        "0KB/s".to_string()
    } else {
        format!("{}KB/s", (bytes_per_sec / 1024).max(1))
    }
}

fn percent(progress: u64, size: u64) -> String {
    if size == 0 {
        "100%".to_string()
    } else {
        format!("{:.1}%", progress as f64 * 100.0 / size as f64)
    }
}

fn escape(value: &str) -> String {
    // Mirrors the 1.09 `m_XmlEscape` (also `'` -> `&apos;`).
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn escape_json(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            character if character.is_control() => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http_request(
        address: SocketAddr,
        method: &str,
        path: &str,
        cookie: Option<&str>,
        body: &str,
    ) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        let mut request =
            format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
        if let Some(cookie) = cookie {
            request.push_str(&format!("Cookie: {cookie}\r\n"));
        }
        if !body.is_empty() {
            request.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
            request.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        request.push_str("\r\n");
        request.push_str(body);

        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    /// Like [`http_request`], but sends arbitrary raw bytes (server.met uploads).
    fn http_raw_request(
        address: SocketAddr,
        method: &str,
        path: &str,
        cookie: Option<&str>,
        content_type: &str,
        body: &[u8],
    ) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n",
            body.len()
        );
        if let Some(cookie) = cookie {
            request.push_str(&format!("Cookie: {cookie}\r\n"));
        }
        request.push_str("\r\n");
        let mut bytes = request.into_bytes();
        bytes.extend_from_slice(body);
        stream.write_all(&bytes).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    fn sample_server_met(name: &str, port: u16) -> Vec<u8> {
        let entry = lphant_ed2k::servermet::ServerMetEntry {
            ip: u32::from_le_bytes([127, 0, 0, 1]),
            port,
            tags: vec![lphant_ed2k::tags::Tag::new(
                lphant_ed2k::tags::TagId::Id(1),
                lphant_ed2k::tags::TagValue::String(name.to_string()),
            )],
        };
        lphant_ed2k::servermet::serialize_server_met(&[entry])
    }

    fn assert_nav(html: &str, href: &str, class: &str, label: &str) {
        let prefix = format!("<a href=\"{href}\" class=\"{class}\">");
        let start = html
            .find(&prefix)
            .unwrap_or_else(|| panic!("missing nav link {href} ({label})"));
        let rest = &html[start..];
        let end = rest.find("</a>").expect("closed nav link");
        let link = &rest[..end];
        assert!(link.contains("class=\"nav-icon\""), "{link}");
        assert!(link.contains("aria-hidden=\"true\""), "{link}");
        assert!(link.contains(&format!("<span>{label}</span>")), "{link}");
    }

    /// Extracts the `name=value` pair from the first `Set-Cookie` header.
    fn session_cookie(response: &str) -> String {
        response
            .lines()
            .find_map(|line| line.strip_prefix("Set-Cookie: "))
            .and_then(|value| value.split(';').next())
            .expect("Set-Cookie header")
            .trim()
            .to_string()
    }

    #[test]
    fn serves_status_json_and_pages() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 100,
                progress: 50,
                speed: 0,
                network: Network::Ed2k,
            });
            state.servers.push(ServerRow {
                name: "Razorback 2.0".into(),
                address: "195.245.244.243:4661".into(),
                users: 1000,
                files: 2000,
                priority: 1,
                connected: false,
                ping: None,
                description: String::new(),
            });
        }

        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/api/status", None, "");
        worker.join().unwrap().unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("\"downloads\":[{\"name\":\"file.bin\""));
        assert!(response.contains("\"servers\":[{\"name\":\"Razorback 2.0\""));
    }

    #[test]
    fn status_json_includes_network_config_and_search_state() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.downloads.push(DownloadRow {
                name: "download.bin".into(),
                size: 100,
                progress: 50,
                speed: 7,
                network: Network::Kad,
            });
            state.uploads.push(UploadRow {
                peer_name: "peer-1".into(),
                requested: 1_000,
                granted: 250,
                status: "uploading".into(),
                network: Network::Kad,
            });
            state.config = vec![
                ("Language".into(), "en-US".into()),
                ("Weird".into(), "a\"b\\c\n\t\u{1}".into()),
            ];
            state.ed2k_search_query = "ubuntu \"pro\"\n".into();
            state.ed2k_search_results = vec![SearchRow {
                name: "found\\file".into(),
                size: 123,
                hash: "aa\"bb".into(),
                sources: 4,
            }];
            state.ed2k_search_error = Some("err\t\u{1}".into());
            state.kad_search_query = "kad q".into();
            state.kad_search_results = vec![SearchRow {
                name: "kad-file".into(),
                size: 456,
                hash: "ccdd".into(),
                sources: 0,
            }];
        }

        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/api/status", None, "");
        worker.join().unwrap().unwrap();

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        // Existing fields keep their names and values.
        assert!(response.contains("\"version\":\""));
        assert!(response.contains(
            "\"downloads\":[{\"name\":\"download.bin\",\"size\":100,\"progress\":50,\"speed\":7,\"network\":\"kad\"}]"
        ));
        assert!(response.contains("\"servers\":[]"));
        assert!(response.contains(
            "\"uploads\":[{\"peer_name\":\"peer-1\",\"requested\":1000,\"granted\":250,\"status\":\"uploading\",\"network\":\"kad\"}]"
        ));
        assert!(response.contains("\"kad\":null"));
        assert!(response.contains("\"bittorrent\":[]"));
        // Config keys/values and search state are JSON-escaped.
        assert!(response.contains(r#""config":{"Language":"en-US","Weird":"a\"b\\c\n\t\u0001"}"#));
        assert!(response.contains(
            r#""ed2k_search":{"query":"ubuntu \"pro\"\n","results":[{"name":"found\\file","size":123,"hash":"aa\"bb","sources":4}],"error":"err\t\u0001"}"#
        ));
        assert!(response.contains(
            r#""kad_search":{"query":"kad q","results":[{"name":"kad-file","size":456,"hash":"ccdd","sources":0}],"error":null}"#
        ));
    }

    #[test]
    fn requires_login_and_accepts_addlink() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        state.write().unwrap().password = Some(lphant_core::md5::md5_hex(b"secret"));

        let worker = std::thread::spawn(move || {
            for _ in 0..5 {
                let _ = server.serve_once();
            }
        });

        let response = http_request(address, "GET", "/", None, "");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /login"));

        let response = http_request(address, "POST", "/login", None, "password=secret");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        let cookie = session_cookie(&response);
        assert!(cookie.starts_with("lphant_session="));
        assert_ne!(cookie, "lphant_session=ok");
        assert!(response.contains("HttpOnly"));
        assert!(response.contains("SameSite=Strict"));

        let response = http_request(address, "GET", "/", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));

        let response = http_request(
            address,
            "POST",
            "/addlink",
            Some(&cookie),
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%7C1%7C0123456789abcdef0123456789abcdef%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));

        let response = http_request(address, "GET", "/downloads", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().pending_commands,
            vec!["ed2k://|file|a|1|0123456789abcdef0123456789abcdef|/".to_string()]
        );
    }

    #[test]
    fn downloads_page_shows_table_and_addlink_form() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 200,
                progress: 50,
                speed: 0,
                network: Network::Ed2k,
            });
            state.downloads.push(DownloadRow {
                name: "a<b>.iso".into(),
                size: 0,
                progress: 0,
                speed: 0,
                network: Network::Ed2k,
            });
        }

        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/downloads", None, "");
        worker.join().unwrap().unwrap();

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        // Integrated addlink form posting to /addlink with the elink field.
        assert!(response.contains("<form method=\"post\" action=\"/addlink\">"));
        assert!(response.contains("name=\"elink\""));
        assert!(response.contains("Add link"));
        // Listing table: name / network / size / progress columns.
        assert!(response.contains("<th>Name</th><th>Network</th><th>Size</th><th>Progress</th>"));
        assert!(response.contains("<td>file.bin</td>"));
        assert!(response.contains("<td>200</td>"));
        assert!(response.contains("25.0% (50 / 200)"));
        // Zero-size download renders 100% and the name is HTML-escaped.
        assert!(response.contains("<td>a&lt;b&gt;.iso</td>"));
        assert!(response.contains("100% (0 / 0)"));
    }

    #[test]
    fn kad_and_bittorrent_pages_and_json() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.kad = Some(KadRow {
                addr: "0.0.0.0:4672".into(),
                id: "00112233445566778899aabbccddeeff".into(),
                nodes: 7,
                value_keys: 3,
                error: None,
            });
            state.bittorrent.push(BtRow {
                id: 0,
                name: "payload.bin".into(),
                state: "live".into(),
                progress_bytes: 6,
                total_bytes: 12,
                uploaded_bytes: 2048,
                info_hash: "ffeeddccbbaa99887766554433221100ffeeddcc".into(),
                download_bytes_per_sec: 1024,
                upload_bytes_per_sec: 8,
                finished: false,
            });
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let _ = server.serve_once();
            }
        });

        let response = http_request(address, "GET", "/KadPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("0.0.0.0:4672"));
        assert!(response.contains("00112233445566778899aabbccddeeff"));
        assert!(response.contains("<td>7</td>"));

        let response = http_request(address, "GET", "/bittorrent", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<td>payload.bin</td>"));
        assert!(response.contains("50.0% (6 / 12)"));
        assert!(response.contains("<td>2048</td>"));
        assert!(response.contains("<td>live</td>"));

        let response = http_request(address, "GET", "/api/status", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("\"kad\":{\"addr\":\"0.0.0.0:4672\""));
        assert!(response.contains("\"bittorrent\":[{\"id\":0,\"name\":\"payload.bin\""));
        assert!(response.contains(
            "\"uploaded_bytes\":2048,\"info_hash\":\"ffeeddccbbaa99887766554433221100ffeeddcc\",\"download_bytes_per_sec\":1024,\"upload_bytes_per_sec\":8"
        ));
        assert!(response.contains("\"nodes\":7"));

        worker.join().unwrap();
    }

    #[test]
    fn downloads_page_empty_still_shows_form() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/downloads", None, "");
        worker.join().unwrap().unwrap();

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<form method=\"post\" action=\"/addlink\">"));
        assert!(response.contains("name=\"elink\""));
        assert!(response.contains(
            "<tr><td class=\"empty\" colspan=\"8\">No downloads yet. Add an eDonkey link or a torrent above.</td></tr>"
        ));
    }

    #[test]
    fn files_page_renders_shared_files_and_priority_controls() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.config = vec![(
                "SharedFolders".into(),
                "/tmp/Lphant/Downloads, /srv/share".into(),
            )];
            state.shared_files = vec![SharedRow {
                name: "shared<&>.bin".into(),
                size: 123,
                hash: "4152056eb61a3333d54aeb51bc442b8d".into(),
                priority: 2,
                path: "/tmp/Lphant/Downloads/shared.bin".into(),
                uploading: 1,
                waiting: 2,
            }];
            state.uploads.push(UploadRow {
                peer_name: "peer-1".into(),
                requested: 100,
                granted: 50,
                status: "uploading".into(),
                network: Network::Ed2k,
            });
        }
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let _ = server.serve_once();
            }
        });
        let response = http_request(address, "GET", "/files", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Files</title>"));
        assert_nav(&response, "/files", "normal active", "Files");
        assert!(
            response.contains("<span class=\"stat-label\">Shared files</span><strong>1</strong>")
        );
        assert!(response.contains("<code>/tmp/Lphant/Downloads</code>"));
        assert!(response.contains("<code>/srv/share</code>"));
        assert!(response.contains("shared&lt;&amp;&gt;.bin"));
        assert!(response.contains("4152056eb61a3333d54aeb51bc442b8d"));
        assert!(response.contains("data-shared-priority"));
        assert!(response.contains("<option value=\"2\" selected>High</option>"));
        assert!(response.contains("shared-priority"));
        assert!(response.contains(
            "<thead><tr><th>#</th><th>Name</th><th>Size</th><th>Hash</th><th>Priority</th><th>Path</th></tr></thead>"
        ));
        assert!(!response.contains("<th>Uploading</th>"));
        assert!(!response.contains("<th>Waiting</th>"));
        assert!(!response.contains("Uploading peers"));
        assert!(response.contains("<td>shared&lt;&amp;&gt;.bin</td>"));

        let response = http_request(address, "GET", "/api/status", None, "");
        assert!(response.contains(
            "\"shared\":[{\"name\":\"shared<&>.bin\",\"size\":123,\"hash\":\"4152056eb61a3333d54aeb51bc442b8d\",\"priority\":2,\"path\":\"/tmp/Lphant/Downloads/shared.bin\",\"uploading\":1,\"waiting\":2}]"
        ));
        worker.join().unwrap();

        let empty = render_files(&WebState::default());
        assert!(empty.contains("No shared files yet."));
        assert!(empty.contains("Not configured"));
    }

    #[test]
    fn files_controls_queue_priority_commands_for_the_repl() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        let worker = std::thread::spawn(move || {
            let _ = server.serve_once();
        });
        let response = http_request(
            address,
            "POST",
            "/control",
            None,
            "action=shared-priority&hash=4152056EB61A3333D54AEB51BC442B8D&value=2",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /files"), "{response}");
        worker.join().unwrap();
        assert_eq!(
            state.write().unwrap().take_commands(),
            vec!["sharedpriority 4152056eb61a3333d54aeb51bc442b8d 2".to_string()]
        );
    }

    #[test]
    fn status_page_shows_only_version_and_connection_details() {
        let mut state = WebState {
            version: "0.5.8".into(),
            ed2k_connection: Ed2kConnectionRow {
                active: true,
                connected: true,
                server_name: Some("MockServer".into()),
                server_address: Some("127.0.0.1:4661".into()),
                high_id: true,
                client_id: Some(12345),
                reconnects: 1,
                last_error: None,
            },
            config: vec![
                ("ID".into(), "777".into()),
                ("UserName".into(), "alice".into()),
                ("KadID".into(), "config-kad-id".into()),
                ("KadIP".into(), "10.0.0.5".into()),
            ],
            ..WebState::default()
        };
        state.servers.push(ServerRow {
            name: "MockServer".into(),
            address: "127.0.0.1:4661".into(),
            users: 10,
            files: 20,
            priority: 1,
            connected: true,
            ping: Some(5),
            description: String::new(),
        });
        state.kad = Some(KadRow {
            id: "kad-node-id".into(),
            ..KadRow::default()
        });
        state.bittorrent.push(BtRow::default());
        let html = render_status(&state);
        assert!(html.contains("<title>Status</title>"));
        assert!(html.contains("<span class=\"badge\">v0.5.8</span>"));
        assert!(html.contains("<h2 class=\"status-title connected\">Connected</h2>"));
        assert!(!html.contains("<span class=\"badge\">Connected</span>"));
        assert!(html.contains("MockServer"));
        assert!(html.contains("127.0.0.1:4661"));
        assert!(html.contains("HighID"));
        assert!(html.contains("12345"));
        assert!(html.contains("Reconnects"));
        assert!(html.contains("<h2>Runtime</h2>"));
        assert!(html.contains("<tr><th>eDonkey ID</th><td>12345</td></tr>"));
        assert!(html.contains(
            "<tr><th>eDonkey Username</th><td><form method=\"post\" action=\"/status/username\" class=\"inline-form\">"
        ));
        assert!(html.contains("name=\"username\" type=\"text\" value=\"alice\""));
        assert!(html.contains("<button type=\"submit\" class=\"secondary\">Save</button>"));
        assert!(html.contains("id=\"status-username-status\""));
        assert!(html.contains("fetch('/status/username'"));
        assert!(html.contains("button.textContent = 'Working…'"));
        assert!(html.contains("window.location.href = '/status'"));
        assert!(html.contains("name=\"username\" type=\"text\" value=\"alice\""));
        assert!(html.contains("<tr><th>Kad ID</th><td>kad-node-id</td></tr>"));
        assert!(html.contains("<tr><th>Kad IP</th><td>10.0.0.5</td></tr>"));
        assert!(!html.contains("<h2>Servers</h2>"));
        assert!(!html.contains("data-server-priority"));
        assert!(!html.contains("<span class=\"stat-label\">Downloads</span>"));
        assert!(!html.contains("<span class=\"stat-label\">Kad</span>"));
        assert!(!html.contains("<span class=\"stat-label\">BitTorrent</span>"));
    }

    #[test]
    fn status_runtime_falls_back_to_configured_values() {
        let state = WebState {
            config: vec![
                ("ID".into(), "777".into()),
                ("UserName".into(), String::new()),
                ("KadID".into(), "config-kad-id".into()),
                ("KadIP".into(), "10.0.0.5".into()),
            ],
            ..WebState::default()
        };
        let html = render_status(&state);
        assert!(html.contains("<h2>Runtime</h2>"));
        assert!(html.contains("<tr><th>eDonkey ID</th><td>777</td></tr>"));
        assert!(html.contains("name=\"username\" type=\"text\" value=\"\""));
        assert!(html.contains("<tr><th>Kad ID</th><td>config-kad-id</td></tr>"));
        assert!(html.contains("<tr><th>Kad IP</th><td>10.0.0.5</td></tr>"));
    }

    #[test]
    fn status_username_updates_via_control_command() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut guard = state.write().unwrap();
            guard.password = Some(lphant_core::md5::md5_hex(b"secret"));
            guard.sessions.push("test-token".into());
        }
        let worker = std::thread::spawn(move || {
            for _ in 0..6 {
                let _ = server.serve_once();
            }
        });
        let cookie = Some("lphant_session=test-token");

        // Requires login.
        let response = http_request(address, "POST", "/status/username", None, "username=other");
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /login"), "{response}");

        let response = http_request(
            address,
            "POST",
            "/status/username",
            cookie,
            "username=new%20name",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /status"), "{response}");

        for bad in ["username=", "username=a%0Ab", "username=bad%0Dname"] {
            let response = http_request(address, "POST", "/status/username", cookie, bad);
            assert!(
                response.starts_with("HTTP/1.1 400 Bad Request"),
                "{bad}: {response}"
            );
        }
        let too_long = format!("username={}", "a".repeat(257));
        let response = http_request(address, "POST", "/status/username", cookie, &too_long);
        assert!(
            response.starts_with("HTTP/1.1 400 Bad Request"),
            "{response}"
        );

        worker.join().unwrap();
        assert_eq!(
            state.write().unwrap().take_commands(),
            vec!["setconfig UserName new name".to_string()]
        );
    }

    #[test]
    fn server_page_renders_connection_and_priority_controls() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.ed2k_connection = Ed2kConnectionRow {
                active: true,
                connected: true,
                server_name: Some("MockServer".into()),
                server_address: Some("127.0.0.1:4661".into()),
                high_id: true,
                client_id: Some(12345),
                reconnects: 2,
                last_error: None,
            };
            state.servers = vec![
                ServerRow {
                    name: "MockServer".into(),
                    address: "127.0.0.1:4661".into(),
                    users: 10,
                    files: 20,
                    priority: 2,
                    connected: true,
                    ping: Some(42),
                    description: "test server".into(),
                },
                ServerRow {
                    name: "Other".into(),
                    address: "10.0.0.2:4661".into(),
                    users: 0,
                    files: 0,
                    priority: 0,
                    connected: false,
                    ping: None,
                    description: String::new(),
                },
            ];
        }
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let _ = server.serve_once();
            }
        });

        let response = http_request(address, "GET", "/server", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Servers</title>"));
        assert!(response.contains("<h1>Servers</h1>"));
        assert_nav(&response, "/servers", "normal active", "Servers");
        let files_nav = response.find("href=\"/files\"").unwrap();
        let servers_nav = response.find("href=\"/servers\"").unwrap();
        assert!(files_nav < servers_nav, "Files tab must precede Servers");
        assert!(response.contains("<span class=\"badge ok\">Connected</span>"));
        assert!(response.contains("MockServer"));
        assert!(response.contains("HighID"));
        assert!(response.contains("12345"));
        assert!(response.contains("Disconnect"));
        assert!(response.contains("Refresh list"));
        assert!(response.contains("data-server-priority"));
        assert!(response.contains("<option value=\"2\" selected>High</option>"));
        assert!(response.contains("<option value=\"0\" selected>Low</option>"));
        assert!(response.contains("42 ms"));
        assert!(response.contains("test server"));
        assert!(response.contains(">Connect</button>"));

        let response = http_request(address, "GET", "/api/status", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains(
            "\"name\":\"MockServer\",\"address\":\"127.0.0.1:4661\",\"users\":10,\"files\":20,\"priority\":2,\"connected\":true,\"ping\":42,\"description\":\"test server\""
        ));
        assert!(response.contains(
            "\"ed2k_connection\":{\"active\":true,\"connected\":true,\"server_name\":\"MockServer\",\"server_address\":\"127.0.0.1:4661\",\"high_id\":true,\"client_id\":12345,\"reconnects\":2,\"last_error\":null}"
        ));

        worker.join().unwrap();

        let offline = render_server(&WebState::default());
        assert!(offline.contains("Not Connected"));
        assert!(!offline.contains("<th>Target</th>"));
        assert!(!offline.contains("eDonkey service is not active"));
        assert!(offline.contains("disabled"));
        assert!(!offline.contains(">Disconnect</button>"));
        assert!(offline.contains("No servers loaded yet."));
    }

    #[test]
    fn server_controls_queue_commands_for_the_repl() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        let worker = std::thread::spawn(move || {
            for _ in 0..4 {
                let _ = server.serve_once();
            }
        });
        for body in [
            "action=connect&index=2",
            "action=disconnect",
            "action=servers-refresh",
            "action=server-priority&index=1&value=2",
        ] {
            let response = http_request(address, "POST", "/control", None, body);
            assert!(
                response.starts_with("HTTP/1.1 302 Found"),
                "{body}: {response}"
            );
            assert!(response.contains("Location: /server"), "{body}: {response}");
        }
        worker.join().unwrap();
        assert_eq!(
            state.write().unwrap().take_commands(),
            vec![
                "connect 2".to_string(),
                "disconnect".to_string(),
                "servers refresh".to_string(),
                "priority servers 2 1".to_string(),
            ]
        );
    }

    #[test]
    fn servers_page_loads_server_met_from_file_and_url() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let met_url_addr = listener.local_addr().unwrap();
        let met = sample_server_met("LoadedServer", 4661);
        let served_met = met.clone();
        let met_server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                served_met.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.write_all(&served_met).unwrap();
            stream.flush().unwrap();
        });

        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        state.write().unwrap().config = vec![(
            "ServerMetUri".into(),
            "https://example.test/server.met".into(),
        )];
        let worker = std::thread::spawn(move || {
            for _ in 0..6 {
                let _ = server.serve_once();
            }
        });

        let page = http_request(address, "GET", "/server", None, "");
        assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
        assert!(page.contains("id=\"server-load-url-form\""), "{page}");
        assert!(page.contains("action=\"/servers/load-url\""), "{page}");
        assert!(page.contains("id=\"server-met-uri\""), "{page}");
        assert!(
            page.contains("value=\"https://example.test/server.met\""),
            "{page}"
        );
        assert!(page.contains("id=\"server-load-file-form\""), "{page}");
        assert!(page.contains("action=\"/servers/load-file\""), "{page}");
        assert!(page.contains("type=\"file\""), "{page}");
        assert!(page.contains("Load from URL"), "{page}");
        assert!(page.contains("Load from File"), "{page}");
        assert!(page.contains("fetch('/servers/load-url'"), "{page}");
        assert!(page.contains("fetch('/servers/load-file'"), "{page}");

        let config = http_request(address, "GET", "/config", None, "");
        assert!(config.starts_with("HTTP/1.1 200 OK"), "{config}");
        assert!(
            !config.contains("data-config-key=\"ServerMetUri\""),
            "{config}"
        );

        let bad_url = http_request(
            address,
            "POST",
            "/servers/load-url",
            None,
            "url=file:///etc/passwd",
        );
        assert!(bad_url.starts_with("HTTP/1.1 400 Bad Request"), "{bad_url}");
        assert!(state.read().unwrap().pending_commands.is_empty());

        let bad_file = http_raw_request(
            address,
            "POST",
            "/servers/load-file",
            None,
            "application/octet-stream",
            b"not a server.met",
        );
        assert!(
            bad_file.starts_with("HTTP/1.1 400 Bad Request"),
            "{bad_file}"
        );
        assert!(state.read().unwrap().pending_commands.is_empty());

        let file_response = http_raw_request(
            address,
            "POST",
            "/servers/load-file",
            None,
            "application/octet-stream",
            &met,
        );
        assert!(
            file_response.starts_with("HTTP/1.1 200 OK"),
            "{file_response}"
        );
        assert!(
            file_response.contains("servers loaded: 1 server(s)"),
            "{file_response}"
        );
        let commands = state.write().unwrap().take_commands();
        assert_eq!(commands.len(), 1, "{commands:?}");
        let upload_path = commands[0]
            .strip_prefix("servers import ")
            .expect("import command")
            .to_string();
        assert_eq!(std::fs::read(&upload_path).unwrap(), met);
        let _ = std::fs::remove_file(&upload_path);

        let url = format!("http://{met_url_addr}/server.met");
        let url_response = http_request(
            address,
            "POST",
            "/servers/load-url",
            None,
            &format!("url={url}"),
        );
        assert!(
            url_response.starts_with("HTTP/1.1 200 OK"),
            "{url_response}"
        );
        assert!(
            url_response.contains("servers loaded: 1 server(s)"),
            "{url_response}"
        );
        let commands = state.write().unwrap().take_commands();
        assert_eq!(commands.len(), 2, "{commands:?}");
        assert_eq!(commands[0], format!("setconfig ServerMetUri {url}"));
        let upload_path = commands[1]
            .strip_prefix("servers import ")
            .expect("import command")
            .to_string();
        assert_eq!(std::fs::read(&upload_path).unwrap(), met);
        let _ = std::fs::remove_file(&upload_path);

        worker.join().unwrap();
        met_server.join().unwrap();
    }

    #[test]
    fn config_post_queues_setconfig_commands() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.config = vec![
                ("MaxConnections".into(), "140".into()),
                ("Language".into(), "en-US".into()),
            ];
            state.config_types = vec![
                ("MaxConnections".into(), "int".into()),
                ("Language".into(), "string".into()),
            ];
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..7 {
                let _ = server.serve_once();
            }
        });

        // The config page renders tabbed, auto-saving rows and current values.
        let response = http_request(address, "GET", "/config", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("role=\"tablist\""));
        assert!(response.contains("<h2>eDonkey / Kad</h2>"));
        assert!(response.contains("<h2>Advanced</h2>"));
        assert!(response.contains("<code>MaxConnections</code>"));
        assert!(response.contains("data-config-key=\"MaxConnections\""));
        assert!(response
            .contains("type=\"number\" step=\"1\" min=\"0\" data-config-control value=\"140\""));
        assert!(response.contains("<option value=\"en-US\" selected>en-US</option>"));
        assert!(!response.contains("Add custom setting"));

        // Changing an existing key redirects back to /config and queues the
        // real typed update for the session.
        let response = http_request(
            address,
            "POST",
            "/config",
            None,
            "key=MaxConnections&value=200",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /config"));

        // A new key is appended.
        let response = http_request(
            address,
            "POST",
            "/config",
            None,
            "key=WebInterfacePort&value=4711",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /config"));

        // An empty key changes nothing.
        let response = http_request(address, "POST", "/config", None, "key=&value=nope");
        assert!(response.starts_with("HTTP/1.1 302 Found"));

        // Missing or malformed values are rejected outright.
        let response = http_request(address, "POST", "/config", None, "key=Language&value=");
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
        let response = http_request(address, "POST", "/config", None, "key=Language&value=a%0Ab");
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));

        let response = http_request(address, "GET", "/config", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("value=\"140\""));
        assert!(response.contains("<option value=\"en-US\" selected>en-US</option>"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().pending_commands,
            vec![
                "setconfig MaxConnections 200".to_string(),
                "setconfig WebInterfacePort 4711".to_string(),
            ]
        );
    }

    #[test]
    fn config_page_groups_keys_and_uses_typed_controls() {
        let state = WebState {
            config: vec![
                ("MaxConnections".into(), "140".into()),
                ("MaxDownloadRate".into(), "55".into()),
                ("CompressionMethod".into(), "Zip".into()),
                ("TCPPort".into(), "4662".into()),
                (
                    "ServerMetUri".into(),
                    "https://example.test/server.met".into(),
                ),
                ("AllowViewShared".into(), "Nobody".into()),
                ("TempFolders".into(), "/tmp/Lphant/Temp".into()),
                ("AutoReconnectKad".into(), "False".into()),
                ("KadID".into(), String::new()),
                ("WebInterfacePort".into(), "0".into()),
                ("ClientObfuscationEnabled".into(), "True".into()),
                ("BTListenPort".into(), "51413".into()),
                ("BTSeedRatio".into(), "130".into()),
                ("BTSeedTime".into(), "24".into()),
                ("Language".into(), "en-US".into()),
                ("ID".into(), "0".into()),
                ("CustomThing".into(), "x".into()),
            ],
            config_types: vec![
                ("MaxConnections".into(), "int".into()),
                ("MaxDownloadRate".into(), "float".into()),
                ("CompressionMethod".into(), "enum".into()),
                ("TCPPort".into(), "ushort".into()),
                ("ServerMetUri".into(), "string".into()),
                ("AllowViewShared".into(), "enum".into()),
                ("TempFolders".into(), "string[]".into()),
                ("AutoReconnectKad".into(), "bool".into()),
                ("KadID".into(), "string".into()),
                ("WebInterfacePort".into(), "ushort".into()),
                ("ClientObfuscationEnabled".into(), "bool".into()),
                ("BTListenPort".into(), "ushort".into()),
                ("BTSeedRatio".into(), "int".into()),
                ("BTSeedTime".into(), "int".into()),
                ("Language".into(), "string".into()),
                ("ID".into(), "uint".into()),
                ("CustomThing".into(), "string".into()),
            ],
            ..WebState::default()
        };

        let html = render_config(&state);
        for heading in [
            "<h2>eDonkey / Kad</h2>",
            "<h2>BitTorrent</h2>",
            "<h2>Network</h2>",
            "<h2>Files / Sharing</h2>",
            "<h2>Advanced</h2>",
            "<h2>Other</h2>",
        ] {
            assert!(html.contains(heading), "missing {heading}");
        }
        for removed in [
            "<h2>Kad</h2>",
            "<h2>Runtime</h2>",
            "<h2>Web / Remote / Interfaces</h2>",
            "<h2>Web Cache / Proxy</h2>",
            "<h2>Privacy / Obfuscation</h2>",
            "<h2>Advanced / Runtime</h2>",
        ] {
            assert!(!html.contains(removed), "unexpected heading {removed}");
        }
        // Groups are presented as tabs/panels; only the Save of the custom
        // setting form remains (no per-row Save button).
        assert!(html.contains("role=\"tablist\""));
        for tab in [
            "ed2k",
            "bittorrent",
            "network",
            "files",
            "advanced",
            "other",
        ] {
            assert!(
                html.contains(&format!("role=\"tab\" id=\"tab-{tab}\"")),
                "{tab}"
            );
            assert!(
                html.contains(&format!("id=\"panel-{tab}\" role=\"tabpanel\"")),
                "{tab}"
            );
        }
        for removed in ["kad", "web", "webcache", "privacy", "runtime"] {
            assert!(
                !html.contains(&format!("id=\"tab-{removed}\"")),
                "unexpected tab {removed}"
            );
        }
        assert_eq!(html.matches(">Save</button>").count(), 0);
        assert!(!html.contains("Add custom setting"));
        assert!(!html.contains("ServerMetUri"));
        assert!(html.contains("<code>TCPPort</code>"));
        // Numeric controls carry readable unit suffixes.
        assert!(html.contains("<div class=\"input-with-unit\">"), "{html}");
        assert!(html.contains("<span class=\"unit\">KB/s</span>"), "{html}");
        assert!(
            html.contains("<span class=\"unit\">connections</span>"),
            "{html}"
        );
        assert!(html.contains("<span class=\"unit\">%</span>"), "{html}");
        assert!(html.contains("<span class=\"unit\">hours</span>"), "{html}");
        assert!(!html.contains("WebCacheEnabled"), "{html}");
        assert!(!html.contains("BTUpSpeedBalance"), "{html}");
        assert!(html.contains("min-height:44px"));
        assert!(html.contains("data-config-control"));
        assert!(html.contains("Saving…"));
        // Tabs follow the declared group order.
        let mut previous = 0;
        for tab in [
            "ed2k",
            "bittorrent",
            "network",
            "files",
            "advanced",
            "other",
        ] {
            let position = html.find(&format!("id=\"tab-{tab}\"")).unwrap();
            assert!(position >= previous, "unexpected tab order at {tab}");
            previous = position;
        }
        // eDonkey group: number, two enum selects and comma-separated list.
        assert!(
            html.contains("type=\"number\" step=\"1\" min=\"0\" data-config-control value=\"140\"")
        );
        assert!(html.contains("<option value=\"Zip\" selected>Zip</option>"));
        assert!(html.contains("<option value=\"GZip\">GZip</option>"));
        assert!(html.contains("<option value=\"Friends\">Friends</option>"));
        assert!(html.contains("<option value=\"All\">All</option>"));
        assert!(html.contains("placeholder=\"comma-separated list\""));
        assert!(html.contains("data-config-key=\"BTListenPort\""), "{html}");
        assert!(
            html.contains(
                "type=\"number\" step=\"1\" min=\"0\" max=\"65535\" data-config-control value=\"51413\""
            ),
            "{html}"
        );
        // Kad bool select; Web port bounds; BT decimal bounds; Language select.
        assert!(html.contains("<option value=\"False\" selected>False</option>"));
        assert!(html.contains("<option value=\"True\">True</option>"));
        assert!(html.contains(
            "type=\"number\" step=\"1\" min=\"0\" max=\"65535\" data-config-control value=\"0\""
        ));
        assert!(html.contains("<option value=\"en-US\" selected>en-US</option>"));
        // Runtime keys are not part of Config at all.
        assert!(!html.contains("<span class=\"badge\">Read-only</span>"));
        assert!(!html.contains("<span class=\"config-status\">Read-only</span>"));
        assert!(!html.contains("data-config-key=\"KadID\""));
        assert!(!html.contains("data-config-key=\"ID\""));
        assert!(!html.contains("<code>KadID</code>"));
        assert!(!html.contains("<code>ID</code>"));
        assert!(!html.contains(">eDonkey ID</label>"));
        assert!(!html.contains(">eDonkey Username</label>"));
        assert!(!html.contains("<span class=\"config-status\" aria-live=\"polite\"></span>"));
        assert!(html.contains(
            "<div id=\"config-toast\" class=\"config-toast\" role=\"status\" aria-live=\"polite\"></div>"
        ));
        assert!(html.contains("position:fixed;right:24px;bottom:24px"));
        // Keys inside each panel are sorted alphabetically by visible label.
        let ordered_keys = ["AutoReconnectKad", "CompressionMethod", "MaxConnections"];
        let mut previous_key = 0;
        for key in ordered_keys {
            let position = html.find(&format!("<code>{key}</code>")).unwrap();
            assert!(position >= previous_key, "unexpected key order at {key}");
            previous_key = position;
        }
        // The shared rate limits now live in the Network tab.
        let max_download = html.find("<code>MaxDownloadRate</code>").unwrap();
        let tcp_port = html.find("<code>TCPPort</code>").unwrap();
        assert!(max_download < tcp_port, "unexpected Network key order");
        assert!(html.contains("<span class=\"unit\">KB/s</span>"));
        // Unknown keys land in Other and remain editable.
        assert!(html.contains("data-config-key=\"CustomThing\""));
    }

    #[test]
    fn config_catalog_covers_all_43_default_keys() {
        let config = lphant_core::config::Config::lphant_defaults();
        assert_eq!(config.properties.len(), 43);
        for property in &config.properties {
            assert_ne!(
                config_group(&property.key),
                ConfigGroup::Other,
                "default key {} is not grouped",
                property.key
            );
        }
        assert_eq!(config_group("BTListenPort"), ConfigGroup::BitTorrent);
        assert_eq!(config_unit("BTListenPort"), None);
        assert_eq!(config_label("BTListenPort"), "BitTorrent Listen Port");
        assert_eq!(config_group("MaxConnections"), ConfigGroup::Ed2k);
        assert_eq!(config_group("AutoReconnectKad"), ConfigGroup::Ed2k);
        assert_eq!(config_group("KadID"), ConfigGroup::Runtime);
        assert_eq!(config_group("KadIP"), ConfigGroup::Runtime);
        assert_eq!(config_group("TCPPort"), ConfigGroup::Network);
        assert_eq!(config_group("MaxDownloadRate"), ConfigGroup::Network);
        assert_eq!(config_group("MaxUploadRate"), ConfigGroup::Network);
        assert_eq!(config_group("ServerMetUri"), ConfigGroup::Advanced);
        assert_eq!(config_group("DownloadServerMet"), ConfigGroup::Advanced);
        assert_eq!(config_group("BTSeedRatio"), ConfigGroup::BitTorrent);
        assert_eq!(config_group("Language"), ConfigGroup::Advanced);
        assert_eq!(config_group("MessageFilter"), ConfigGroup::Advanced);
        assert_eq!(config_group("TempFolders"), ConfigGroup::Files);
        assert_eq!(config_group("ID"), ConfigGroup::Runtime);
        assert_eq!(config_group("UserName"), ConfigGroup::Runtime);
        assert_eq!(config_unit("MaxDownloadRate"), Some("KB/s"));
        assert_eq!(config_unit("MaxUploadRate"), Some("KB/s"));
        assert_eq!(config_unit("BTSeedRatio"), Some("%"));
        assert_eq!(config_unit("BTSeedTime"), Some("hours"));
        assert_eq!(config_unit("TCPPort"), None);
        assert!(config_is_readonly("KadID"));
        assert!(config_is_readonly("KadIP"));
        assert!(config_is_readonly("ID"));
        assert_eq!(config_label("MaxConnections"), "Max Connections");
        assert_eq!(config_label("TCPPort"), "TCP Port");
        assert_eq!(config_label("ID"), "eDonkey ID");
        assert_eq!(config_label("UserName"), "eDonkey Username");
    }

    #[test]
    fn config_post_requires_login() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.password = Some(lphant_core::md5::md5_hex(b"secret"));
            state.sessions.push("test-token".into());
            state.config = vec![("Language".into(), "en-US".into())];
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let _ = server.serve_once();
            }
        });

        // Without the session cookie the POST never reaches the handler.
        let response = http_request(address, "POST", "/config", None, "key=Language&value=es");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /login"));
        assert!(state.read().unwrap().pending_commands.is_empty());

        let response = http_request(
            address,
            "POST",
            "/config",
            Some("lphant_session=test-token"),
            "key=Language&value=es-ES",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /config"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().pending_commands,
            vec!["setconfig Language es-ES".to_string()]
        );
    }

    #[test]
    fn invalid_addlink_is_rejected() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        let worker = std::thread::spawn(move || {
            for _ in 0..6 {
                let _ = server.serve_once();
            }
        });

        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "elink=http%3A%2F%2Fexample",
        );
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%0Ab%7C1%7CH%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
        // Missing `file` marker.
        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "elink=ed2k%3A%2F%2F%7Cc%7C1%7C0123456789abcdef0123456789abcdef%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
        // Non-numeric size.
        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%7Cbig%7C0123456789abcdef0123456789abcdef%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
        // Short hash.
        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%7C1%7C0123%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
        let response = http_request(address, "POST", "/addlink", None, "elink=");
        assert!(response.starts_with("HTTP/1.1 302 Found"));

        worker.join().unwrap();
        assert!(state.read().unwrap().pending_commands.is_empty());
    }

    #[test]
    fn uploads_page_renders_queue_state() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.uploads.push(UploadRow {
                peer_name: "peer-1".into(),
                requested: 1_000,
                granted: 0,
                status: "waiting".into(),
                network: Network::Ed2k,
            });
            state.uploads.push(UploadRow {
                peer_name: "a<b>".into(),
                requested: 5_000,
                granted: 250,
                status: "uploading".into(),
                network: Network::Ed2k,
            });
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let _ = server.serve_once();
            }
        });

        let response = http_request(address, "GET", "/uploads", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains(
            "<th>Peer / Torrent</th><th>Network</th><th>Uploaded</th><th>Requested</th><th>Status</th>"
        ));
        assert!(response.contains(
            "<td>peer-1</td><td><span class=\"badge\">eDonkey</span></td><td>0</td><td>1000</td><td>waiting</td>"
        ));
        assert!(response.contains(
            "<td>a&lt;b&gt;</td><td><span class=\"badge\">eDonkey</span></td><td>250</td><td>5000</td><td>uploading</td>"
        ));

        let response = http_request(address, "GET", "/api/status", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains(
            "\"uploads\":[{\"peer_name\":\"peer-1\",\"requested\":1000,\"granted\":0,\"status\":\"waiting\",\"network\":\"ed2k\"}"
        ));

        let response = http_request(address, "GET", "/status", None, "");
        assert!(response.contains("status-title disconnected\">Not Connected"));
        assert!(response.contains("<span class=\"badge\">v"));
        assert!(!response.contains("<span class=\"stat-label\">Uploads</span>"));

        worker.join().unwrap();
    }

    #[test]
    fn uploads_page_empty_renders_none_row() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/uploads", None, "");
        worker.join().unwrap().unwrap();

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response
            .contains("<tr><td class=\"empty\" colspan=\"5\">No uploads right now.</td></tr>"));
    }

    #[test]
    fn amuleweb_login_and_welcome_parity() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.password = Some(lphant_core::md5::md5_hex(b"secret"));
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 200,
                progress: 50,
                speed: 0,
                network: Network::Ed2k,
            });
            state.servers.push(ServerRow {
                name: "Razorback 2.0".into(),
                address: "195.245.244.243:4661".into(),
                users: 1000,
                files: 2000,
                priority: 1,
                connected: false,
                ping: None,
                description: String::new(),
            });
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..9 {
                let _ = server.serve_once();
            }
        });

        // `/login` is canonical and posts back to `/login`.
        let response = http_request(address, "GET", "/login", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(response.contains("<title>Login</title>"), "{response}");
        assert!(
            response.contains("<form method=\"post\" action=\"/login\" autocomplete=\"on\">"),
            "{response}"
        );
        assert!(response.contains("name=\"Password\""), "{response}");
        assert!(response.contains("autocomplete=\"current-password\""));
        assert!(response.contains("autocomplete=\"username\""));
        assert!(response.contains("name=\"username\""));
        assert!(response.contains("autocomplete=\"on\""));
        assert!(response
            .contains("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"));
        assert!(response.contains("<label for=\"password\">Password</label>"));

        // Legacy .asp routes redirect to clean canonical paths.
        let response = http_request(address, "GET", "/LoginPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /login"), "{response}");
        let response = http_request(address, "GET", "/logon.asp?psw=secret", None, "");
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(
            response.contains("Location: /login?psw=secret"),
            "{response}"
        );

        // Wrong password re-renders the form with an alert, without a cookie.
        let response = http_request(address, "POST", "/login", None, "Password=wrong");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("Incorrect password. Try again."));
        assert!(response.contains("role=\"alert\""));
        assert!(!response.contains("Set-Cookie: lphant_session="));

        // Correct password (3.51 field name) -> 302 to home (`/`).
        let response = http_request(address, "POST", "/login", None, "Password=secret");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /\r\n"));
        let cookie = session_cookie(&response);
        assert_ne!(cookie, "lphant_session=ok");
        assert!(cookie.starts_with("lphant_session="));

        // Home: `<title>Home</title>`, amuleweb nav, real counts.
        let response = http_request(address, "GET", "/", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(response.contains("<title>Home</title>"), "{response}");
        assert_nav(&response, "/", "normal active", "Home");
        assert_nav(&response, "/search", "normal", "Search");
        assert_nav(&response, "/config", "normal", "Config");
        assert_nav(&response, "/status", "normal", "Status");
        assert_nav(&response, "/logout", "normal", "Logout");
        assert!(response.contains("<a href=\"/?network=edk\" class=\"filter\">eDonkey / Kad</a>"));
        assert!(response.contains("<td>file.bin</td>"), "{response}");

        // Legacy welcome routes redirect to `/`.
        let response = http_request(address, "GET", "/WelcomePage.asp", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /\r\n"), "{response}");

        // Unauthenticated .asp pages bounce to the login form, like `/`.
        let response = http_request(address, "GET", "/DownloadsPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /login"));

        // An already validated session is taken straight home.
        let response = http_request(address, "GET", "/login", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /\r\n"));

        worker.join().unwrap();
    }

    #[test]
    fn forged_cookies_are_rejected_and_logout_revokes_sessions() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        state.write().unwrap().password = Some(lphant_core::md5::md5_hex(b"secret"));

        let worker = std::thread::spawn(move || {
            for _ in 0..6 {
                let _ = server.serve_once();
            }
        });

        // The old static cookie and a made-up token both fail.
        for forged in ["lphant_session=ok", "lphant_session=deadbeef"] {
            let response = http_request(address, "GET", "/", Some(forged), "");
            assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
            assert!(response.contains("Location: /login"), "{response}");
        }

        let response = http_request(address, "POST", "/login", None, "password=secret");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        let cookie = session_cookie(&response);
        assert_ne!(cookie, "lphant_session=ok");

        let response = http_request(address, "GET", "/", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");

        let response = http_request(address, "GET", "/logout", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /login"));
        assert!(response.contains("lphant_session=;"));
        assert!(response.contains("Max-Age=0"));

        // The revoked token no longer grants access.
        let response = http_request(address, "GET", "/", Some(&cookie), "");
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /login"), "{response}");

        worker.join().unwrap();
        assert!(state.read().unwrap().sessions.is_empty());
    }

    #[test]
    fn amuleweb_pages_render_real_state() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 200,
                progress: 50,
                speed: 0,
                network: Network::Ed2k,
            });
            state.servers.push(ServerRow {
                name: "Razorback 2.0".into(),
                address: "195.245.244.243:4661".into(),
                users: 1000,
                files: 2000,
                priority: 1,
                connected: false,
                ping: None,
                description: String::new(),
            });
            state.uploads.push(UploadRow {
                peer_name: "peer-1".into(),
                requested: 1_000,
                granted: 250,
                status: "uploading".into(),
                network: Network::Ed2k,
            });
            state.config = vec![("Language".into(), "en-US".into())];
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..7 {
                let _ = server.serve_once();
            }
        });

        // DownloadsPage.asp: Home alias with nav, addlink form (3.51
        // `op=addelink`) and the seeded download row.
        let response = http_request(address, "GET", "/DownloadsPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Home</title>"));
        assert_nav(&response, "/", "normal active", "Home");
        assert!(response.contains("<input type=\"hidden\" name=\"op\" value=\"addelink\">"));
        assert!(response.contains("<td>file.bin</td>"));
        assert!(response.contains("25.0% (50 / 200)"));

        // ServersPage.asp renders the dedicated Server tab with the table.
        let response = http_request(address, "GET", "/ServersPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Servers</title>"));
        assert!(response.contains(
            "<td>Razorback 2.0</td><td>195.245.244.243:4661</td><td>1000</td><td>2000</td>"
        ));

        // UploadsPage.asp is a Home alias with the upload queue row.
        let response = http_request(address, "GET", "/UploadsPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Home</title>"));
        assert!(response.contains("<td>peer-1</td>"));
        assert!(response.contains("<td>250</td><td>1000</td><td>uploading</td>"));

        // ConfigurationPage.asp renders the editable config state.
        let response = http_request(address, "GET", "/ConfigurationPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Configuration</title>"));
        assert!(response.contains("role=\"tablist\""));
        assert!(response.contains("<code>Language</code>"));
        assert!(response.contains("<option value=\"en-US\" selected>en-US</option>"));

        // StatusPage.asp auto-refreshes every 20 s and shows only the
        // version + server connection summary (no server table).
        let response = http_request(address, "GET", "/StatusPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Status</title>"));
        assert!(response.contains("<meta http-equiv=\"Refresh\" content=\"20;URL=/status\">"));
        assert!(response.contains("<span class=\"badge\">v"));
        assert!(response.contains("Server connection"));
        assert!(response.contains("status-title disconnected\">Not Connected"));
        assert!(!response.contains("Razorback 2.0"));
        assert!(!response.contains("<span class=\"stat-label\">Downloads</span>"));

        // The clean names keep rendering the same templates.
        let response = http_request(address, "GET", "/servers", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<td>Razorback 2.0</td>"));

        let response = http_request(address, "GET", "/config", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<code>Language</code>"));
        assert!(response.contains("<option value=\"en-US\" selected>en-US</option>"));

        worker.join().unwrap();
    }

    #[test]
    fn amuleweb_addlink_via_downloadspage_op() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();

        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let _ = server.serve_once();
            }
        });

        // 3.51: `POST /DownloadsPage.asp` with `op=addelink&elink=...`.
        let response = http_request(
            address,
            "POST",
            "/DownloadsPage.asp",
            None,
            "op=addelink&elink=ed2k%3A%2F%2F%7Cfile%7Ctest.txt%7C100%7C0123456789abcdef0123456789abcdef%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /downloads"));

        // 1.09 style: the same variables as a GET query string.
        let response = http_request(
            address,
            "GET",
            "/DownloadsPage.asp?op=addelink&elink=ed2k%3A%2F%2F%7Cfile%7Cb.txt%7C5%7Cffffffffffffffffffffffffffffffff%7C%2F",
            None,
            "",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));

        // The clean form keeps working; malformed links are rejected.
        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "op=addelink&elink=ed2k%3A%2F%2F%7Cc%7C1%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().pending_commands,
            vec![
                "ed2k://|file|test.txt|100|0123456789abcdef0123456789abcdef|/".to_string(),
                "ed2k://|file|b.txt|5|ffffffffffffffffffffffffffffffff|/".to_string(),
            ]
        );
    }

    #[test]
    fn control_command_allowlist() {
        assert_eq!(
            validate_control_command("stop 1"),
            Some("stop 1".to_string())
        );
        assert_eq!(
            validate_control_command("resume /all"),
            Some("resume /all".to_string())
        );
        assert_eq!(
            validate_control_command("cancel 0"),
            Some("cancel 0".to_string())
        );
        assert_eq!(
            validate_control_command("bt add magnet:?xt=urn:btih:abc"),
            Some("bt add magnet:?xt=urn:btih:abc".to_string())
        );
        assert_eq!(
            validate_control_command("bt pause 3"),
            Some("bt pause 3".to_string())
        );
        assert_eq!(
            validate_control_command("bt remove 3 /delete"),
            Some("bt remove 3 /delete".to_string())
        );
        assert_eq!(
            validate_control_command("connect 2"),
            Some("connect 2".to_string())
        );
        assert_eq!(
            validate_control_command("disconnect"),
            Some("disconnect".to_string())
        );
        assert_eq!(
            validate_control_command("servers refresh"),
            Some("servers refresh".to_string())
        );
        assert_eq!(
            validate_control_command("servers load /tmp/server.met"),
            Some("servers load /tmp/server.met".to_string())
        );
        assert_eq!(
            validate_control_command("servers import /tmp/upload.met"),
            Some("servers import /tmp/upload.met".to_string())
        );
        assert_eq!(
            validate_control_command("priority servers 3 1"),
            Some("priority servers 3 1".to_string())
        );
        assert_eq!(
            validate_control_command("sharedpriority 4152056EB61A3333D54AEB51BC442B8D 2"),
            Some("sharedpriority 4152056eb61a3333d54aeb51bc442b8d 2".to_string())
        );
        for bad in [
            "",
            "setpass secret",
            "setconfig Evil 1",
            "shutdown",
            "exit",
            "download 1",
            "cancel",
            "cancel x",
            "connect",
            "connect x",
            "disconnect now",
            "servers",
            "servers list",
            "priority servers 4 0",
            "priority servers 2 x",
            "priority files 1 0",
            "sharedpriority",
            "sharedpriority 1234 2",
            "sharedpriority 4152056eb61a3333d54aeb51bc442b8d 4",
            "sharedpriority 4152056eb61a3333d54aeb51bc442b8d x",
            "bt pause",
            "bt add",
            "kad refresh",
            "stop 1\nresume 2",
        ] {
            assert_eq!(validate_control_command(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn foreground_control_queues_commands_for_the_repl() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let shared = server.state();
        {
            let mut state = shared.write().unwrap();
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 100,
                progress: 10,
                speed: 0,
                network: Network::Ed2k,
            });
            state.bittorrent.push(BtRow {
                id: 0,
                name: "payload.bin".into(),
                state: "live".into(),
                progress_bytes: 0,
                total_bytes: 12,
                uploaded_bytes: 0,
                info_hash: String::new(),
                download_bytes_per_sec: 0,
                upload_bytes_per_sec: 0,
                finished: false,
            });
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let _ = server.serve_once();
            }
        });

        // Foreground (no control socket): the pages still carry the
        // control buttons and POSTs are queued for the REPL loop.
        let response = http_request(address, "GET", "/downloads", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(!response.contains("only available in daemon mode"));
        assert!(response.contains("action=\"/control\""));

        let response = http_request(address, "GET", "/bittorrent", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(!response.contains("only available in daemon mode"));
        assert!(response.contains("action=\"/control\""));
        assert!(response.contains("name=\"target\""));

        // Foreground POST is queued and redirected back.
        let response = http_request(
            address,
            "POST",
            "/control",
            None,
            "action=stop&index=0&return_to=%2Fdownloads",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /downloads"));
        assert_eq!(
            shared.write().unwrap().take_commands(),
            vec!["stop 0".to_string()]
        );

        worker.join().unwrap();
    }

    #[cfg(unix)]
    fn spawn_mock_control_socket(
        expected: usize,
    ) -> (
        PathBuf,
        Arc<std::sync::Mutex<Vec<String>>>,
        std::thread::JoinHandle<()>,
    ) {
        use std::os::unix::net::UnixListener;
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "lphant-web-control-{}-{n}.sock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let received = Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorded = Arc::clone(&received);
        let handle = std::thread::spawn(move || {
            for _ in 0..expected {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                recorded.lock().unwrap().push(line.trim().to_string());
                stream.write_all(b"ok\n").unwrap();
                stream.flush().unwrap();
            }
        });
        (path, received, handle)
    }

    #[cfg(unix)]
    #[test]
    fn control_post_forwards_commands_to_daemon_socket() {
        let (socket_path, received, mock) = spawn_mock_control_socket(4);
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.password = Some(lphant_core::md5::md5_hex(b"secret"));
            state.sessions.push("test-token".into());
            state.control_socket = Some(socket_path.clone());
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 100,
                progress: 10,
                speed: 0,
                network: Network::Ed2k,
            });
            state.bittorrent.push(BtRow {
                id: 3,
                name: "payload.bin".into(),
                state: "live".into(),
                progress_bytes: 6,
                total_bytes: 12,
                uploaded_bytes: 0,
                info_hash: String::new(),
                download_bytes_per_sec: 0,
                upload_bytes_per_sec: 0,
                finished: false,
            });
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..9 {
                let _ = server.serve_once();
            }
        });
        let cookie = Some("lphant_session=test-token");

        // Unauthenticated POSTs never reach the daemon socket.
        let response = http_request(address, "POST", "/control", None, "action=stop&index=0");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /login"));

        // Daemon mode: Downloads and BitTorrent render the control buttons.
        let response = http_request(address, "GET", "/downloads", cookie, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<form method=\"post\" action=\"/control\""));
        assert!(response.contains("name=\"action\" value=\"stop\""));
        assert!(response.contains("name=\"action\" value=\"resume\""));
        assert!(response.contains("name=\"action\" value=\"cancel\""));
        assert!(response.contains("name=\"index\" value=\"0\""));
        assert!(!response.contains("only available in daemon mode"));

        let response = http_request(address, "GET", "/bittorrent", cookie, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("name=\"action\" value=\"bt-pause\""));
        assert!(response.contains("name=\"action\" value=\"bt-resume\""));
        assert!(response.contains("name=\"action\" value=\"bt-remove\""));
        assert!(response.contains("name=\"action\" value=\"bt-add\""));
        assert!(response.contains("name=\"target\""));
        assert!(!response.contains("only available in daemon mode"));

        // Structured button POST: forwarded verbatim, redirects back.
        let response = http_request(
            address,
            "POST",
            "/control",
            cookie,
            "action=stop&index=0&return_to=%2Fdownloads",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /downloads"));

        let response = http_request(
            address,
            "POST",
            "/control",
            cookie,
            "action=bt-pause&index=3&return_to=%2Fbittorrent",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /bittorrent"));

        // Raw command POSTs go through the same allow-list.
        let response = http_request(
            address,
            "POST",
            "/control",
            cookie,
            "command=bt+remove+3+%2Fdelete",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /bittorrent"));

        let response = http_request(
            address,
            "POST",
            "/control",
            cookie,
            "action=bt-add&target=magnet%3A%3Fxt%3Durn%3Abtih%3Aabc&return_to=%2Fbittorrent",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");

        // Anything outside the allow-list is refused before forwarding.
        let response = http_request(
            address,
            "POST",
            "/control",
            cookie,
            "command=setconfig+Evil+1",
        );
        assert!(response.starts_with("HTTP/1.1 400"), "{response}");

        let response = http_request(address, "GET", "/control", cookie, "");
        assert!(response.starts_with("HTTP/1.1 405"), "{response}");

        worker.join().unwrap();
        mock.join().unwrap();
        assert_eq!(
            received.lock().unwrap().as_slice(),
            [
                "stop 0",
                "bt pause 3",
                "bt remove 3 /delete",
                "bt add magnet:?xt=urn:btih:abc",
            ]
        );
        let _ = std::fs::remove_file(&socket_path);
    }

    #[cfg(unix)]
    #[test]
    fn config_and_addlink_forward_to_daemon_socket() {
        let (socket_path, received, mock) = spawn_mock_control_socket(2);
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        server.state().write().unwrap().control_socket = Some(socket_path.clone());

        let worker = std::thread::spawn(move || {
            for _ in 0..5 {
                let _ = server.serve_once();
            }
        });

        let response = http_request(address, "POST", "/config", None, "key=Language&value=es-ES");
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /config"), "{response}");

        // Invalid links never reach the daemon socket.
        for body in [
            "elink=ed2k%3A%2F%2F%7Cc%7C1%7C0123456789abcdef0123456789abcdef%7C%2F",
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%7Cbig%7C0123456789abcdef0123456789abcdef%7C%2F",
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%7C1%7C0123%7C%2F",
        ] {
            let response = http_request(address, "POST", "/addlink", None, body);
            assert!(
                response.starts_with("HTTP/1.1 400 Bad Request"),
                "{response}"
            );
        }

        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%7C1%7C0123456789abcdef0123456789abcdef%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /downloads"), "{response}");

        worker.join().unwrap();
        mock.join().unwrap();
        assert_eq!(
            received.lock().unwrap().as_slice(),
            [
                "setconfig Language es-ES",
                "ed2k://|file|a|1|0123456789abcdef0123456789abcdef|/",
            ]
        );
        let _ = std::fs::remove_file(&socket_path);
    }

    #[test]
    fn home_filters_and_search_workflows() {
        assert_eq!(
            kad_keyword_key("ubuntu"),
            "2a85d7a56b404d264a2a682dd1b68fa8"
        );
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.downloads.push(DownloadRow {
                name: "ed2k.bin".into(),
                size: 100,
                progress: 25,
                speed: 0,
                network: Network::Ed2k,
            });
            state.downloads.push(DownloadRow {
                name: "kad.bin".into(),
                size: 200,
                progress: 50,
                speed: 0,
                network: Network::Kad,
            });
            state.uploads.push(UploadRow {
                peer_name: "peer-ed2k".into(),
                requested: 10,
                granted: 5,
                status: "uploading".into(),
                network: Network::Ed2k,
            });
            state.uploads.push(UploadRow {
                peer_name: "peer-kad".into(),
                requested: 20,
                granted: 15,
                status: "uploading".into(),
                network: Network::Kad,
            });
            state.bittorrent.push(BtRow {
                id: 2,
                name: "torrent.bin".into(),
                state: "live".into(),
                progress_bytes: 6,
                total_bytes: 12,
                uploaded_bytes: 2048,
                info_hash: "aa".into(),
                download_bytes_per_sec: 1024,
                upload_bytes_per_sec: 8,
                finished: false,
            });
        }
        let worker = std::thread::spawn(move || {
            for _ in 0..13 {
                let _ = server.serve_once();
            }
        });

        let home = http_request(address, "GET", "/", None, "");
        assert_nav(&home, "/", "normal active", "Home");
        assert_nav(&home, "/search", "normal", "Search");
        assert_nav(&home, "/config", "normal", "Config");
        assert_nav(&home, "/status", "normal", "Status");
        assert_nav(&home, "/logout", "normal", "Logout");
        assert!(home.contains("<a href=\"/?network=edk\" class=\"filter\">eDonkey / Kad</a>"));
        assert!(home.contains("<a href=\"/?network=torrent\" class=\"filter\">Torrent</a>"));
        assert!(!home.contains("?network=ed2k"));
        assert!(!home.contains("?network=kad"));
        assert!(home.contains("ed2k.bin"));
        assert!(home.contains("kad.bin"));
        assert!(home.contains("torrent.bin"));
        assert!(home.contains("peer-ed2k"));
        assert!(home.contains("peer-kad"));

        // eDonkey and Kad are filtered together, including legacy links.
        for query in ["edk", "ed2k", "kad"] {
            let edk = http_request(address, "GET", &format!("/?network={query}"), None, "");
            assert!(edk.contains("ed2k.bin"), "{query}: {edk}");
            assert!(edk.contains("kad.bin"), "{query}: {edk}");
            assert!(edk.contains("peer-ed2k"), "{query}: {edk}");
            assert!(edk.contains("peer-kad"), "{query}: {edk}");
            assert!(edk.contains("Kad network"), "{query}: {edk}");
            assert!(!edk.contains("<td>torrent.bin</td>"), "{query}: {edk}");
            assert!(
                edk.contains("<a href=\"/?network=edk\" class=\"filter active\">eDonkey / Kad</a>"),
                "{query}: {edk}"
            );
        }
        let torrent = http_request(address, "GET", "/?network=torrent", None, "");
        assert!(torrent.contains("torrent.bin"));
        assert!(!torrent.contains("<td>ed2k.bin</td>"));
        assert!(!torrent.contains("<td>kad.bin</td>"));
        assert!(!torrent.contains("<td>peer-ed2k</td>"));
        assert!(!torrent.contains("<td>peer-kad</td>"));
        let fallback = http_request(address, "GET", "/?network=bogus", None, "");
        assert!(fallback.contains("kad.bin"));
        assert!(fallback.contains("torrent.bin"));

        let search = http_request(address, "GET", "/search", None, "");
        assert!(search.contains("<title>Search</title>"));
        assert_nav(&search, "/search", "normal active", "Search");
        assert!(search.contains("<h2>Search eDonkey + Kad</h2>"));
        assert!(search.contains("<label for=\"search-query\">File name or keyword</label>"));
        assert!(search.contains("<button type=\"submit\">Search</button>"));
        assert!(!search.contains("name=\"engine\" value=\"ed2k\""));
        assert!(!search.contains("name=\"engine\" value=\"kad\""));

        let response = http_request(address, "POST", "/search", None, "query=ubuntu");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /search"));
        {
            let mut guard = state.write().unwrap();
            assert_eq!(
                guard.pending_commands,
                vec![
                    "search ubuntu".to_string(),
                    "kad searchkey 2a85d7a56b404d264a2a682dd1b68fa8".to_string()
                ]
            );
            assert_eq!(guard.ed2k_search_query, "ubuntu");
            assert_eq!(guard.kad_search_query, "ubuntu");
            assert!(guard.search_pending);
            guard.pending_commands.clear();
            guard.search_pending = false;
            guard.ed2k_search_results = vec![SearchRow {
                name: "found<1>".into(),
                size: 123,
                hash: "aa".into(),
                sources: 4,
            }];
            guard.kad_search_results = vec![SearchRow {
                name: "kad-file".into(),
                size: 456,
                hash: "bb".into(),
                sources: 0,
            }];
        }
        let results = http_request(address, "GET", "/search", None, "");
        assert!(results.contains("<tr><th>Name</th><th>Network</th><th>Size</th><th>Sources</th><th>Hash</th><th>Action</th></tr>"));
        assert!(results.contains("found&lt;1&gt;"));
        assert!(results.contains("kad-file"));
        assert!(results.contains("<span class=\"badge\">eDonkey</span>"));
        assert!(results.contains("<span class=\"badge\">Kad</span>"));
        assert!(results.contains("<td>4</td>"));
        assert!(results.contains("<td>—</td>"));
        assert!(results.contains("action=\"/search-download\""));
        assert!(results.contains("name=\"engine\" value=\"ed2k\""));
        assert!(results.contains("name=\"engine\" value=\"kad\""));
        assert!(results.contains("name=\"index\" value=\"0\""));
        let response = http_request(
            address,
            "POST",
            "/search-download",
            None,
            "engine=ed2k&index=0",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /?network=edk"));
        let response = http_request(
            address,
            "POST",
            "/search-download",
            None,
            "engine=kad&index=0",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /?network=edk"));
        {
            let guard = state.read().unwrap();
            assert_eq!(
                guard.pending_commands,
                vec!["download 0".to_string(), "kad download 0".to_string()]
            );
        }
        let bad = http_request(address, "POST", "/search", None, "query=");
        assert!(bad.starts_with("HTTP/1.1 400"));
        let bad = http_request(
            address,
            "POST",
            "/search-download",
            None,
            "engine=ed2k&index=no",
        );
        assert!(bad.starts_with("HTTP/1.1 400"));

        worker.join().unwrap();
    }

    #[test]
    fn search_results_sort_by_size_and_availability() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.ed2k_search_query = "ubuntu".into();
            state.kad_search_query = "kad q".into();
            state.ed2k_search_results = vec![
                SearchRow {
                    name: "alpha".into(),
                    size: 300,
                    hash: "h1".into(),
                    sources: 1,
                },
                SearchRow {
                    name: "beta<&>".into(),
                    size: 100,
                    hash: "h2".into(),
                    sources: 5,
                },
                SearchRow {
                    name: "gamma".into(),
                    size: 200,
                    hash: "h3".into(),
                    sources: 3,
                },
            ];
            state.kad_search_results = vec![
                SearchRow {
                    name: "kad-small".into(),
                    size: 10,
                    hash: "k1".into(),
                    sources: 0,
                },
                SearchRow {
                    name: "kad-big".into(),
                    size: 20,
                    hash: "k2".into(),
                    sources: 0,
                },
            ];
        }
        let worker = std::thread::spawn(move || {
            for _ in 0..6 {
                let _ = server.serve_once();
            }
        });

        let assert_order = |body: &str, expected: [&str; 3]| {
            let positions = expected
                .iter()
                .map(|name| body.find(name).unwrap_or_else(|| panic!("missing {name}")))
                .collect::<Vec<_>>();
            assert!(
                positions.windows(2).all(|pair| pair[0] < pair[1]),
                "unexpected order {expected:?} at {positions:?}"
            );
        };

        let default = http_request(address, "GET", "/search", None, "");
        assert_order(&default, ["alpha", "beta&lt;&amp;&gt;", "gamma"]);
        assert!(default.contains("aria-label=\"Sort search results\""));
        assert!(default.contains("href=\"/search?sort=size&amp;dir=asc\""));
        assert!(default.contains("href=\"/search?sort=size&amp;dir=desc\""));
        assert!(default.contains("href=\"/search?sort=availability&amp;dir=asc\""));
        assert!(default.contains("href=\"/search?sort=availability&amp;dir=desc\""));
        assert!(default.contains("value=\"ubuntu\""));
        assert!(!default.contains("value=\"kad q\""));
        assert!(default.contains("<span class=\"badge\">eDonkey</span>"));
        assert!(default.contains("<span class=\"badge\">Kad</span>"));
        assert!(default.contains("kad-small"));
        assert!(default.contains("kad-big"));

        let asc = http_request(address, "GET", "/search?sort=size&dir=asc", None, "");
        assert_order(&asc, ["beta&lt;&amp;&gt;", "gamma", "alpha"]);
        assert!(asc.contains("class=\"filter active\">Size ascending</a>"));
        let beta_row = asc
            .split("<tr>")
            .find(|row| row.contains("beta&lt;&amp;&gt;"))
            .expect("beta row");
        assert!(
            beta_row.contains("name=\"index\" value=\"1\""),
            "{beta_row}"
        );
        assert!(!asc.contains("beta<&>"));
        assert!(asc.contains("value=\"ubuntu\""));

        let desc = http_request(address, "GET", "/search?sort=size&dir=desc", None, "");
        assert_order(&desc, ["alpha", "gamma", "beta&lt;&amp;&gt;"]);
        assert!(
            desc.find("kad-big").unwrap() < desc.find("kad-small").unwrap(),
            "Kad results should follow the same ordering"
        );
        assert!(desc.contains("class=\"filter active\">Size descending</a>"));

        let avail_asc = http_request(
            address,
            "GET",
            "/search?sort=availability&dir=asc",
            None,
            "",
        );
        assert_order(&avail_asc, ["alpha", "gamma", "beta&lt;&amp;&gt;"]);

        let avail_desc = http_request(
            address,
            "GET",
            "/search?sort=availability&dir=desc",
            None,
            "",
        );
        assert_order(&avail_desc, ["beta&lt;&amp;&gt;", "gamma", "alpha"]);

        let invalid = http_request(address, "GET", "/search?sort=bogus&dir=desc", None, "");
        assert_order(&invalid, ["alpha", "beta&lt;&amp;&gt;", "gamma"]);

        worker.join().unwrap();
    }

    #[test]
    fn logo_asset_is_served_without_login_and_used_in_pages() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        server.state().write().unwrap().password = Some(lphant_core::md5::md5_hex(b"secret"));
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let _ = server.serve_once();
            }
        });
        let logo = http_request(address, "GET", "/assets/lphant-logo.svg", None, "");
        assert!(logo.starts_with("HTTP/1.1 200 OK"), "{logo}");
        assert!(
            logo.contains("Content-Type: image/svg+xml; charset=utf-8"),
            "{logo}"
        );
        assert!(logo.contains("<svg"), "{logo}");
        assert!(logo.contains("viewBox=\"0 0 500 497.99999\""), "{logo}");
        let login = http_request(address, "GET", "/login", None, "");
        assert!(login.contains("class=\"login-logo\""), "{login}");
        assert!(login.contains("src=\"/assets/lphant-logo.svg\""), "{login}");
        assert!(login.contains("rel=\"icon\""), "{login}");
        assert!(login.contains("button.textContent = 'Working…'"), "{login}");
        worker.join().unwrap();

        let page = page_shell("Home", "Home", None, "<p>content</p>");
        assert!(page.contains("class=\"brand-logo\""), "{page}");
        assert!(page.contains("src=\"/assets/lphant-logo.svg\""), "{page}");
        assert!(page.contains("aria-label=\"lphant home\""), "{page}");
    }

    #[test]
    fn navigation_has_an_icon_for_each_section() {
        let page = page_shell("Home", "Home", None, "<p>content</p>");
        assert_eq!(page.matches("class=\"nav-icon\"").count(), 7);
        assert_eq!(
            page.matches("aria-hidden=\"true\" focusable=\"false\"")
                .count(),
            7
        );
        assert!(page.contains("<path d=\"M3 10.5 12 3l9 7.5\"/>"));
        assert!(page.contains("<circle cx=\"11\" cy=\"11\" r=\"7\"/>"));
        assert!(page.contains("<path d=\"M3 12h4l2.5-7 5 14 2.5-7h4\"/>"));
        assert!(page.contains(".toolbar a[href='/logout']{margin-left:auto;color:var(--danger)}"));
        assert!(page.contains(
            ".toolbar a[href='/logout']:hover{background:var(--danger-soft);border-color:var(--danger-line);color:var(--danger)}"
        ));
        for (href, label, class) in [
            ("/", "Home", "normal active"),
            ("/search", "Search", "normal"),
            ("/files", "Files", "normal"),
            ("/servers", "Servers", "normal"),
            ("/config", "Config", "normal"),
            ("/status", "Status", "normal"),
            ("/logout", "Logout", "normal"),
        ] {
            assert_nav(&page, href, class, label);
        }
    }

    #[test]
    fn pages_share_accessible_responsive_shell() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            let mut state = state.write().unwrap();
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 100,
                progress: 50,
                speed: 0,
                network: Network::Ed2k,
            });
            state.config = vec![("MaxConnections".into(), "140".into())];
            state.config_types = vec![("MaxConnections".into(), "int".into())];
        }
        let worker = std::thread::spawn(move || {
            for _ in 0..4 {
                let _ = server.serve_once();
            }
        });

        let downloads = http_request(address, "GET", "/downloads", None, "");
        assert!(downloads
            .contains("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"));
        assert!(downloads.contains("@media(max-width:640px)"));
        assert!(downloads.contains("min-height:44px"));
        assert!(downloads.contains("<label for=\"elink\">eDonkey link</label>"));
        assert!(downloads.contains("class=\"secondary\">Stop</button>"));
        assert!(downloads.contains("class=\"danger\">Cancel</button>"));

        let config = http_request(address, "GET", "/config", None, "");
        assert!(config.contains("<h2>eDonkey / Kad</h2>"));
        assert!(config.contains("data-config-control"));

        let bittorrent = http_request(address, "GET", "/bittorrent", None, "");
        assert!(bittorrent
            .contains("<label for=\"bt-target\">Magnet link, .torrent URL or path</label>"));
        assert!(bittorrent.contains("Add torrent"));

        let servers = http_request(address, "GET", "/servers", None, "");
        assert!(servers.contains("No servers loaded yet."));

        worker.join().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn search_handlers_forward_to_daemon_socket() {
        let (socket_path, received, mock) = spawn_mock_control_socket(4);
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        state.write().unwrap().control_socket = Some(socket_path.clone());
        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let _ = server.serve_once();
            }
        });
        let cookie = None;

        // One submission always queries both engines.
        let response = http_request(address, "POST", "/search", cookie, "query=ubuntu");
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /search"), "{response}");
        assert!(!state.read().unwrap().search_pending);
        let response = http_request(
            address,
            "POST",
            "/search-download",
            cookie,
            "engine=ed2k&index=0",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /?network=edk"), "{response}");
        let response = http_request(
            address,
            "POST",
            "/search-download",
            cookie,
            "engine=kad&index=0",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /?network=edk"), "{response}");

        worker.join().unwrap();
        mock.join().unwrap();
        assert_eq!(
            received.lock().unwrap().as_slice(),
            [
                "search ubuntu",
                "kad searchkey 2a85d7a56b404d264a2a682dd1b68fa8",
                "download 0",
                "kad download 0",
            ]
        );
        let _ = std::fs::remove_file(&socket_path);
    }

    #[test]
    fn search_page_combines_results_and_shows_partial_errors() {
        let mut state = WebState {
            ed2k_search_query: "ubuntu".into(),
            kad_search_query: "ubuntu".into(),
            search_pending: true,
            ed2k_search_results: vec![SearchRow {
                name: "ed2k<file>".into(),
                size: 10,
                hash: "aa".into(),
                sources: 3,
            }],
            kad_search_results: vec![SearchRow {
                name: "kad-file".into(),
                size: 20,
                hash: "bb".into(),
                sources: 0,
            }],
            kad_search_error: Some("Kad is disabled".into()),
            ..WebState::default()
        };
        let html = render_search(&state, SearchOrder::default());
        assert!(html.contains("Searching eDonkey + Kad…"));
        assert!(html.contains("Kad search error: Kad is disabled"));
        assert!(html.contains("<meta http-equiv=\"Refresh\" content=\"2;URL=/search\">"));
        assert!(html.contains("<span class=\"badge\">eDonkey</span>"));
        assert!(html.contains("<span class=\"badge\">Kad</span>"));
        assert!(html.contains("ed2k&lt;file&gt;"));
        assert!(html.contains("kad-file"));
        assert!(html.contains("<td>3</td>"));
        assert!(html.contains("<td>—</td>"));
        assert!(html.contains("name=\"engine\" value=\"ed2k\""));
        assert!(html.contains("name=\"engine\" value=\"kad\""));
        assert!(!html.contains("No results."));

        state.search_pending = false;
        state.ed2k_search_results.clear();
        state.kad_search_results.clear();
        state.ed2k_search_error = Some("not connected".into());
        let errors = render_search(&state, SearchOrder::default());
        assert!(errors.contains("eDonkey search error: not connected"));
        assert!(errors.contains("Kad search error: Kad is disabled"));
        assert!(!errors.contains("No results."));
    }

    #[test]
    fn search_errors_are_independent_per_engine() {
        let mut state = WebState {
            ed2k_search_query: "ubuntu".into(),
            kad_search_query: "ubuntu".into(),
            ed2k_search_error: Some("eDonkey <down>".into()),
            kad_search_results: vec![SearchRow {
                name: "kad<file>".into(),
                size: 42,
                hash: "ab".into(),
                sources: 0,
            }],
            ..WebState::default()
        };
        let html = render_search(&state, SearchOrder::default());
        assert!(html.contains("eDonkey search error: eDonkey &lt;down&gt;"));
        assert!(!html.contains("Kad search error:"));
        assert!(html.contains("kad&lt;file&gt;"));
        assert!(html.contains("<span class=\"badge\">Kad</span>"));
        assert!(html.contains("name=\"engine\" value=\"kad\""));
        assert!(html.contains("name=\"index\" value=\"0\""));
        assert!(!html.contains("No results."));

        state.ed2k_search_error = None;
        state.ed2k_search_results = vec![SearchRow {
            name: "ed2k<file>".into(),
            size: 7,
            hash: "cd".into(),
            sources: 2,
        }];
        state.kad_search_results.clear();
        state.kad_search_error = Some("Kad disabled <x>".into());
        let html = render_search(&state, SearchOrder::default());
        assert!(!html.contains("eDonkey search error:"));
        assert!(html.contains("Kad search error: Kad disabled &lt;x&gt;"));
        assert!(html.contains("ed2k&lt;file&gt;"));
        assert!(html.contains("<span class=\"badge\">eDonkey</span>"));
        assert!(html.contains("name=\"engine\" value=\"ed2k\""));
        assert!(!html.contains("No results."));

        state.ed2k_search_results.clear();
        state.kad_search_error = None;
        state.search_pending = true;
        let pending = render_search(
            &state,
            SearchOrder {
                sort: Some(SearchSort::Size),
                dir: SortDir::Desc,
            },
        );
        assert!(pending.contains("Searching eDonkey + Kad…"));
        assert!(pending.contains("role=\"status\""));
        assert!(pending.contains("content=\"2;URL=/search?sort=size&amp;dir=desc\""));

        state.search_pending = false;
        let empty = render_search(&state, SearchOrder::default());
        assert!(empty.contains("<p class=\"muted\">No results.</p>"));
    }

    #[test]
    fn feedback_scripts_cover_working_done_and_error_states() {
        let state = WebState {
            config: vec![("Language".into(), "en-US".into())],
            config_types: vec![("Language".into(), "string".into())],
            ed2k_connection: Ed2kConnectionRow {
                active: true,
                ..Ed2kConnectionRow::default()
            },
            servers: vec![ServerRow {
                name: "MockServer".into(),
                address: "127.0.0.1:4661".into(),
                priority: 1,
                ..ServerRow::default()
            }],
            shared_files: vec![SharedRow {
                name: "shared.bin".into(),
                size: 10,
                hash: "4152056eb61a3333d54aeb51bc442b8d".into(),
                priority: 1,
                ..SharedRow::default()
            }],
            ..WebState::default()
        };

        let server = render_server(&state);
        assert!(server.contains("id=\"server-action-status\""));
        assert!(server.contains("aria-live=\"polite\""));
        assert!(server.contains("fetch('/control'"));
        assert!(server.contains("button.textContent = 'Working…'"));
        assert!(server.contains("button.textContent = original"));
        assert!(server.contains("setActionStatus('Working…', 'saving')"));
        assert!(server.contains("setActionStatus('Done', 'saved')"));
        assert!(server.contains("setActionStatus('Error: ' + error.message, 'error-text')"));
        assert!(server.contains("setStatus('Saving…', 'saving')"));
        assert!(server.contains("setStatus('Saved', 'saved')"));
        assert!(server.contains("setStatus('Error: ' + error.message, 'error-text')"));
        assert!(server.contains("select.value = last"));

        let files = render_files(&state);
        assert!(files.contains("data-shared-priority"));
        assert!(files.contains("data-current=\"1\""));
        assert!(files.contains("aria-live=\"polite\""));
        assert!(files.contains("fetch('/control'"));
        assert!(files.contains("setStatus('Saving…', 'saving')"));
        assert!(files.contains("setStatus('Saved', 'saved')"));
        assert!(files.contains("setStatus('Error: ' + error.message, 'error-text')"));
        assert!(files.contains("select.value = last"));

        let config = render_config(&state);
        assert!(config.contains("data-config-key=\"Language\""));
        assert!(config.contains("fetch('/config'"));
        assert!(config.contains("getElementById('config-toast')"));
        assert!(config.contains("setStatus('Saving…', 'saving')"));
        assert!(config.contains("setStatus('Saved', 'saved')"));
        assert!(config.contains("setStatus('Error: ' + error.message, 'error-text')"));
        assert!(config.contains("control.value = lastSaved"));
        assert!(config.contains("setTimeout(save, 500)"));
        assert_eq!(config.matches("id=\"config-toast\"").count(), 1);

        let page = page_shell("Home", "Home", None, "<p>content</p>");
        assert!(page.contains("button.textContent = 'Working…'"));
        assert!(page.contains("button.disabled = true"));
        assert!(page.contains("form.addEventListener('submit'"));
    }

    #[test]
    fn home_forms_report_inline_feedback_and_refresh_state() {
        let home = render_home(&WebState::default(), None);
        assert!(home.contains("id=\"addlink-status\""));
        assert!(home.contains("role=\"status\" aria-live=\"polite\""));
        assert!(home.contains("id=\"bt-add-status\""));
        assert!(home.contains("fetch(endpoint"));
        assert!(home.contains("button.textContent = 'Working…'"));
        assert!(home.contains("setStatus(status, 'Added', 'saved')"));
        assert!(home.contains("setStatus(status, 'Error: ' + error.message, 'error-text')"));
        assert!(home.contains("input.setAttribute('aria-invalid', 'true')"));
        assert!(home.contains("window.location.href = successUrl"));
        assert!(home.contains("'/downloads'"));
        assert!(home.contains("32-character hash"));
    }

    #[test]
    fn empty_tables_use_mobile_friendly_layout_class() {
        let empty_home = render_home(&WebState::default(), None);
        assert!(empty_home.contains("<table class=\"data-table empty-table\">"));
        assert!(empty_home.contains(".empty-table thead{display:none}"));
        let empty_files = render_files(&WebState::default());
        assert!(empty_files.contains("<table class=\"data-table empty-table\">"));
        let empty_servers = render_server(&WebState::default());
        assert!(empty_servers.contains("<table class=\"data-table empty-table\">"));

        let mut populated = WebState::default();
        populated.downloads.push(DownloadRow {
            name: "file.bin".into(),
            size: 10,
            network: Network::Ed2k,
            ..DownloadRow::default()
        });
        populated.uploads.push(UploadRow {
            peer_name: "peer".into(),
            requested: 10,
            granted: 5,
            status: "uploading".into(),
            network: Network::Ed2k,
        });
        populated.shared_files.push(SharedRow {
            name: "shared.bin".into(),
            size: 10,
            hash: "aa".repeat(16),
            priority: 1,
            ..SharedRow::default()
        });
        populated.servers.push(ServerRow {
            name: "server".into(),
            address: "127.0.0.1:4661".into(),
            ..ServerRow::default()
        });
        for html in [
            render_home(&populated, None),
            render_files(&populated),
            render_server(&populated),
        ] {
            assert!(html.contains("<table class=\"data-table\">"), "{html}");
            assert!(!html.contains("data-table empty-table"), "{html}");
        }
    }

    #[test]
    fn server_disconnected_active_page_shows_connect_and_error() {
        let state = WebState {
            ed2k_connection: Ed2kConnectionRow {
                active: true,
                connected: false,
                server_name: Some("Old<Server>".into()),
                server_address: Some("10.0.0.1:4661".into()),
                last_error: Some("timeout <x>".into()),
                reconnects: 3,
                ..Ed2kConnectionRow::default()
            },
            servers: vec![ServerRow {
                name: "Other<&>".into(),
                address: "10.0.0.2:4661".into(),
                priority: 5,
                ..ServerRow::default()
            }],
            ..WebState::default()
        };

        let html = render_server(&state);
        assert!(html.contains("<span class=\"badge\">Not Connected</span>"));
        assert!(html.contains("Old&lt;Server&gt;"));
        assert!(html.contains("timeout &lt;x&gt;"));
        assert!(html.contains("<tr><th>Reconnects</th><td>3</td></tr>"));
        assert!(html.contains(">Connect</button>"));
        assert!(!html.contains(">Disconnect</button>"));
        assert!(html.contains("disabled title=\"Connect to a server first\""));
        assert!(html.contains("Other&lt;&amp;&gt;"));
        assert!(html.contains("data-current=\"5\""));
        assert!(html.contains("value=\"5\" selected>Auto</option>"));
        assert!(!html.contains("<span class=\"badge ok\">Connected</span>"));
    }

    #[test]
    fn control_actions_validate_priority_and_index_inputs() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        let worker = std::thread::spawn(move || {
            for _ in 0..6 {
                let _ = server.serve_once();
            }
        });

        for body in [
            "action=shared-priority&hash=short&value=2",
            "action=shared-priority&hash=4152056eb61a3333d54aeb51bc442b8d&value=4",
            "action=server-priority&value=2",
            "action=connect",
        ] {
            let response = http_request(address, "POST", "/control", None, body);
            assert!(
                response.starts_with("HTTP/1.1 400 Bad Request"),
                "{body}: {response}"
            );
        }

        let response = http_request(
            address,
            "POST",
            "/control",
            None,
            "action=shared-priority&hash=4152056EB61A3333D54AEB51BC442B8D&value=3",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /files"), "{response}");
        let response = http_request(
            address,
            "POST",
            "/control",
            None,
            "action=server-priority&index=1&value=5",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /server"), "{response}");

        worker.join().unwrap();
        let mut guard = state.write().unwrap();
        assert_eq!(
            guard.take_commands(),
            vec![
                "sharedpriority 4152056eb61a3333d54aeb51bc442b8d 3".to_string(),
                "priority servers 5 1".to_string(),
            ]
        );
    }

    #[test]
    fn config_post_rejects_invalid_keys_and_values() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        let worker = std::thread::spawn(move || {
            for _ in 0..5 {
                let _ = server.serve_once();
            }
        });

        let long_key = "K".repeat(129);
        let long_value = "v".repeat(4097);
        for body in [
            "key=Bad%20Key&value=1".to_string(),
            "key=Bad%0AKey&value=1".to_string(),
            "key=Language&value=a%07b".to_string(),
            format!("key={long_key}&value=1"),
            format!("key=Language&value={long_value}"),
        ] {
            let response = http_request(address, "POST", "/config", None, &body);
            assert!(
                response.starts_with("HTTP/1.1 400 Bad Request"),
                "{response}"
            );
        }

        worker.join().unwrap();
        assert!(state.read().unwrap().pending_commands.is_empty());
    }

    #[test]
    fn returns_404() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/nope", None, "");
        worker.join().unwrap().unwrap();
        assert!(response.starts_with("HTTP/1.1 404"));
    }

    fn raw_http_response(address: SocketAddr, request: &[u8], shutdown_write: bool) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream.write_all(request).unwrap();
        if shutdown_write {
            let _ = stream.shutdown(std::net::Shutdown::Write);
        }
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn url_decode_handles_non_ascii_and_malformed_percent() {
        assert_eq!(url_decode("a%20b+c"), "a b c");
        assert_eq!(url_decode("%aé"), "%aé");
        assert_eq!(url_decode("%FF"), "\u{FFFD}");
        assert_eq!(url_decode("%4"), "%4");
    }

    #[test]
    fn malformed_and_oversized_http_requests_return_bad_request() {
        let mut cases: Vec<Vec<u8>> = vec![
            b"GET / HTTP/1.1\r\nContent-Length: abc\r\n\r\n".to_vec(),
            b"POST / HTTP/1.1\r\nContent-Length: 2000000\r\n\r\n".to_vec(),
        ];
        let mut long_header = b"GET / HTTP/1.1\r\nX: ".to_vec();
        long_header.extend(std::iter::repeat_n(b'A', MAX_HEADER_LINE + 10));
        long_header.extend_from_slice(b"\r\n\r\n");
        cases.push(long_header);
        let mut long_line = b"GET /".to_vec();
        long_line.extend(std::iter::repeat_n(b'A', MAX_REQUEST_LINE + 10));
        long_line.extend_from_slice(b" HTTP/1.1\r\n\r\n");
        cases.push(long_line);
        let mut many_headers = b"GET / HTTP/1.1\r\n".to_vec();
        for index in 0..=MAX_HEADERS {
            many_headers.extend_from_slice(format!("X-{index}: v\r\n").as_bytes());
        }
        many_headers.extend_from_slice(b"\r\n");
        cases.push(many_headers);
        cases.push(b"GET / HTTP/1.1\r\nHost: localhost\r\n".to_vec());

        for request in cases {
            let server = WebServer::bind("127.0.0.1:0").unwrap();
            let address = server.local_addr().unwrap();
            let worker = std::thread::spawn(move || server.serve_once());
            let response = raw_http_response(address, &request, true);
            worker.join().unwrap().unwrap();
            assert!(
                response.starts_with("HTTP/1.1 400 Bad Request"),
                "request {:?} got {response:?}",
                String::from_utf8_lossy(&request)
            );
        }
    }
}
