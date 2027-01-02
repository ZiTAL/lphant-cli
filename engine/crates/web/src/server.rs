use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::i18n::{js_script, tr, tr_fmt, Lang};

const MAX_REQUEST_LINE: usize = 8 * 1024;
const MAX_HEADER_LINE: usize = 8 * 1024;
const MAX_HEADERS: usize = 100;
const MAX_REQUEST_BODY: usize = 1024 * 1024;
const MAX_SERVER_MET_BYTES: usize = MAX_REQUEST_BODY;
const MAX_TORRENT_BYTES: usize = 8 * 1024 * 1024;
const SESSION_COOKIE: &str = "lphant_session";
const MAX_SESSIONS: usize = 64;
const MAX_USERNAME_LEN: usize = 256;
static SERVER_MET_UPLOAD_COUNTER: AtomicU64 = AtomicU64::new(0);
static TORRENT_UPLOAD_COUNTER: AtomicU64 = AtomicU64::new(0);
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
    pub stopped: bool,
    pub peers_downloading: u32,
    pub peers_connected: u32,
    /// Last transfer failure or diagnostic from the session.
    pub error: Option<String>,
    /// Sources cached from the eDonkey server for this file.
    pub known_sources: u32,
    /// Whether a retry is currently scheduled.
    pub retry_pending: bool,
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
    /// Total uploaded bytes (eDonkey + matching BitTorrent file).
    pub uploaded: u64,
    pub edk_uploaded: u64,
    pub bt_uploaded: u64,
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
    pub speed: u64,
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

/// One cross-network match candidate shown on Search/Home.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchRow {
    pub index: usize,
    pub source: String,
    pub name: String,
    pub size: u64,
    pub confidence: String,
    pub hash: String,
    pub torrent_id: Option<usize>,
    pub ed2k_link: Option<String>,
    pub attachable: bool,
    pub note: Option<String>,
}

/// Automatic cross-network matching state for one managed torrent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoMatchRow {
    pub torrent_id: usize,
    pub query: String,
    /// `pending`, `searching`, `done`, `error` or `skipped`.
    pub status: String,
    pub error: Option<String>,
    pub candidates: Vec<MatchRow>,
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

const SEARCH_PER_PAGE_DEFAULT: usize = 25;
const SEARCH_PER_PAGE_OPTIONS: [usize; 3] = [25, 50, 100];

/// Ordering and pagination requested by the `/search` query string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SearchOrder {
    sort: Option<SearchSort>,
    dir: SortDir,
    page: usize,
    per_page: usize,
}

impl Default for SearchOrder {
    fn default() -> Self {
        Self {
            sort: None,
            dir: SortDir::default(),
            page: 1,
            per_page: SEARCH_PER_PAGE_DEFAULT,
        }
    }
}

impl SearchOrder {
    fn from_request(request: &Request) -> Self {
        let sort =
            request_param(request, &["sort", "order"]).and_then(|value| SearchSort::parse(&value));
        let dir = request_param(request, &["dir", "direction"])
            .and_then(|value| SortDir::parse(&value))
            .unwrap_or_default();
        let page = request_param(request, &["page"])
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|page| *page > 0)
            .unwrap_or(1);
        let per_page = request_param(request, &["per_page"])
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|per_page| SEARCH_PER_PAGE_OPTIONS.contains(per_page))
            .unwrap_or(SEARCH_PER_PAGE_DEFAULT);
        Self {
            sort,
            dir,
            page,
            per_page,
        }
    }

    /// Query string (starting with `?`) that reproduces this state, or an
    /// empty string when all parameters are defaults.
    fn query_string(self) -> String {
        let mut params = Vec::new();
        if let Some(sort) = self.sort {
            params.push(format!("sort={}", sort.key()));
            params.push(format!("dir={}", self.dir.key()));
        }
        if self.per_page != SEARCH_PER_PAGE_DEFAULT {
            params.push(format!("per_page={}", self.per_page));
        }
        if self.page > 1 {
            params.push(format!("page={}", self.page));
        }
        if params.is_empty() {
            String::new()
        } else {
            format!("?{}", params.join("&"))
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
    pub live_peers: u32,
    pub seeders: u32,
    pub connecting_peers: u32,
    pub queued_peers: u32,
    pub peers: Vec<BtPeerRow>,
}

/// One live BitTorrent peer shown in diagnostics/API.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BtPeerRow {
    pub address: String,
    pub state: String,
    pub client: String,
    pub uploaded_bytes: u64,
    pub fetched_bytes: u64,
}

/// Global BitTorrent DHT summary shown in diagnostics/API.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BtDhtRow {
    pub enabled: bool,
    pub listen_addr: String,
    pub id: String,
    pub ipv4_nodes: usize,
    pub ipv6_nodes: usize,
    pub outstanding_requests: usize,
}

/// One active hybrid download's incoming BitTorrent seeding listener.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HybridListenerRow {
    pub name: String,
    pub address: String,
    pub error: Option<String>,
}

/// One configured or probed BitTorrent tracker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BtTrackerRow {
    pub torrent_id: usize,
    pub torrent_name: String,
    pub url: String,
    /// `configured`, `ok` or `error`.
    pub status: String,
    pub error: Option<String>,
    pub latency_ms: Option<u64>,
    pub interval_secs: Option<u64>,
    pub seeders: Option<u64>,
    pub leechers: Option<u64>,
    pub peers: Option<u64>,
    pub checked_secs_ago: Option<u64>,
}

/// Per-peer corruption reputation summary shown on the Status page/API.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReputationRow {
    pub corrupt_bytes: u64,
    pub banned_peers: usize,
    pub tracked_peers: usize,
}

/// Startup diagnostics for shared-file hashing and BitTorrent restore.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartupDiagRow {
    pub shared_cache_exact: u64,
    pub shared_cache_grace: u64,
    pub shared_cache_miss: u64,
    pub shared_cache_deferred: u64,
    pub shared_hash_bytes: u64,
    pub shared_hash_nanos: u64,
    pub bt_restore_nanos: u64,
    pub bt_restore_torrents: u64,
    pub bt_restore_state: String,
    pub bt_restore_settled_nanos: u64,
}

/// NAT-PMP/UPnP port-forwarding status shown on the Status page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortForwardRow {
    pub backend: Option<String>,
    pub gateway: Option<String>,
    pub local_ip: Option<String>,
    pub external_ip: Option<String>,
    pub mappings: Vec<String>,
    pub error: Option<String>,
}

pub struct WebState {
    pub version: String,
    pub downloads: Vec<DownloadRow>,
    pub servers: Vec<ServerRow>,
    /// Raw server.met entries mirrored from the session (preserves tags).
    pub server_entries: Vec<lphant_ed2k::servermet::ServerMetEntry>,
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
    /// Present whenever a BitTorrent session is active (`enabled=false` means
    /// librqbit DHT is disabled).
    pub bt_dht: Option<BtDhtRow>,
    pub bt_trackers_enabled: bool,
    pub bt_trackers: Vec<BtTrackerRow>,
    /// Incoming seeding listeners of attached hybrid downloads.
    pub hybrid_listeners: Vec<HybridListenerRow>,
    /// NAT-PMP/UPnP port-forwarding status (`None` when disabled).
    pub port_forward: Option<PortForwardRow>,
    /// IP filter/blocklist summary (`None` when disabled without errors).
    pub ip_filter: Option<String>,
    /// Cached free bytes on the download filesystem.
    pub disk_free_bytes: Option<u64>,
    /// Configured shared disk-write limit in bytes/s (`None` = unlimited).
    pub write_limit_bps: Option<u64>,
    /// Cumulative bytes written through the shared download write limiter.
    pub write_bytes: u64,
    /// Peer corruption reputation summary (`None` when no activity).
    pub reputation: Option<ReputationRow>,
    /// Startup diagnostics for SharedFolders hashing and BitTorrent restore.
    pub startup_diag: StartupDiagRow,
    /// A foreground probe command is queued for the REPL loop.
    pub bt_probe_pending: bool,
    pub ed2k_search_query: String,
    pub ed2k_search_results: Vec<SearchRow>,
    pub ed2k_search_error: Option<String>,
    pub kad_search_query: String,
    pub kad_search_results: Vec<SearchRow>,
    pub kad_search_error: Option<String>,
    /// Combined eDonkey + Kad search waiting for foreground commands.
    pub search_pending: bool,
    pub match_query: String,
    pub match_candidates: Vec<MatchRow>,
    pub match_error: Option<String>,
    /// Automatic per-torrent cross-network search state shown in item details.
    pub auto_matches: Vec<AutoMatchRow>,
    /// A foreground match command is queued for the REPL loop.
    pub match_pending: bool,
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
            server_entries: Vec::new(),
            ed2k_connection: Ed2kConnectionRow::default(),
            shared_files: Vec::new(),
            uploads: Vec::new(),
            password: None,
            sessions: Vec::new(),
            config: Vec::new(),
            config_types: Vec::new(),
            kad: None,
            bittorrent: Vec::new(),
            bt_dht: None,
            bt_trackers_enabled: false,
            bt_trackers: Vec::new(),
            hybrid_listeners: Vec::new(),
            port_forward: None,
            ip_filter: None,
            disk_free_bytes: None,
            write_limit_bps: None,
            write_bytes: 0,
            reputation: None,
            startup_diag: StartupDiagRow::default(),
            bt_probe_pending: false,
            ed2k_search_query: String::new(),
            ed2k_search_results: Vec::new(),
            ed2k_search_error: None,
            kad_search_query: String::new(),
            kad_search_results: Vec::new(),
            kad_search_error: None,
            search_pending: false,
            match_query: String::new(),
            match_candidates: Vec::new(),
            match_error: None,
            auto_matches: Vec::new(),
            match_pending: false,
            control_socket: None,
            pending_commands: Vec::new(),
        }
    }
}

impl WebState {
    pub fn lang(&self) -> Lang {
        Lang::from_config(
            self.config
                .iter()
                .find(|(key, _)| key == "Language")
                .map(|(_, value)| value.as_str()),
        )
    }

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

fn bind_listener(addr: SocketAddr) -> io::Result<TcpListener> {
    if let SocketAddr::V6(v6) = addr {
        if v6.ip().is_unspecified() {
            let socket = socket2::Socket::new(
                socket2::Domain::IPV6,
                socket2::Type::STREAM,
                Some(socket2::Protocol::TCP),
            )?;
            socket.set_only_v6(false)?;
            socket.set_reuse_address(true)?;
            socket.bind(&addr.into())?;
            socket.listen(128)?;
            return Ok(socket.into());
        }
    }
    TcpListener::bind(addr)
}

impl WebServer {
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let addr = addr
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no socket address"))?;
        let listener = bind_listener(addr)?;
        Ok(Self {
            listener,
            state: Arc::new(RwLock::new(WebState::default())),
        })
    }

    /// Binds the web front-end, preferring a dual-stack IPv6/IPv4 wildcard
    /// listener (`[::]:port`) and falling back to IPv4 (`0.0.0.0:port`) when
    /// IPv6 is unavailable or cannot be made dual-stack.
    pub fn bind_dual_stack(port: u16) -> io::Result<Self> {
        let v6 = SocketAddr::from((Ipv6Addr::UNSPECIFIED, port));
        match Self::bind(v6) {
            Ok(server) => Ok(server),
            Err(v6_error) => {
                let v4 = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
                Self::bind(v4).map_err(|v4_error| {
                    io::Error::new(
                        v4_error.kind(),
                        format!("[::]:{port}: {v6_error}; 0.0.0.0:{port}: {v4_error}"),
                    )
                })
            }
        }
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
    content_type: String,
    range: Option<String>,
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
        let stored_password = state
            .password
            .clone()
            .filter(|password| !password.is_empty());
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
            let lang = current_language(state);
            return respond(
                &mut stream,
                200,
                "text/html; charset=utf-8",
                &localize_html(lang, &render_login(true)),
            );
        }
        // Already validated sessions skip the form (1.09 `m_ProcessLogonScreen`).
        if request.method == "GET" && authenticated {
            return redirect(&mut stream, "/", None);
        }
        let lang = current_language(state);
        return respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &localize_html(lang, &render_login(request.method == "POST")),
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

    if request.path == "/metrics" && request.method == "GET" {
        let state = state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        return respond(
            &mut stream,
            200,
            "text/plain; version=0.0.4; charset=utf-8",
            &render_metrics(&state),
        );
    }

    if let Some(rest) = request.path.strip_prefix("/api/v1/shared/") {
        if let Some(hash) = rest.strip_suffix("/content") {
            if request.method != "GET" {
                return respond(
                    &mut stream,
                    405,
                    "text/plain; charset=utf-8",
                    "method not allowed\n",
                );
            }
            return handle_shared_content(&mut stream, state, &request, hash);
        }
    }

    if request.path == "/api/v1/events" {
        if request.method != "GET" {
            return respond(
                &mut stream,
                405,
                "text/plain; charset=utf-8",
                "method not allowed\n",
            );
        }
        return handle_events(&mut stream, state);
    }

    if let Some(result) = handle_api_v1_control(&mut stream, &request, state) {
        return result;
    }

    if request.path == "/servers/export" && request.method == "GET" {
        return handle_servers_export(&mut stream, state);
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
    if matches!(
        request.path.as_str(),
        "/config/password" | "/status/password"
    ) && request.method == "POST"
    {
        return handle_status_password(&mut stream, &request, state);
    }

    if request.path == "/add-link" && request.method == "POST" {
        return handle_add_link(&mut stream, &request, state);
    }
    if request.path == "/bt-upload" && request.method == "POST" {
        return handle_bt_upload(&mut stream, &request, state);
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
            if key == "UserName" && value.chars().count() > MAX_USERNAME_LEN {
                return respond(
                    &mut stream,
                    400,
                    "text/plain; charset=utf-8",
                    "invalid eDonkey username\n",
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
    if request.path == "/search-download-all" && request.method == "POST" {
        return handle_search_download_all(&mut stream, state);
    }
    if request.path == "/search-match" && request.method == "POST" {
        return handle_search_match(&mut stream, &request, state);
    }
    if request.path == "/bt-match" && request.method == "POST" {
        return handle_bt_match(&mut stream, &request, state);
    }
    if request.path == "/match-attach" && request.method == "POST" {
        return handle_match_attach(&mut stream, &request, state);
    }
    if request.path == "/bt-probe" && request.method == "POST" {
        return handle_bt_probe(&mut stream, &request, state);
    }

    let state = state
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let lang = state.lang();
    let mut html = |body: String| {
        respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &localize_html(lang, &body),
        )
    };
    if is_search_path(&request.path) {
        html(render_search(&state, SearchOrder::from_request(&request)))
    } else if is_welcome_path(&request.path)
        || is_downloads_path(&request.path)
        || is_uploads_path(&request.path)
        || is_kad_path(&request.path)
        || is_bittorrent_path(&request.path)
    {
        html(render_home(&state))
    } else if is_status_path(&request.path) {
        html(render_status(&state))
    } else if is_servers_path(&request.path) {
        html(render_server(&state))
    } else if is_files_path(&request.path) {
        html(render_files(&state))
    } else if is_config_path(&request.path) {
        html(render_config(&state))
    } else if request.path == "/api/status" || request.path == "/api/v1/status" {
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

/// Handles `/api/v1` control endpoints. They reuse the same allow-list,
/// daemon socket forwarding and foreground command queue as `POST /control`,
/// but return JSON (`{ok, command, result}`) and REST-style status codes.
fn handle_api_v1_control(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> Option<io::Result<()>> {
    let segments: Vec<&str> = request.path.trim_start_matches('/').split('/').collect();
    if segments.len() < 3 || segments[0] != "api" || segments[1] != "v1" {
        return None;
    }
    let method_ok = request.method == "POST";
    match segments[2] {
        "downloads" => {
            if segments.len() != 5 {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown download control endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            let index = match segments[3].parse::<usize>() {
                Ok(index) => index,
                Err(_) => {
                    return Some(api_json_response(
                        stream,
                        400,
                        false,
                        None,
                        "invalid download index",
                    ))
                }
            };
            let action = segments[4].to_ascii_lowercase();
            if !matches!(action.as_str(), "stop" | "resume" | "cancel") {
                return Some(api_json_response(
                    stream,
                    400,
                    false,
                    None,
                    "invalid download action",
                ));
            }
            let exists = {
                let state = state
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state.downloads.get(index).is_some()
            };
            if !exists {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "download not found",
                ));
            }
            let command = format!("{action} {index}");
            Some(dispatch_api_v1_control(stream, state, command))
        }
        "bittorrent" => {
            if segments.len() != 5 {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown torrent control endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            let id = match segments[3].parse::<usize>() {
                Ok(id) => id,
                Err(_) => {
                    return Some(api_json_response(
                        stream,
                        400,
                        false,
                        None,
                        "invalid torrent id",
                    ))
                }
            };
            let action = segments[4].to_ascii_lowercase();
            if !matches!(action.as_str(), "pause" | "resume" | "remove") {
                return Some(api_json_response(
                    stream,
                    400,
                    false,
                    None,
                    "invalid torrent action",
                ));
            }
            let delete_files = match parse_delete_files_body(&request.body) {
                Ok(delete_files) => delete_files,
                Err(error) => return Some(api_json_response(stream, 400, false, None, error)),
            };
            let exists = {
                let state = state
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state.bittorrent.iter().any(|torrent| torrent.id == id)
            };
            if !exists {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "torrent not found",
                ));
            }
            let command = if action == "remove" && delete_files {
                format!("bt remove {id} /delete")
            } else {
                format!("bt {action} {id}")
            };
            Some(dispatch_api_v1_control(stream, state, command))
        }
        "connect" => {
            if segments.len() != 4 {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown connect endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            let index = match segments[3].parse::<usize>() {
                Ok(index) => index,
                Err(_) => {
                    return Some(api_json_response(
                        stream,
                        400,
                        false,
                        None,
                        "invalid server index",
                    ))
                }
            };
            let exists = {
                let state = state
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state.servers.get(index).is_some()
            };
            if !exists {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "server not found",
                ));
            }
            Some(dispatch_api_v1_control(
                stream,
                state,
                format!("connect {index}"),
            ))
        }
        "disconnect" => {
            if segments.len() != 3 {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown disconnect endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            Some(dispatch_api_v1_control(
                stream,
                state,
                "disconnect".to_string(),
            ))
        }
        "callback" => {
            if segments.len() != 4 {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown callback endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            let client_id = match parse_client_id_token(segments[3]) {
                Some(client_id) => client_id,
                None => {
                    return Some(api_json_response(
                        stream,
                        400,
                        false,
                        None,
                        "invalid client id",
                    ))
                }
            };
            Some(dispatch_api_v1_control(
                stream,
                state,
                format!("callback {client_id}"),
            ))
        }
        "shared" => {
            if segments.len() != 5 || !segments[4].eq_ignore_ascii_case("priority") {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown shared endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            let hash = segments[3];
            if hash.len() != 32 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Some(api_json_response(
                    stream,
                    400,
                    false,
                    None,
                    "invalid shared hash",
                ));
            }
            let priority = match parse_priority_body(&request.body) {
                Ok(priority) => priority,
                Err(error) => return Some(api_json_response(stream, 400, false, None, error)),
            };
            let command = format!("sharedpriority {} {priority}", hash.to_ascii_lowercase());
            Some(dispatch_api_v1_control(stream, state, command))
        }
        "servers" => {
            if segments.len() != 4 {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown servers endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            match segments[3].to_ascii_lowercase().as_str() {
                "refresh" => Some(dispatch_api_v1_control(
                    stream,
                    state,
                    "servers refresh".to_string(),
                )),
                "load" => Some(handle_api_v1_servers_load(stream, request, state)),
                _ => Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown servers endpoint",
                )),
            }
        }
        "config" => {
            if segments.len() != 4 {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "unknown config endpoint",
                ));
            }
            if !method_ok {
                return Some(api_json_response(
                    stream,
                    405,
                    false,
                    None,
                    "method not allowed",
                ));
            }
            let key = segments[3];
            if key.is_empty()
                || key.len() > 128
                || key
                    .chars()
                    .any(|character| character.is_whitespace() || character.is_control())
            {
                return Some(api_json_response(
                    stream,
                    400,
                    false,
                    None,
                    "invalid configuration key",
                ));
            }
            let exists = {
                let state = state
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state.config.iter().any(|(name, _)| name == key)
            };
            if !exists {
                return Some(api_json_response(
                    stream,
                    404,
                    false,
                    None,
                    "configuration key not found",
                ));
            }
            if config_is_readonly(key) || key == "RemotePassword" {
                return Some(api_json_response(
                    stream,
                    400,
                    false,
                    None,
                    "configuration key is not writable through the API",
                ));
            }
            let value = match parse_config_value_body(&request.body) {
                Ok(value) => value,
                Err(error) => return Some(api_json_response(stream, 400, false, None, error)),
            };
            if key == "UserName" && value.chars().count() > MAX_USERNAME_LEN {
                return Some(api_json_response(
                    stream,
                    400,
                    false,
                    None,
                    "invalid eDonkey username",
                ));
            }
            let command = format!("setconfig {key} {value}");
            Some(dispatch_api_v1_command(stream, state, command))
        }
        _ => None,
    }
}

fn parse_priority_body(body: &[u8]) -> Result<u8, &'static str> {
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|_| "invalid JSON body")?;
    let object = value.as_object().ok_or("JSON body must be an object")?;
    let priority = object
        .get("priority")
        .ok_or("missing priority")?
        .as_u64()
        .ok_or("priority must be an integer")?;
    if !matches!(priority, 0 | 1 | 2 | 3 | 5) {
        return Err("invalid priority (use 0, 1, 2, 3 or 5)");
    }
    Ok(priority as u8)
}

fn parse_config_value_body(body: &[u8]) -> Result<String, &'static str> {
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|_| "invalid JSON body")?;
    let object = value.as_object().ok_or("JSON body must be an object")?;
    let value = object
        .get("value")
        .ok_or("missing value")?
        .as_str()
        .ok_or("value must be a string")?
        .trim();
    const MAX_VALUE_LEN: usize = 4096;
    if value.is_empty() || value.len() > MAX_VALUE_LEN || value.chars().any(char::is_control) {
        return Err("invalid configuration value");
    }
    Ok(value.to_string())
}

fn parse_delete_files_body(body: &[u8]) -> Result<bool, &'static str> {
    if body.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Ok(false);
    }
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|_| "invalid JSON body")?;
    let Some(object) = value.as_object() else {
        return Err("JSON body must be an object");
    };
    match object.get("delete_files") {
        None => Ok(false),
        Some(serde_json::Value::Bool(value)) => Ok(*value),
        Some(_) => Err("delete_files must be a boolean"),
    }
}

fn api_json_response(
    stream: &mut TcpStream,
    code: u16,
    ok: bool,
    command: Option<&str>,
    result: &str,
) -> io::Result<()> {
    let command = match command {
        Some(command) => format!("\"{}\"", escape_json(command)),
        None => "null".to_string(),
    };
    let body = format!(
        "{{\"ok\":{ok},\"command\":{command},\"result\":\"{}\"}}",
        escape_json(result)
    );
    respond(stream, code, "application/json; charset=utf-8", &body)
}

fn dispatch_api_v1_control(
    stream: &mut TcpStream,
    state: &Arc<RwLock<WebState>>,
    command: String,
) -> io::Result<()> {
    let Some(validated) = validate_control_command(&command) else {
        return api_json_response(
            stream,
            400,
            false,
            None,
            "command rejected by control allow-list",
        );
    };
    dispatch_api_v1_command(stream, state, validated)
}

/// Dispatches an already validated API command through the same daemon
/// socket/foreground queue as `/control` and renders a consistent JSON reply.
fn dispatch_api_v1_command(
    stream: &mut TcpStream,
    state: &Arc<RwLock<WebState>>,
    command: String,
) -> io::Result<()> {
    match dispatch_web_command(state, &command) {
        Ok(Some(reply)) => {
            if control_reply_is_error(&reply) {
                api_json_response(stream, 409, false, Some(&command), reply.trim_end())
            } else {
                api_json_response(stream, 200, true, Some(&command), reply.trim_end())
            }
        }
        Ok(None) => api_json_response(
            stream,
            202,
            true,
            Some(&command),
            "queued for foreground processing",
        ),
        Err(error) => api_json_response(
            stream,
            409,
            false,
            Some(&command),
            &format!("control socket error: {error}"),
        ),
    }
}

fn control_reply_is_error(reply: &str) -> bool {
    let trimmed = reply.trim_start();
    [
        "error:",
        "stop:",
        "resume:",
        "cancel:",
        "connect:",
        "disconnect:",
        "callback:",
        "bt add:",
        "bt pause:",
        "bt resume:",
        "bt remove:",
        "servers refresh:",
        "servers load:",
        "servers:",
        "priority shared:",
        "priority servers:",
        "sharedpriority:",
        "setconfig:",
        "Too high priority",
    ]
    .iter()
    .any(|prefix| trimmed.starts_with(prefix))
}

/// Parses a single HTTP `Range` header against `size`.
/// Returns `Ok(None)` for an absent header, `Ok(Some((start, end)))` for a
/// satisfiable inclusive range, and `Err(())` for malformed/unsatisfiable
/// ranges (responded as 416).
fn parse_byte_range(value: Option<&str>, size: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    let spec = value
        .strip_prefix("bytes=")
        .or_else(|| value.strip_prefix("BYTES="))
        .ok_or(())?;
    if spec.contains(',') {
        return Err(());
    }
    let (start_raw, end_raw) = spec.split_once('-').ok_or(())?;
    let start_raw = start_raw.trim();
    let end_raw = end_raw.trim();
    if size == 0 {
        return Err(());
    }
    if start_raw.is_empty() {
        let suffix: u64 = end_raw.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = size.saturating_sub(suffix);
        return Ok(Some((start, size - 1)));
    }
    let start: u64 = start_raw.parse().map_err(|_| ())?;
    if start >= size {
        return Err(());
    }
    let end = if end_raw.is_empty() {
        size - 1
    } else {
        end_raw.parse::<u64>().map_err(|_| ())?.min(size - 1)
    };
    if end < start {
        return Err(());
    }
    Ok(Some((start, end)))
}

fn handle_shared_content(
    stream: &mut TcpStream,
    state: &Arc<RwLock<WebState>>,
    request: &Request,
    hash: &str,
) -> io::Result<()> {
    let row = {
        let state = state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state
            .shared_files
            .iter()
            .find(|row| row.hash.eq_ignore_ascii_case(hash))
            .map(|row| (row.path.clone(), row.size))
    };
    let Some((path, size)) = row else {
        return respond(stream, 404, "text/plain; charset=utf-8", "not found\n");
    };
    let mut file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(_) => return respond(stream, 404, "text/plain; charset=utf-8", "not found\n"),
    };
    let actual_size = file
        .metadata()
        .map(|metadata| metadata.len())
        .unwrap_or(size);
    let range = match parse_byte_range(request.range.as_deref(), actual_size) {
        Ok(range) => range,
        Err(()) => {
            let response = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{actual_size}\r\nContent-Length: 0\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(response.as_bytes())?;
            return stream.flush();
        }
    };
    let (status, start, length, content_range) = match range {
        Some((start, end)) => (
            "206 Partial Content",
            start,
            end - start + 1,
            Some(format!(
                "Content-Range: bytes {start}-{end}/{actual_size}\r\n"
            )),
        ),
        None => ("200 OK", 0, actual_size, None),
    };
    file.seek(SeekFrom::Start(start))?;
    let mut headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nConnection: close\r\n"
    );
    if let Some(content_range) = content_range {
        headers.push_str(&content_range);
    }
    headers.push_str("\r\n");
    stream.write_all(headers.as_bytes())?;
    io::copy(&mut file.take(length), stream)?;
    stream.flush()
}

/// Streams server-sent status events until the client disconnects.
/// Sends an immediate `status` event, another whenever the JSON payload
/// changes, and a keepalive comment while idle.
fn handle_events(stream: &mut TcpStream, state: &Arc<RwLock<WebState>>) -> io::Result<()> {
    const HEARTBEAT: Duration = Duration::from_secs(2);
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\nX-Accel-Buffering: no\r\n\r\nretry: 5000\n\n",
    )?;
    stream.flush()?;
    let mut event_id = 0u64;
    let mut last_payload = String::new();
    let mut last_sent = Instant::now();
    loop {
        let payload = {
            let state = state
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            render_json(&state)
        };
        let frame = if event_id == 0 || payload != last_payload {
            event_id += 1;
            last_payload = payload;
            last_sent = Instant::now();
            Some(format!(
                "id: {event_id}\nevent: status\ndata: {last_payload}\n\n"
            ))
        } else if last_sent.elapsed() >= HEARTBEAT {
            last_sent = Instant::now();
            Some(": keepalive\n\n".to_string())
        } else {
            None
        };
        if let Some(frame) = frame {
            if stream.write_all(frame.as_bytes()).is_err() || stream.flush().is_err() {
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(250));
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

/// Handles `POST /add-link`: unified single-input form for eDonkey links,
/// magnet links and HTTP(S) `.torrent` URLs.
fn handle_add_link(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    const MAX_LINK_LEN: usize = 4096;
    let link = request_param(request, &["link"]).unwrap_or_default();
    let link = link.trim();
    if link.is_empty() || link.len() > MAX_LINK_LEN || link.chars().any(char::is_control) {
        return respond(stream, 400, "text/plain; charset=utf-8", "invalid link\n");
    }
    let lower = link.to_ascii_lowercase();
    if lower.starts_with("ed2k://") {
        if lphant_core::ed2k::parse_link(link).is_err() {
            return respond(
                stream,
                400,
                "text/plain; charset=utf-8",
                "invalid eDonkey link\n",
            );
        }
        match dispatch_web_command(state, link) {
            Ok(Some(reply)) if reply.starts_with("addlink:") => {
                return respond(stream, 400, "text/plain; charset=utf-8", &reply);
            }
            Ok(_) => {}
            Err(error) => {
                return respond(
                    stream,
                    502,
                    "text/plain; charset=utf-8",
                    &format!("addlink failed: {error}\n"),
                );
            }
        }
        return redirect(stream, "/", None);
    }
    if lower.starts_with("magnet:") || lower.starts_with("http://") || lower.starts_with("https://")
    {
        if link.chars().any(char::is_whitespace) {
            return respond(
                stream,
                400,
                "text/plain; charset=utf-8",
                "invalid torrent link\n",
            );
        }
        match dispatch_web_command(state, &format!("bt add {link}")) {
            Ok(Some(reply)) if reply.starts_with("bt add:") => {
                return respond(stream, 400, "text/plain; charset=utf-8", &reply);
            }
            Ok(_) => {}
            Err(error) => {
                return respond(
                    stream,
                    502,
                    "text/plain; charset=utf-8",
                    &format!("torrent add failed: {error}\n"),
                );
            }
        }
        return redirect(stream, "/", None);
    }
    respond(
        stream,
        400,
        "text/plain; charset=utf-8",
        "unsupported link: use ed2k://, magnet: or http(s)://\n",
    )
}

/// Handles `POST /bt-upload`: raw `.torrent` bytes sent by the file input
/// form after client-side validation; validates and stages the torrent then
/// dispatches `bt add <path>` through the daemon socket or REPL queue.
fn handle_bt_upload(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    if request.body.is_empty() {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "empty torrent file\n",
        );
    }
    if request.body.len() > MAX_TORRENT_BYTES {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "torrent file too large\n",
        );
    }
    if let Err(error) = lphant_bittorrent::TorrentInfo::parse(&request.body) {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            &format!("invalid torrent file: {error}\n"),
        );
    }
    let counter = TORRENT_UPLOAD_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "lphant-torrent-{}-{counter}.torrent",
        std::process::id()
    ));
    if let Err(error) = std::fs::write(&path, &request.body) {
        return respond(
            stream,
            500,
            "text/plain; charset=utf-8",
            &format!("cannot stage torrent: {error}\n"),
        );
    }
    match dispatch_web_command(state, &format!("bt add {}", path.display())) {
        Ok(Some(reply)) if reply.starts_with("bt add:") => {
            let _ = std::fs::remove_file(&path);
            let message = if reply.ends_with('\n') {
                reply
            } else {
                format!("{reply}\n")
            };
            respond(stream, 400, "text/plain; charset=utf-8", &message)
        }
        Ok(Some(_)) => {
            let _ = std::fs::remove_file(&path);
            redirect(stream, "/", None)
        }
        Ok(None) => redirect(stream, "/", None),
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("torrent upload failed: {error}\n"),
            )
        }
    }
}

/// Handles `GET /servers/export`: returns the current server list as a
/// downloadable `server.met` file.
fn handle_servers_export(stream: &mut TcpStream, state: &Arc<RwLock<WebState>>) -> io::Result<()> {
    let bytes = {
        let state = state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lphant_ed2k::servermet::serialize_server_met(&state.server_entries)
    };
    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"server.met\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    stream.write_all(headers.as_bytes())?;
    stream.write_all(&bytes)?;
    stream.flush()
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

struct ServerMetImport {
    command: String,
    /// `None` when the command was queued for foreground processing.
    reply: Option<String>,
}

fn import_server_met(
    state: &Arc<RwLock<WebState>>,
    bytes: &[u8],
    save_url: Option<&str>,
) -> Result<ServerMetImport, (u16, String)> {
    let counter = SERVER_MET_UPLOAD_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "lphant-servermet-{}-{counter}.met",
        std::process::id()
    ));
    if let Err(error) = std::fs::write(&path, bytes) {
        return Err((500, format!("cannot stage server.met: {error}")));
    }
    if let Some(url) = save_url {
        if let Err(error) = dispatch_web_command(state, &format!("setconfig ServerMetUri {url}")) {
            let _ = std::fs::remove_file(&path);
            return Err((502, format!("save ServerMetUri failed: {error}")));
        }
    }
    let command = format!("servers import {}", path.display());
    match dispatch_web_command(state, &command) {
        Ok(Some(reply)) if !reply.starts_with("servers loaded:") => {
            let _ = std::fs::remove_file(&path);
            Err((400, reply))
        }
        Ok(Some(reply)) => Ok(ServerMetImport {
            command,
            reply: Some(reply),
        }),
        Ok(None) => Ok(ServerMetImport {
            command,
            reply: None,
        }),
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            Err((502, format!("servers load failed: {error}")))
        }
    }
}

fn apply_server_met(
    stream: &mut TcpStream,
    state: &Arc<RwLock<WebState>>,
    bytes: &[u8],
    count: usize,
    save_url: Option<&str>,
) -> io::Result<()> {
    match import_server_met(state, bytes, save_url) {
        Ok(_) => {
            let message = format!("servers loaded: {count} server(s)\n");
            respond(stream, 200, "text/plain; charset=utf-8", &message)
        }
        Err((status, message)) => {
            let message = if message.ends_with('\n') {
                message
            } else {
                format!("{message}\n")
            };
            respond(stream, status, "text/plain; charset=utf-8", &message)
        }
    }
}

enum ServerLoadInput {
    Url(String),
    Bytes(Vec<u8>),
}

fn parse_api_server_load(request: &Request) -> Result<ServerLoadInput, (u16, String)> {
    let content_type = request.content_type.trim();
    let lower_content_type = content_type.to_ascii_lowercase();
    let mime = lower_content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let starts_json = request
        .body
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
        == Some(b'{');
    if mime == "application/json" || mime.ends_with("+json") || starts_json {
        let value: serde_json::Value =
            serde_json::from_slice(&request.body).map_err(|_| (400, "invalid JSON body".into()))?;
        let object = value
            .as_object()
            .ok_or((400, "JSON body must be an object".to_string()))?;
        let url = object
            .get("url")
            .ok_or((400, "missing url".to_string()))?
            .as_str()
            .ok_or((400, "url must be a string".to_string()))?
            .trim();
        if !valid_server_met_url(url) {
            return Err((
                400,
                "invalid server.met URL (use http:// or https://)".into(),
            ));
        }
        return Ok(ServerLoadInput::Url(url.to_string()));
    }
    if mime == "multipart/form-data" {
        let bytes = extract_multipart_file(content_type, &request.body)
            .map_err(|_| (400, "invalid multipart server.met upload".to_string()))?;
        return Ok(ServerLoadInput::Bytes(bytes));
    }
    Ok(ServerLoadInput::Bytes(request.body.clone()))
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn multipart_boundary(content_type: &str) -> Option<&str> {
    for parameter in content_type.split(';').skip(1) {
        let Some((name, value)) = parameter.trim().split_once('=') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case("boundary") {
            continue;
        }
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|inner| inner.strip_suffix('"'))
            .unwrap_or(value);
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

fn extract_multipart_file(content_type: &str, body: &[u8]) -> Result<Vec<u8>, ()> {
    let boundary = multipart_boundary(content_type).ok_or(())?;
    let delimiter = format!("--{boundary}");
    let delimiter = delimiter.as_bytes();
    let mut rest = body;
    let mut fallback: Option<Vec<u8>> = None;
    while let Some(position) = find_bytes(rest, delimiter) {
        let after = &rest[position + delimiter.len()..];
        if after.starts_with(b"--") {
            break;
        }
        let after = after
            .strip_prefix(b"\r\n")
            .unwrap_or_else(|| after.strip_prefix(b"\n").unwrap_or(after));
        let next = find_bytes(after, delimiter).ok_or(())?;
        let part = &after[..next];
        let part = part
            .strip_suffix(b"\r\n")
            .unwrap_or_else(|| part.strip_suffix(b"\n").unwrap_or(part));
        let split = find_bytes(part, b"\r\n\r\n")
            .map(|position| (position, 4))
            .or_else(|| find_bytes(part, b"\n\n").map(|position| (position, 2)));
        if let Some((header_end, separator_len)) = split {
            let headers = part[..header_end].to_ascii_lowercase();
            let payload = &part[header_end + separator_len..];
            if find_bytes(&headers, b"filename=").is_some() {
                return Ok(payload.to_vec());
            }
            if fallback.is_none() && !payload.is_empty() {
                fallback = Some(payload.to_vec());
            }
        }
        rest = &after[next..];
    }
    fallback.ok_or(())
}

fn handle_api_v1_servers_load(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    let input = match parse_api_server_load(request) {
        Ok(input) => input,
        Err((code, message)) => return api_json_response(stream, code, false, None, &message),
    };
    let (bytes, save_url) = match input {
        ServerLoadInput::Url(url) => match fetch_server_met(&url) {
            Ok(bytes) => (bytes, Some(url)),
            Err(error) => return api_json_response(stream, 502, false, None, &error),
        },
        ServerLoadInput::Bytes(bytes) => (bytes, None),
    };
    if bytes.is_empty() {
        return api_json_response(stream, 400, false, None, "empty server.met file");
    }
    if bytes.len() > MAX_SERVER_MET_BYTES {
        return api_json_response(stream, 400, false, None, "server.met file too large");
    }
    if let Err(error) = lphant_ed2k::servermet::parse_server_met(&bytes) {
        return api_json_response(
            stream,
            400,
            false,
            None,
            &format!("invalid server.met: {error}"),
        );
    }
    match import_server_met(state, &bytes, save_url.as_deref()) {
        Ok(import) => match import.reply {
            Some(reply) => {
                api_json_response(stream, 200, true, Some(&import.command), reply.trim_end())
            }
            None => api_json_response(
                stream,
                202,
                true,
                Some(&import.command),
                "queued for foreground processing",
            ),
        },
        Err((status, message)) => {
            api_json_response(stream, status, false, None, message.trim_end())
        }
    }
}

fn handle_status_username(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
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

fn handle_status_password(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    const MAX_PASSWORD_LEN: usize = 256;
    let password = request_param(request, &["password", "new_password"])
        .unwrap_or_default()
        .trim()
        .to_string();
    let confirm = request_param(request, &["confirm", "confirm_password"])
        .unwrap_or_default()
        .trim()
        .to_string();
    if password.is_empty()
        || password.chars().count() > MAX_PASSWORD_LEN
        || password.chars().any(char::is_control)
    {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "Enter a web password between 1 and 256 characters.\n",
        );
    }
    if password != confirm {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "Passwords do not match.\n",
        );
    }
    let command = format!("setconfig RemotePassword {password}");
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
    redirect(
        stream,
        "/login",
        Some("lphant_session=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict"),
    )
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
    redirect(stream, "/search", None)
}

/// Queues every result from the last eDonkey + Kad search.
fn handle_search_download_all(
    stream: &mut TcpStream,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    let (ed2k_count, kad_count, socket) = {
        let guard = state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            guard.ed2k_search_results.len(),
            guard.kad_search_results.len(),
            guard.control_socket.clone(),
        )
    };
    let mut commands = Vec::with_capacity(ed2k_count + kad_count);
    for index in 0..ed2k_count {
        commands.push(format!("download {index}"));
    }
    for index in 0..kad_count {
        commands.push(format!("kad download {index}"));
    }
    if commands.is_empty() {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "no search results to download\n",
        );
    }
    match socket {
        Some(socket) => {
            std::thread::spawn(move || {
                for command in commands {
                    let _ = forward_control_command(&socket, &command);
                }
            });
        }
        None => {
            let mut guard = state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.pending_commands.extend(commands);
        }
    }
    redirect(stream, "/search", None)
}

/// Handles `Find torrent` on a search result: asks the session to match
/// that result against managed and local torrent sources.
fn handle_search_match(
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
            "bad match request\n",
        );
    };
    let command = match engine {
        Network::Ed2k => format!("match-torrent ed2k {index}"),
        Network::Kad => format!("match-torrent kad {index}"),
        Network::Torrent => unreachable!(),
    };
    queue_match_pending(state);
    match dispatch_web_command(state, &command) {
        Ok(_) => {}
        Err(error) => {
            clear_match_pending(state);
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("match failed: {error}\n"),
            );
        }
    }
    redirect(stream, "/search", None)
}

/// Marks foreground match requests so pages reload while the REPL drains the
/// queue. Daemon requests already wait synchronously on the control socket.
fn queue_match_pending(state: &Arc<RwLock<WebState>>) {
    let mut guard = state
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.control_socket.is_none() {
        guard.match_pending = true;
    }
}

fn clear_match_pending(state: &Arc<RwLock<WebState>>) {
    state
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .match_pending = false;
}

/// Handles `Find eDonkey` on a BitTorrent row: asks the session to search
/// eDonkey/Kad using that torrent's name and size.
fn handle_bt_match(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    let Some(id) = request_param(request, &["id", "index"])
        .and_then(|value| value.trim().parse::<usize>().ok())
    else {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "bad torrent match request\n",
        );
    };
    queue_match_pending(state);
    match dispatch_web_command(state, &format!("match-torrent {id}")) {
        Ok(_) => {}
        Err(error) => {
            clear_match_pending(state);
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("match failed: {error}\n"),
            );
        }
    }
    redirect(stream, "/bittorrent", None)
}

/// Handles `Attach` on a cross-network candidate row. The attach is always an
/// explicit user action; nothing is auto-attached from matching alone.
fn handle_match_attach(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    let Some(index) =
        request_param(request, &["index"]).and_then(|value| value.trim().parse::<usize>().ok())
    else {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "bad match attach request\n",
        );
    };
    let torrent_id = request_param(request, &["torrent_id"])
        .and_then(|value| value.trim().parse::<usize>().ok());
    let return_to = request_param(request, &["return_to"])
        .filter(|value| matches!(value.as_str(), "/search" | "/bittorrent" | "/"))
        .unwrap_or_else(|| "/search".to_string());
    let command = match torrent_id {
        Some(id) => format!("match-attach {id} {index}"),
        None => format!("match-attach {index}"),
    };
    queue_match_pending(state);
    match dispatch_web_command(state, &command) {
        Ok(_) => {}
        Err(error) => {
            clear_match_pending(state);
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("match attach failed: {error}\n"),
            );
        }
    }
    redirect(stream, &return_to, None)
}

/// Handles `Check trackers` on a BitTorrent row: queues or forwards an
/// explicit diagnostic probe (`bt probe <id>`). Nothing is probed from GET.
fn handle_bt_probe(
    stream: &mut TcpStream,
    request: &Request,
    state: &Arc<RwLock<WebState>>,
) -> io::Result<()> {
    let Some(id) = request_param(request, &["id", "index"])
        .and_then(|value| value.trim().parse::<usize>().ok())
    else {
        return respond(
            stream,
            400,
            "text/plain; charset=utf-8",
            "bad torrent probe request\n",
        );
    };
    let return_to = request_param(request, &["return_to"])
        .filter(|value| {
            matches!(
                value.as_str(),
                "/" | "/bittorrent" | "/downloads" | "/uploads"
            )
        })
        .unwrap_or_else(|| "/bittorrent".to_string());
    {
        let mut guard = state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.control_socket.is_none() {
            guard.bt_probe_pending = true;
        }
    }
    match dispatch_web_command(state, &format!("bt probe {id}")) {
        Ok(_) => {}
        Err(error) => {
            state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .bt_probe_pending = false;
            return respond(
                stream,
                502,
                "text/plain; charset=utf-8",
                &format!("torrent probe failed: {error}\n"),
            );
        }
    }
    redirect(stream, &return_to, None)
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

/// Parses a LowID client id as decimal or hexadecimal (`0x`/bare hex).
fn parse_client_id_token(value: &str) -> Option<u32> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let (digits, radix) = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        (hex, 16)
    } else if value
        .bytes()
        .any(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_digit())
    {
        (value, 16)
    } else {
        (value, 10)
    };
    if digits.is_empty() {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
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
        "callback" if tokens.len() == 2 => {
            parse_client_id_token(tokens[1]).map(|client_id| format!("callback {client_id}"))
        }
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

/// Maximum time the web front-end waits for a daemon control command reply.
/// Covers a session tick doing one source lookup plus the command's own
/// lookup while several downloads are retrying.
const CONTROL_SOCKET_TIMEOUT: Duration = Duration::from_secs(30);

/// Sends one command line to the daemon at `socket` and reads its reply
/// until the daemon closes the connection.
fn forward_control_command(socket: &Path, command: &str) -> io::Result<String> {
    forward_control_command_with_timeout(socket, command, CONTROL_SOCKET_TIMEOUT)
}

fn forward_control_command_with_timeout(
    socket: &Path,
    command: &str,
    timeout: Duration,
) -> io::Result<String> {
    #[cfg(unix)]
    {
        lphant_core::control::request(socket, command, timeout)
    }
    #[cfg(not(unix))]
    {
        let _ = (socket, command, timeout);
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
    let mut content_type = String::new();
    let mut range: Option<String> = None;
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
            let max_body = if path == "/bt-upload" {
                MAX_TORRENT_BYTES
            } else {
                MAX_REQUEST_BODY
            };
            if parsed > max_body {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "request body too large",
                ));
            }
            content_length = Some(parsed);
        } else if lower.starts_with("cookie:") {
            cookie = header["cookie:".len()..].trim().to_string();
        } else if lower.starts_with("content-type:") {
            content_type = header["content-type:".len()..].trim().to_string();
        } else if lower.starts_with("range:") {
            range = Some(header["range:".len()..].trim().to_string());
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
        content_type,
        range,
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

fn current_language(state: &Arc<RwLock<WebState>>) -> Lang {
    let state = state
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    state.lang()
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    let haystack = haystack.to_ascii_lowercase();
    haystack.find(&needle.to_ascii_lowercase())
}

fn localize_text_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn localize_tag(lang: Lang, tag: &str) -> String {
    if lang == Lang::En || !tag.starts_with('<') {
        return tag.to_string();
    }
    let mut out = String::with_capacity(tag.len() + 16);
    let bytes = tag.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let start = index;
        while index < bytes.len()
            && (bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'-' | b'_' | b':'))
        {
            index += 1;
        }
        if index == start {
            out.push(bytes[index] as char);
            index += 1;
            continue;
        }
        let name = &tag[start..index];
        let mut cursor = index;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor < bytes.len() && bytes[cursor] == b'=' {
            cursor += 1;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor < bytes.len() && matches!(bytes[cursor], b'"' | b'\'') {
                let quote = bytes[cursor];
                let value_start = cursor + 1;
                let Some(rel_end) = tag[value_start..].find(quote as char) else {
                    out.push_str(&tag[start..]);
                    break;
                };
                let value_end = value_start + rel_end;
                let value = &tag[value_start..value_end];
                let lower = name.to_ascii_lowercase();
                let translated: String = if matches!(
                    lower.as_str(),
                    "aria-label" | "title" | "placeholder" | "data-label"
                ) {
                    let exact = tr(lang, value);
                    if exact != value {
                        exact.to_string()
                    } else if lower == "title" {
                        if let Some(prefix) = value.strip_suffix(" bytes/s") {
                            format!("{prefix} {}/s", tr(lang, "bytes"))
                        } else if let Some(prefix) = value.strip_suffix(" bytes") {
                            format!("{prefix} {}", tr(lang, "bytes"))
                        } else {
                            value.to_string()
                        }
                    } else {
                        value.to_string()
                    }
                } else {
                    value.to_string()
                };
                out.push_str(&tag[start..value_start]);
                if translated == value {
                    out.push_str(value);
                } else {
                    out.push_str(&escape(&translated));
                }
                out.push(quote as char);
                index = value_end + 1;
                continue;
            }
        }
        out.push_str(&tag[start..=index.min(tag.len() - 1)]);
        index += 1;
    }
    out
}

fn localize_markup(lang: Lang, html: &str) -> String {
    if lang == Lang::En {
        return html.to_string();
    }
    let mut out = String::with_capacity(html.len() + 1024);
    let mut position = 0usize;
    let mut skip_tag: Option<&'static str> = None;
    while position < html.len() {
        let rest = &html[position..];
        if let Some(tag) = skip_tag {
            let close = format!("</{tag}>");
            if let Some(found) = find_ci(rest, &close) {
                let end = position + found + close.len();
                out.push_str(&html[position..end]);
                position = end;
                skip_tag = None;
            } else {
                out.push_str(rest);
                break;
            }
            continue;
        }
        if rest.starts_with("<!--") {
            if let Some(end_rel) = rest.find("-->") {
                let end = position + end_rel + 3;
                out.push_str(&html[position..end]);
                position = end;
            } else {
                out.push_str(rest);
                break;
            }
            continue;
        }
        if rest.starts_with('<') {
            let Some(end_rel) = rest.find('>') else {
                out.push_str(rest);
                break;
            };
            let end = position + end_rel + 1;
            let tag = &html[position..end];
            let lower = tag.to_ascii_lowercase();
            if lower.starts_with("<script") {
                out.push_str(tag);
                position = end;
                skip_tag = Some("script");
                continue;
            }
            if lower.starts_with("<style") {
                out.push_str(tag);
                position = end;
                skip_tag = Some("style");
                continue;
            }
            out.push_str(&localize_tag(lang, tag));
            position = end;
            continue;
        }
        let end = rest
            .find('<')
            .map(|idx| position + idx)
            .unwrap_or(html.len());
        let text = &html[position..end];
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            let translated = tr(lang, trimmed);
            if translated != trimmed {
                let leading = text.len() - text.trim_start().len();
                let trailing = text.trim_end().len();
                out.push_str(&text[..leading]);
                out.push_str(&localize_text_escape(translated));
                out.push_str(&text[leading + trailing..]);
            } else {
                out.push_str(text);
            }
        } else {
            out.push_str(text);
        }
        position = end;
    }
    out
}

fn localize_html(lang: Lang, html: &str) -> String {
    let mut localized = localize_markup(lang, html);
    localized = localized.replacen(
        "<html lang=\"en\">",
        &format!("<html lang=\"{}\">", lang.code()),
        1,
    );
    localized = localized.replacen("<head>", &format!("<head>{}", js_script(lang)), 1);
    localized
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
        202 => "Accepted",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "OK",
    };
    let response = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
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
:root{--bg:#f3f5f7;--surface:#fff;--surface-subtle:#f7f9fb;--row-hover:#eef3f8;--ink:#1f2933;--muted:#5a6675;--line:#d7dee5;--accent:#1f4e79;--accent-strong:#173b5c;--accent-soft:#e8f0f8;--ok:#17643b;--ok-soft:#e7f4ec;--ok-line:#b9dcc9;--danger:#a12622;--danger-soft:#fdf2f2;--danger-line:#e3bcbc;--radius:12px;--radius-sm:8px;--shadow:0 1px 2px rgba(16,24,40,.06)}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font-family:system-ui,-apple-system,'Segoe UI',Roboto,Arial,sans-serif;font-size:16px;line-height:1.5}
a{color:var(--accent);text-decoration:none}
a:hover{text-decoration:underline}
h1{margin:0 0 24px;font-size:28px;font-weight:700;line-height:1.2}
h2{margin:0 0 16px;font-size:20px;font-weight:600;line-height:1.3}
p{margin:0 0 16px}
code{padding:2px 6px;border-radius:4px;background:var(--accent-soft);font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:14px}
.toolbar{position:relative;display:flex;flex-wrap:nowrap;align-items:center;gap:4px;padding-block:12px;padding-inline:max(24px,calc((100% - 1120px) / 2 + 24px));background:var(--surface);border-bottom:1px solid var(--line)}
.toolbar nav{display:flex;flex:1;flex-wrap:nowrap;align-items:center;gap:4px}
.nav-toggle{display:none;align-items:center;justify-content:center;width:44px;min-width:44px;margin-left:auto;padding:0;border-color:var(--line);background:var(--surface);color:var(--ink)}
.nav-toggle:hover{border-color:var(--accent);background:var(--accent-soft);color:var(--accent)}
.nav-toggle-icon{width:22px;height:22px;flex:none;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round}
.toolbar .brand{display:inline-flex;align-items:center;min-height:44px;margin-right:16px;padding:0 8px 0 0;color:var(--ink);font-size:20px;font-weight:700}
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
.config-item{display:grid;grid-template-columns:minmax(220px,1.1fr) minmax(200px,1fr);gap:12px;align-items:center;margin:0;padding:12px;border:1px solid var(--line);border-radius:var(--radius-sm);background:var(--surface-subtle);min-width:0}
.config-item .config-control{min-width:0}
.config-item .config-info{display:flex;flex-direction:column;gap:4px;min-width:0}
.input-with-unit{display:flex;align-items:center;gap:8px;min-width:0}
.input-with-unit input{flex:1 1 auto;min-width:0}
.input-with-unit .unit{color:var(--muted);font-size:14px;font-weight:600;white-space:nowrap}
.config-status{color:var(--muted);font-size:14px;font-weight:600;text-align:right;white-space:nowrap}
.config-status.saved{color:var(--accent)}
.config-status.error-text{color:var(--danger);white-space:normal}
.toast{position:fixed;right:24px;bottom:24px;z-index:1000;max-width:min(360px,calc(100vw - 32px));padding:10px 16px;border:1px solid var(--line);border-radius:999px;background:var(--surface);color:var(--muted);font-size:14px;font-weight:600;white-space:nowrap;box-shadow:0 8px 24px rgba(16,24,40,.16);opacity:0;transform:translateY(8px);pointer-events:none;transition:opacity .15s ease,transform .15s ease}
.toast:not(:empty){opacity:1;transform:translateY(0)}
.toast.saving{color:var(--accent);border-color:var(--accent);background:var(--accent-soft)}
.toast.saved{color:var(--ok);border-color:var(--ok-line);background:var(--ok-soft)}
.toast.error-text{color:var(--danger);border-color:var(--danger-line);background:var(--danger-soft);border-radius:12px;white-space:normal}
.form-status{flex-basis:100%;min-height:0;margin:0;color:var(--muted);font-size:14px;font-weight:600}
.form-status.saving{color:var(--accent)}
.form-status.saved{color:var(--ok)}
.form-status.error-text{color:var(--danger)}
.config-item button{min-width:80px;min-height:40px;padding:0 12px;font-size:14px}
.priority-cell{display:flex;align-items:center;gap:8px}
.priority-select{min-width:112px;min-height:36px;padding:0 8px;font-size:14px}
.server-actions{margin-top:16px;align-items:center;flex-wrap:wrap;width:auto}
.status-head{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px;margin:0 0 16px}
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
.button-link{display:inline-flex;align-items:center;justify-content:center;min-height:44px;padding:0 16px;border:1px solid var(--accent);border-radius:var(--radius-sm);background:var(--accent);color:var(--surface);font-size:16px;font-weight:600;text-decoration:none}
.button-link:hover{border-color:var(--accent-strong);background:var(--accent-strong);color:var(--surface);text-decoration:none}
.control{display:inline-flex;margin:0}
.controls{display:flex;flex-wrap:nowrap;gap:8px;width:max-content}
.controls button{min-height:44px;padding:0 12px;font-size:14px}
.controls .icon-button{display:inline-flex;align-items:center;justify-content:center;width:44px;min-width:44px;padding:0}
button.icon-button.success{border-color:var(--ok-line);background:var(--ok-soft);color:var(--ok)}
button.icon-button.success:hover{border-color:var(--ok);background:var(--ok);color:var(--surface)}
button.icon-button.accent{border-color:var(--accent);background:var(--accent-soft);color:var(--accent)}
button.icon-button.accent:hover{border-color:var(--accent-strong);background:var(--accent);color:var(--surface)}
.controls .icon-button:disabled,.controls .icon-button:disabled:hover{opacity:.25;filter:grayscale(1);border-color:var(--line);background:transparent;color:var(--muted);cursor:not-allowed}
.control-icon{width:18px;height:18px;flex:none;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.progress-cell{display:flex;min-width:0;width:100%;flex-direction:column;gap:6px}
.progress-track{height:8px;overflow:hidden;border-radius:999px;background:var(--accent-soft)}
.progress-fill{display:block;height:100%;border-radius:inherit;background:var(--accent)}
.progress-meta{display:flex;justify-content:space-between;gap:12px;color:var(--muted);font-size:13px;font-variant-numeric:tabular-nums;white-space:nowrap}
.progress-percent{color:var(--ink);font-weight:600}
.progress-bytes{color:var(--muted)}
.peer-count{font-variant-numeric:tabular-nums;color:var(--muted);font-weight:600;white-space:nowrap}
.modal-backdrop{position:fixed;inset:0;z-index:1100;display:grid;place-items:center;padding:24px;background:rgba(16,24,40,.45)}
.modal-backdrop[hidden]{display:none}
.modal{width:min(100%,420px);padding:24px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:0 18px 48px rgba(16,24,40,.25)}
.modal h2{margin:0 0 20px;overflow-wrap:anywhere;font-size:20px}
.modal-actions{display:flex;flex-wrap:wrap;justify-content:flex-end;gap:8px}
.table-wrap{max-width:100%;min-width:0;overflow-x:auto;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:var(--shadow)}
table{width:100%;min-width:0;border-collapse:collapse;font-size:14px}
th,td{padding:12px 16px;border-bottom:1px solid var(--line);text-align:left;vertical-align:middle}
th{background:var(--surface-subtle);color:var(--muted);font-size:14px;font-weight:600;white-space:nowrap}
tr:last-child td{border-bottom:0}
.data-table tbody tr:nth-child(even){background:var(--surface-subtle)}
.data-table tbody tr:hover{background:var(--row-hover)}
.status-table{min-width:0}
.status-table th{width:160px;white-space:normal}
.status-table td{overflow-wrap:anywhere}
.inline-form{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin:0}
.inline-form input{flex:1 1 220px;min-width:0;min-height:40px}
.config-password-form{display:flex;flex-wrap:nowrap;align-items:center;gap:8px;margin:0;width:100%;max-width:100%;min-width:0}
.config-password-form input{flex:1 1 0;width:0;min-width:0;min-height:40px}
.config-password-form button{flex:0 0 auto;white-space:nowrap}
.empty{padding:24px 16px;color:var(--muted);text-align:center}
.error{margin:0 0 16px;color:var(--danger);font-weight:600}
.filters{display:flex;flex-wrap:wrap;gap:8px;margin:0 0 24px}
.filter{display:inline-flex;align-items:center;gap:6px;min-height:44px;padding:0 16px;border:1px solid var(--line);border-radius:999px;background:var(--surface);color:var(--ink);font-size:14px;font-weight:600}
.sort-icon{width:16px;height:16px;flex:none;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.filter:hover{border-color:var(--accent);text-decoration:none}
.filter.active{border-color:var(--accent);background:var(--accent);color:var(--surface)}
.forms-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:16px;margin:0 0 24px}
.forms-grid .card{margin:0}
.quick-add{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin:0 0 24px}
.quick-add form{display:flex;flex:1 1 420px;align-items:center;gap:8px;min-width:0;margin:0}
.quick-add form.quick-add-upload{flex:1 1 300px}
.quick-add input{flex:1 1 0;width:0;min-width:0}
.quick-add input[type="file"]{padding:8px;font-size:14px}
.quick-add button{flex:none;white-space:nowrap}
.details-toggle{display:inline-flex;align-items:center;justify-content:center;width:44px;min-width:44px;height:44px;padding:0;border:1px solid var(--line);border-radius:var(--radius-sm);background:var(--surface);color:var(--ink)}
.details-toggle:hover,.details-toggle[aria-expanded="true"]{border-color:var(--accent);background:var(--accent-soft);color:var(--accent)}
.details-info{width:20px;height:20px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.details-cell{width:68px;padding-right:0}
td.details-cell,th.details-cell{padding-right:0}
.detail-row[hidden]{display:none!important}
.detail-row td{padding:0 16px 16px;background:var(--surface-subtle)}
.data-table tbody tr.detail-row:nth-child(even),.data-table tbody tr.detail-row:hover{background:transparent}
.detail-panel{display:grid;gap:16px;min-width:0;max-width:100%;padding:16px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface)}
.detail-panel>*{min-width:0;max-width:100%}
.detail-panel code,.detail-panel summary,.detail-panel a{overflow-wrap:anywhere;word-break:break-word;white-space:normal}
.detail-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:12px 16px;margin:0;min-width:0}
.detail-grid>div{display:grid;gap:4px;min-width:0}
.detail-grid dt{color:var(--muted);font-size:13px;font-weight:600}
.detail-grid dd{margin:0;min-width:0;overflow-wrap:anywhere}
.detail-grid-compact{grid-template-columns:repeat(auto-fit,minmax(120px,1fr));gap:8px 12px}
.detail-section{display:grid;gap:8px;min-width:0}
.detail-section h3{margin:0;font-size:16px}
.detail-section .muted{margin:0}
.detail-list{display:grid;gap:10px;margin:0;padding:0;list-style:none;min-width:0}
.detail-item{display:grid;gap:8px;min-width:0;padding:12px;border:1px solid var(--line);border-radius:var(--radius-sm);background:var(--surface-subtle)}
.detail-item-head{display:flex;flex-wrap:wrap;align-items:center;gap:8px;min-width:0}
.detail-item-title{min-width:0;overflow-wrap:anywhere}
.detail-item-badges{display:flex;flex-wrap:wrap;gap:6px}
.detail-item-meta{color:var(--muted);font-size:13px;overflow-wrap:anywhere}
.detail-link{display:block;max-width:100%;overflow-wrap:anywhere;word-break:break-word;white-space:normal}
.detail-item-actions{display:flex;flex-wrap:wrap;gap:8px}
.detail-actions{display:flex;flex-wrap:wrap;gap:8px}
.detail-error{color:var(--danger);font-weight:600;overflow-wrap:anywhere}
.badge{display:inline-flex;align-items:center;min-height:24px;padding:0 8px;border-radius:999px;background:var(--accent-soft);color:var(--accent);font-size:14px;font-weight:600;white-space:nowrap}
.badge.ok{background:var(--ok-soft);color:var(--ok)}
.badge.neutral{background:var(--bg);color:var(--muted);border:1px solid var(--line)}
.badge.danger{background:var(--danger-soft);color:var(--danger)}
.data-table th.num,.data-table td.num{text-align:right;white-space:nowrap;font-variant-numeric:tabular-nums}
.downloads-table,.uploads-table{table-layout:fixed;min-width:0;width:100%}
.downloads-table .col-name{width:auto}
.downloads-table .col-network{width:92px}
.downloads-table .col-size{width:90px}
.downloads-table .col-progress{width:190px}
.downloads-table .col-speed{width:96px}
.downloads-table .col-peers{width:64px}
.downloads-table .col-controls{width:176px}
.downloads-table .col-info{width:68px}
.bt-controls{flex-wrap:nowrap;justify-content:flex-end;align-content:center;width:auto}
.downloads-table td{padding:12px}
.downloads-table td:first-child,.downloads-table th:first-child{padding-left:16px}
.downloads-table td:last-child,.downloads-table th:last-child{padding-right:16px}
.downloads-table td:first-child{overflow-wrap:anywhere}
.data-table .search-name{min-width:220px;overflow-wrap:anywhere}
.data-table .search-network{white-space:nowrap}
.data-table .search-hash{color:var(--muted);font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:13px;overflow-wrap:anywhere}
.search-actions{white-space:nowrap}
.search-actions .control+.control{margin-left:8px}
.match-table code{overflow-wrap:anywhere;white-space:normal}
.match-table .match-name{min-width:180px;overflow-wrap:anywhere}
.shared-folders{display:flex;flex-wrap:wrap;gap:8px;margin:0}
.shared-folders code{overflow-wrap:anywhere}
.files-table{min-width:920px}
.files-table .file-name{min-width:180px;overflow-wrap:anywhere}
.files-table .file-hash{color:var(--muted);font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:13px;overflow-wrap:anywhere}
.files-table .file-path{min-width:200px;overflow-wrap:anywhere}
.servers-table{min-width:760px}
.servers-table .server-name{min-width:140px;overflow-wrap:anywhere}
.servers-table .server-address{white-space:nowrap}
.search-controls{display:flex;flex-wrap:wrap;align-items:flex-end;justify-content:space-between;gap:12px;margin:0 0 24px}
.search-controls .filters{margin:0}
.search-results{margin-top:24px}
.search-download-all{margin:0 0 16px}
.per-page-form{display:flex;flex-wrap:wrap;align-items:flex-end;gap:8px;margin:0}
.per-page-form .field{flex:none;width:auto;min-width:140px}
.per-page-form select{min-width:110px}
.pagination{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px;margin:16px 0 0}
.pagination-summary{margin:0;color:var(--muted);font-size:14px;font-variant-numeric:tabular-nums}
.pagination-controls{display:flex;flex-wrap:wrap;align-items:center;gap:6px}
.pagination-link{display:inline-flex;align-items:center;justify-content:center;min-width:40px;min-height:40px;padding:0 10px;border:1px solid var(--line);border-radius:var(--radius-sm);background:var(--surface);color:var(--ink);font-size:14px;font-weight:600;font-variant-numeric:tabular-nums}
.pagination-link:hover{border-color:var(--accent);background:var(--accent-soft);text-decoration:none}
.pagination-link.active{border-color:var(--accent);background:var(--accent);color:var(--surface)}
.pagination-link.disabled{color:var(--muted);opacity:.55;pointer-events:none}
.pagination-ellipsis{padding:0 4px;color:var(--muted)}
.login-wrap{display:grid;min-height:100vh;place-items:center;padding:24px}
.login-card{width:min(100%,420px);padding:32px;border:1px solid var(--line);border-radius:var(--radius);background:var(--surface);box-shadow:var(--shadow)}
.login-card h1{margin-bottom:8px}
.login-card .lead{margin-bottom:24px}
.login-card form{display:flex;flex-direction:column;align-items:stretch;gap:16px;margin:24px 0 0}
.login-card .field{flex:none}
.login-card button{width:100%}
.sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0}
@media(max-width:1024px){
.downloads-table,.uploads-table{display:block;width:100%;min-width:0;table-layout:auto}
.downloads-table colgroup,.downloads-table thead,.uploads-table thead{display:none}
.downloads-table tbody,.uploads-table tbody{display:flex;flex-direction:column;width:100%}
.downloads-table tr:not(.detail-row),.uploads-table tr:not(.detail-row){display:flex;flex-wrap:wrap;align-items:flex-start;gap:10px 16px;padding:12px;border-bottom:1px solid var(--line)}
.downloads-table tr:not(.detail-row)>td,.uploads-table tr:not(.detail-row)>td{display:flex;flex-direction:column;align-items:flex-start;gap:2px;min-width:0;padding:0;border:0;text-align:left;white-space:normal;overflow-wrap:anywhere}
.downloads-table tr:not(.detail-row)>td::before,.uploads-table tr:not(.detail-row)>td::before{content:attr(data-label);color:var(--muted);font-size:12px;font-weight:600;line-height:1.2}
.downloads-table td.details-cell,.uploads-table td.details-cell{flex:0 0 44px}
.downloads-table td.details-cell::before,.uploads-table td.details-cell::before,.downloads-table td.cell-name::before,.uploads-table td.cell-name::before,.downloads-table td.cell-controls::before{content:none}
.downloads-table td.cell-name,.uploads-table td.cell-name{flex:1 1 160px;font-size:16px;font-weight:600}
.downloads-table td.cell-network,.downloads-table td.cell-size,.downloads-table td.cell-speed,.downloads-table td.cell-peers,.uploads-table td.cell-meta{flex:1 1 84px}
.downloads-table td.cell-progress{flex:1 1 100%}
.downloads-table td.cell-controls{flex:1 1 100%;align-items:flex-end}
.downloads-table .progress-cell{min-width:0;width:100%}
.downloads-table .progress-meta{flex-wrap:wrap;gap:4px 12px;white-space:normal}
.downloads-table tr.detail-row,.uploads-table tr.detail-row{display:block;border-bottom:1px solid var(--line)}
.downloads-table tr.detail-row>td,.uploads-table tr.detail-row>td{display:block;width:100%;padding:12px;border:0;background:transparent}
.downloads-table td.details-cell,.uploads-table td.details-cell{padding-right:0}
.empty-table tbody{display:block}
.empty-table tr>td{display:block;width:100%}
.empty-table tr>td::before{content:none}
}
@media(max-width:720px){.toolbar{padding:8px 16px;flex-wrap:nowrap}.toolbar .brand{margin-right:0;padding-left:0}.nav-toggle{display:inline-flex}.toolbar nav{display:none;position:absolute;left:0;right:0;top:100%;z-index:900;flex-direction:column;align-items:stretch;gap:4px;padding:8px 16px 12px;background:var(--surface);border-bottom:1px solid var(--line);box-shadow:0 8px 16px rgba(16,24,40,.08)}.toolbar.nav-open nav{display:flex}.toolbar nav .normal{width:100%;justify-content:flex-start;min-height:44px;padding:8px 12px}.toolbar a[href='/logout']{margin-left:0}}
@media(max-width:640px){.shell{padding:24px 16px 40px}.card,.login-card{padding:20px}.config-item{grid-template-columns:minmax(0,1fr)}.empty-table{display:block;min-width:0;width:100%}.empty-table thead{display:none}.empty-table tbody,.empty-table tr{display:block}.empty-table td.empty{display:block;width:100%;text-align:left;overflow-wrap:anywhere}.detail-grid{grid-template-columns:1fr}.detail-row td{padding:0 12px 12px}}
</style>"#;

const FORM_HELPERS_SCRIPT: &str = r#"<script>
(function () {
  window.enhanceForm = function (form, options) {
    if (!form) return;
    options = options || {};
    var input = options.input || null;
    form.addEventListener('submit', function (event) {
      event.preventDefault();
      if (options.requireInput && !input) return;
      if (options.validate) {
        var validation = options.validate(form);
        if (validation) {
          window.showToast(window.tr('Error') + ': ' + validation, 'error-text');
          return;
        }
      }
      var button = form.querySelector('button[type="submit"]');
      if (button && button.disabled) return;
      if (button) {
        button.disabled = true;
        button.setAttribute('aria-busy', 'true');
      }
      if (input) input.removeAttribute('aria-invalid');
      window.showToast(options.saving || window.tr('Saving…'), 'saving');
      var bodyPromise;
      try {
        bodyPromise = Promise.resolve(
          options.body
            ? options.body(form)
            : new URLSearchParams(new FormData(form)).toString()
        );
      } catch (error) {
        bodyPromise = Promise.reject(error);
      }
      bodyPromise.then(function (body) {
        return fetch(options.endpoint, {
          method: 'POST',
          headers: { 'Content-Type': options.contentType || 'application/x-www-form-urlencoded' },
          body: body
        });
      }).then(function (response) {
        if (!response.ok) {
          if (response.status === 400 && options.invalidMessage) {
            throw new Error(options.invalidMessage);
          }
          return response.text().then(function (text) {
            throw new Error(text.trim() || response.statusText);
          });
        }
        return response.text();
      }).then(function (text) {
        var message = options.successFromResponse
          ? (text.trim() || window.tr('Done'))
          : (options.successMessage || window.tr('Added'));
        window.showToast(message, 'saved');
        if (options.flash !== false) window.flashToast(message, 'saved');
        if (options.reload) {
          setTimeout(function () { window.location.reload(); }, 500);
        } else if (options.successUrl) {
          setTimeout(function () { window.location.href = options.successUrl; }, 500);
        } else if (options.reenableOnSuccess && button) {
          button.disabled = false;
          button.removeAttribute('aria-busy');
        }
      }).catch(function (error) {
        if (button) {
          button.disabled = false;
          button.removeAttribute('aria-busy');
        }
        if (input) input.setAttribute('aria-invalid', 'true');
        window.showToast(window.tr('Error') + ': ' + error.message, 'error-text');
      });
    });
  };
  window.enhancePrioritySelect = function (select, action, extraName, extraValue) {
    if (!select) return;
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
      setStatus(window.tr('Saving…'), 'saving');
      var body = new URLSearchParams();
      body.set('action', action);
      if (extraName) body.set(extraName, extraValue);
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
        setStatus(window.tr('Saved'), 'saved');
        setTimeout(function () {
          if (status && status.textContent === window.tr('Saved')) setStatus('', '');
        }, 1500);
      }).catch(function (error) {
        setStatus(window.tr('Error') + ': ' + error.message, 'error-text');
        select.value = last;
      });
    });
  };
})();
</script>"#;

const FORM_BUSY_SCRIPT: &str = r#"<script>
(function () {
  var toolbar = document.querySelector('.toolbar');
  var navToggle = toolbar ? toolbar.querySelector('.nav-toggle') : null;
  function setNavOpen(open) {
    if (!toolbar || !navToggle) return;
    toolbar.classList.toggle('nav-open', open);
    navToggle.setAttribute('aria-expanded', open ? 'true' : 'false');
    navToggle.setAttribute('aria-label', open ? window.tr('Close navigation') : window.tr('Open navigation'));
  }
  if (toolbar && navToggle) {
    navToggle.addEventListener('click', function (event) {
      event.stopPropagation();
      setNavOpen(!toolbar.classList.contains('nav-open'));
    });
    document.addEventListener('click', function (event) {
      if (toolbar.classList.contains('nav-open') && !toolbar.contains(event.target)) {
        setNavOpen(false);
      }
    });
    document.addEventListener('keydown', function (event) {
      if (event.key === 'Escape') setNavOpen(false);
    });
    window.addEventListener('resize', function () {
      if (window.innerWidth > 720) setNavOpen(false);
    });
  }
  var toast = document.getElementById('app-toast');
  var hideTimer = null;
  var flashKey = 'lphant-toast';
  function applyToast(text, kind, duration) {
    if (!toast) return;
    if (hideTimer) {
      clearTimeout(hideTimer);
      hideTimer = null;
    }
    toast.textContent = text || '';
    toast.className = 'toast' + (kind ? ' ' + kind : '');
    if (!text) return;
    var ms = typeof duration === 'number' && duration > 0
      ? duration
      : (kind === 'error-text' ? 5000 : kind === 'saving' ? 0 : 2200);
    if (ms > 0) {
      hideTimer = setTimeout(function () {
        if (toast.textContent === text) {
          toast.textContent = '';
          toast.className = 'toast';
        }
      }, ms);
    }
  }
  window.showToast = function (text, kind, duration) {
    applyToast(text, kind, duration);
  };
  window.flashToast = function (text, kind, duration) {
    try {
      sessionStorage.setItem(flashKey, JSON.stringify({
        text: text,
        kind: kind || '',
        duration: duration || 0
      }));
    } catch (e) {}
  };
  try {
    var raw = sessionStorage.getItem(flashKey);
    if (raw) {
      sessionStorage.removeItem(flashKey);
      var flash = JSON.parse(raw);
      if (flash && flash.text) applyToast(flash.text, flash.kind, flash.duration);
    }
  } catch (e) {}
  function controlMessages(action) {
    switch (action) {
      case 'stop': return [window.tr('Stopping…'), window.tr('Stopped')];
      case 'resume': return [window.tr('Resuming…'), window.tr('Resumed')];
      case 'cancel': return [window.tr('Cancelling…'), window.tr('Cancelled')];
      case 'bt-pause': return [window.tr('Pausing…'), window.tr('Paused')];
      case 'bt-resume': return [window.tr('Resuming…'), window.tr('Resumed')];
      case 'bt-remove': return [window.tr('Removing…'), window.tr('Removed')];
      case 'connect': return [window.tr('Connecting…'), window.tr('Done')];
      case 'disconnect': return [window.tr('Disconnecting…'), window.tr('Done')];
      case 'servers-refresh': return [window.tr('Refreshing…'), window.tr('Refreshed')];
      default: return [window.tr('Working…'), window.tr('Done')];
    }
  }
  var modal = document.getElementById('confirm-modal');
  var confirmTitle = document.getElementById('confirm-title');
  var confirmKeep = document.getElementById('confirm-keep');
  var confirmOk = document.getElementById('confirm-ok');
  var pendingForm = null;
  var lastFocused = null;
  function closeConfirm() {
    if (!modal || modal.hidden) return;
    modal.hidden = true;
    pendingForm = null;
    if (lastFocused && lastFocused.focus) lastFocused.focus();
  }
  function performControl(form) {
    var button = form.querySelector('button[type="submit"]');
    if (!button || button.disabled) return;
    var body = new URLSearchParams();
    new FormData(form).forEach(function (value, key) { body.set(key, value); });
    var action = String(body.get('action') || '');
    var messages = controlMessages(action);
    button.disabled = true;
    button.setAttribute('aria-busy', 'true');
    applyToast(messages[0], 'saving');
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
      applyToast(messages[1], 'saved');
      window.flashToast(messages[1], 'saved');
      setTimeout(function () { window.location.reload(); }, 450);
    }).catch(function (error) {
      button.disabled = false;
      button.removeAttribute('aria-busy');
      applyToast(window.tr('Error') + ': ' + error.message, 'error-text');
    });
  }
  function openConfirm(form) {
    if (!modal || !confirmTitle) {
      performControl(form);
      return;
    }
    pendingForm = form;
    lastFocused = document.activeElement;
    confirmTitle.textContent = form.getAttribute('data-confirm') || window.tr('Confirm action');
    modal.hidden = false;
    if (confirmKeep) confirmKeep.focus();
  }
  if (modal && confirmKeep && confirmOk) {
    confirmKeep.addEventListener('click', closeConfirm);
    confirmOk.addEventListener('click', function () {
      var form = pendingForm;
      pendingForm = null;
      modal.hidden = true;
      if (form) performControl(form);
    });
    modal.addEventListener('click', function (event) {
      if (event.target === modal) closeConfirm();
    });
    document.addEventListener('keydown', function (event) {
      if (event.key === 'Escape' && !modal.hidden) closeConfirm();
    });
  }
  document.querySelectorAll('form[action="/control"]').forEach(function (form) {
    form.addEventListener('submit', function (event) {
      if (event.defaultPrevented) return;
      var button = form.querySelector('button[type="submit"]');
      if (!button || button.disabled) return;
      event.preventDefault();
      if (form.getAttribute('data-confirm')) {
        openConfirm(form);
      } else {
        performControl(form);
      }
    });
  });
  document.querySelectorAll('form').forEach(function (form) {
    form.addEventListener('submit', function (event) {
      if (event.defaultPrevented) return;
      var button = form.querySelector('button[type="submit"], button:not([type])');
      if (!button || button.disabled) return;
      setTimeout(function () {
        if (!button.disabled) {
          button.disabled = true;
          button.setAttribute('aria-busy', 'true');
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

fn page_start(title: &str, refresh: Option<(u32, &str)>) -> String {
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
         <title>{}</title><link rel=\"icon\" type=\"image/svg+xml\" href=\"/assets/lphant-logo.svg\">{refresh_meta}{PAGE_STYLE}{FORM_HELPERS_SCRIPT}</head>",
        escape(title)
    )
}

fn page_end(include_modal: bool) -> String {
    let modal = if include_modal {
        "<div id=\"confirm-modal\" class=\"modal-backdrop\" hidden><div class=\"modal\" role=\"dialog\" aria-modal=\"true\" aria-labelledby=\"confirm-title\"><h2 id=\"confirm-title\">Confirm action</h2><div class=\"modal-actions\"><button type=\"button\" id=\"confirm-keep\" class=\"secondary\">Keep</button><button type=\"button\" id=\"confirm-ok\" class=\"danger\">Confirm</button></div></div></div>"
    } else {
        ""
    };
    format!(
        "<div id=\"app-toast\" class=\"toast\" role=\"status\" aria-live=\"polite\" aria-atomic=\"true\"></div>{modal}{FORM_BUSY_SCRIPT}</body></html>"
    )
}

fn web_password_configured(state: &WebState) -> bool {
    state
        .password
        .as_deref()
        .is_some_and(|password| !password.is_empty())
}

fn page_shell_with_logout(
    title: &str,
    active: &str,
    refresh: Option<(u32, &str)>,
    show_logout: bool,
    content: &str,
) -> String {
    let mut links = vec![
        ("/", "Home", "home"),
        ("/search", "Search", "search"),
        ("/files", "Files", "files"),
        ("/servers", "Servers", "servers"),
        ("/config", "Config", "config"),
        ("/status", "Status", "status"),
    ];
    if show_logout {
        links.push(("/logout", "Logout", "logout"));
    }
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
    format!(
        "{}<body><header class=\"toolbar\"><a class=\"brand\" href=\"/\" aria-label=\"lphant home\">\
         <img class=\"brand-logo\" src=\"/assets/lphant-logo.svg\" alt=\"lphant\"></a>\
         <button type=\"button\" class=\"nav-toggle\" aria-controls=\"primary-nav\" aria-expanded=\"false\" aria-label=\"Open navigation\"><svg class=\"nav-toggle-icon\" viewBox=\"0 0 24 24\" aria-hidden=\"true\" focusable=\"false\"><path d=\"M4 7h16M4 12h16M4 17h16\"/></svg></button>\
         <nav id=\"primary-nav\" aria-label=\"Primary\">{nav}</nav></header>\
         <main class=\"shell\">{content}</main>{}",
        page_start(title, refresh),
        page_end(true)
    )
}

/// 1.09 `logon.asp` / 3.51 `LoginPage.asp`: sign-in form posting `Password`
/// to `/login`.
fn render_login(error: bool) -> String {
    let (message, password_attrs) = if error {
        (
            "<p id=\"login-error\" class=\"error\" role=\"alert\">Incorrect password. Try again.</p>",
            " aria-invalid=\"true\" aria-describedby=\"login-error\"",
        )
    } else {
        ("", "")
    };
    format!(
        "{}<body><main class=\"login-wrap\"><section class=\"login-card\">\
         <img class=\"login-logo\" src=\"/assets/lphant-logo.svg\" alt=\"lphant\">\
         <p class=\"lead\">Sign in to manage your downloads.</p>{message}\
         <form method=\"post\" action=\"/login\" autocomplete=\"on\">\
         <input id=\"username\" class=\"sr-only\" type=\"text\" name=\"username\" value=\"lphant\" autocomplete=\"username\" tabindex=\"-1\" aria-hidden=\"true\" readonly>\
         <div class=\"field\"><label for=\"password\">Password</label>\
         <input id=\"password\" type=\"password\" name=\"Password\" autocomplete=\"current-password\" autofocus{password_attrs}></div>\
         <button type=\"submit\">Sign in</button></form></section></main>{}",
        page_start("Login", None),
        page_end(false)
    )
}

fn control_icon(action: &str) -> &'static str {
    match action {
        "stop" | "bt-pause" => {
            r#"<svg class="control-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><rect x="6" y="6" width="12" height="12" rx="1.5"/></svg>"#
        }
        "resume" | "bt-resume" => {
            r#"<svg class="control-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M8 5.5v13l10.5-6.5z"/></svg>"#
        }
        "cancel" | "bt-remove" => {
            r#"<svg class="control-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M6 6l12 12M18 6 6 18"/></svg>"#
        }
        _ => "",
    }
}

fn control_form_with(
    action: &str,
    index: usize,
    return_to: &str,
    label: &str,
    title: &str,
    disabled: bool,
    confirm: Option<&str>,
) -> String {
    let tone = match action {
        "resume" | "bt-resume" => "success",
        "stop" | "bt-pause" => "accent",
        "cancel" | "bt-remove" => "danger",
        _ => "secondary",
    };
    let icon = control_icon(action);
    let disabled_attr = if disabled { " disabled" } else { "" };
    let confirm_attr = confirm
        .map(|message| format!(" data-confirm=\"{}\"", escape(message)))
        .unwrap_or_default();
    let button = if icon.is_empty() {
        format!("<button type=\"submit\" class=\"{tone}\"{disabled_attr}>{label}</button>")
    } else {
        format!(
            "<button type=\"submit\" class=\"icon-button {tone}\" aria-label=\"{label}\" title=\"{}\"{disabled_attr}>{icon}</button>",
            escape(title)
        )
    };
    format!(
        "<form method=\"post\" action=\"/control\" class=\"control\"{confirm_attr}>\
         <input type=\"hidden\" name=\"action\" value=\"{action}\">\
         <input type=\"hidden\" name=\"index\" value=\"{index}\">\
         <input type=\"hidden\" name=\"return_to\" value=\"{return_to}\">\
         {button}</form>"
    )
}

/// One `POST /control` icon button form (hidden structured fields).
fn control_form(action: &str, index: usize, return_to: &str, label: &str) -> String {
    control_form_with(action, index, return_to, label, label, false, None)
}

/// `Resume`/`Stop`/`Cancel` buttons for the download at `index`.
fn download_controls(
    lang: Lang,
    index: usize,
    name: &str,
    stopped: bool,
    complete: bool,
) -> String {
    let confirm = tr_fmt(lang, "Cancel download \"{name}\"?", &[("name", name)]);
    let resume_title = tr(
        lang,
        if complete {
            "Resume — completed"
        } else if stopped {
            "Resume — stopped"
        } else {
            "Resume — already active"
        },
    );
    let stop_title = tr(
        lang,
        if complete {
            "Stop — completed"
        } else if stopped {
            "Stop — already stopped"
        } else {
            "Stop — active"
        },
    );
    format!(
        "<div class=\"controls\">{} {} {}</div>",
        control_form_with(
            "resume",
            index,
            "/downloads",
            tr(lang, "Resume"),
            resume_title,
            !stopped || complete,
            None
        ),
        control_form_with(
            "stop",
            index,
            "/downloads",
            tr(lang, "Stop"),
            stop_title,
            stopped || complete,
            None
        ),
        control_form_with(
            "cancel",
            index,
            "/downloads",
            tr(lang, "Cancel"),
            tr(lang, "Cancel download"),
            false,
            Some(&confirm)
        )
    )
}

/// `Resume`/`Pause`/`Remove` buttons for torrent `id`.
fn bt_controls(lang: Lang, id: usize, name: &str, paused: bool) -> String {
    let confirm = tr_fmt(lang, "Remove torrent \"{name}\"?", &[("name", name)]);
    let resume_title = tr(
        lang,
        if paused {
            "Resume — paused"
        } else {
            "Resume — already active"
        },
    );
    let pause_title = tr(
        lang,
        if paused {
            "Pause — already paused"
        } else {
            "Pause — active"
        },
    );
    format!(
        "<div class=\"controls bt-controls\">{} {} {}</div>",
        control_form_with(
            "bt-resume",
            id,
            "/bittorrent",
            tr(lang, "Resume"),
            resume_title,
            !paused,
            None
        ),
        control_form_with(
            "bt-pause",
            id,
            "/bittorrent",
            tr(lang, "Pause"),
            pause_title,
            paused,
            None
        ),
        control_form_with(
            "bt-remove",
            id,
            "/bittorrent",
            tr(lang, "Remove"),
            tr(lang, "Remove torrent"),
            false,
            Some(&confirm)
        )
    )
}

fn render_addlink_form() -> &'static str {
    "<form id=\"add-link-form\" class=\"quick-add-link\" method=\"post\" action=\"/add-link\">\
     <label class=\"sr-only\" for=\"add-link\">eDonkey link, magnet or .torrent URL</label>\
     <input id=\"add-link\" name=\"link\" type=\"text\" placeholder=\"ed2k://... | magnet:... | https://.../file.torrent\" required>\
     <button type=\"submit\">Add</button></form>"
}

fn data_table_class(is_empty: bool, extra: &str) -> String {
    let mut classes = String::from("data-table");
    if is_empty {
        classes.push_str(" empty-table");
    }
    if !extra.is_empty() {
        classes.push(' ');
        classes.push_str(extra);
    }
    classes
}

fn table_wrap(class: &str, inner: &str) -> String {
    format!("<div class=\"table-wrap\"><table class=\"{class}\">{inner}</table></div>")
}

fn network_badge(network: Network) -> String {
    format!("<span class=\"badge\">{}</span>", escape(network.label()))
}

fn render_checking_progress(lang: Lang, progress: u64, size: u64, row_attrs: &str) -> String {
    let ratio = if size == 0 {
        0.0
    } else {
        (progress as f64 * 100.0 / size as f64).clamp(0.0, 100.0)
    };
    let label = format!("{} {ratio:.1}%", tr(lang, "Checking"));
    format!(
        "<div class=\"progress-cell\"{row_attrs}><div class=\"progress-track\" role=\"progressbar\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{ratio:.1}\" aria-valuetext=\"{label}\"><span class=\"progress-fill\" style=\"width:{ratio:.1}%\"></span></div><div class=\"progress-meta\"><span class=\"progress-percent\">{label}</span><span class=\"progress-bytes\" title=\"Verifying existing files\">Verifying existing files</span></div></div>"
    )
}

fn render_progress(progress: u64, size: u64, row_attrs: &str) -> String {
    let ratio = if size == 0 {
        100.0
    } else {
        (progress as f64 * 100.0 / size as f64).clamp(0.0, 100.0)
    };
    let label = percent(progress, size);
    let progress_label = format_size(progress);
    let size_label = format_size(size);
    format!(
        "<div class=\"progress-cell\"{row_attrs}><div class=\"progress-track\" role=\"progressbar\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{ratio:.1}\" aria-valuetext=\"{label} ({progress_label} / {size_label})\"><span class=\"progress-fill\" style=\"width:{ratio:.1}%\"></span></div><div class=\"progress-meta\"><span class=\"progress-percent\">{label}</span><span class=\"progress-bytes\" title=\"{progress} / {size} bytes\">{progress_label} / {size_label}</span></div></div>"
    )
}

fn render_bt_option(value: Option<u64>, suffix: &str) -> String {
    value
        .map(|value| format!("{value}{suffix}"))
        .unwrap_or_else(|| "—".to_string())
}

fn details_toggle(lang: Lang, detail_id: &str, name: &str) -> String {
    let label = tr_fmt(lang, "View details of {name}", &[("name", name)]);
    format!(
        "<button type=\"button\" class=\"details-toggle\" aria-expanded=\"false\" aria-controls=\"{detail_id}\" aria-label=\"{}\" title=\"{}\" data-details-toggle><svg class=\"details-info\" viewBox=\"0 0 24 24\" aria-hidden=\"true\" focusable=\"false\"><circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 11v5\"/><path d=\"M12 7.5h.01\"/></svg></button>",
        escape(&label),
        escape(tr(lang, "Details")),
        detail_id = escape(detail_id)
    )
}

fn detail_grid(items: &[(&str, String)]) -> String {
    let mut out = String::from("<dl class=\"detail-grid\">");
    for (label, value) in items {
        out.push_str(&format!(
            "<div><dt>{}</dt><dd>{}</dd></div>",
            escape(label),
            value
        ));
    }
    out.push_str("</dl>");
    out
}

fn render_download_detail(download: &DownloadRow, state: &WebState) -> String {
    let lang = state.lang();
    let complete = download.size > 0 && download.progress >= download.size;
    let status = if download.stopped {
        "<span class=\"badge neutral\">Stopped</span>".to_string()
    } else if complete {
        "<span class=\"badge ok\">Complete</span>".to_string()
    } else {
        "<span class=\"badge ok\">Active</span>".to_string()
    };
    let mut items = vec![
        ("Status", status),
        ("Network", network_badge(download.network)),
        (
            "Progress",
            format!(
                "<code title=\"{} bytes\">{} / {} bytes</code>",
                download.progress, download.progress, download.size
            ),
        ),
        (
            "Speed",
            format!(
                "<code title=\"{} bytes/s\">{}</code>",
                download.speed,
                speed_label(download.speed)
            ),
        ),
        (
            "Peers",
            escape(&tr_fmt(
                lang,
                "{downloading} downloading / {connected} connected",
                &[
                    ("downloading", &download.peers_downloading.to_string()),
                    ("connected", &download.peers_connected.to_string()),
                ],
            )),
        ),
        ("Known sources", download.known_sources.to_string()),
        (
            "Retry pending",
            if download.retry_pending { "Yes" } else { "No" }.to_string(),
        ),
    ];
    if let Some(error) = &download.error {
        items.push((
            "Error",
            format!("<span class=\"detail-error\">{}</span>", escape(error)),
        ));
    }
    let mut body = detail_grid(&items);
    if let Some(listener) = state
        .hybrid_listeners
        .iter()
        .find(|listener| listener.name == download.name)
    {
        let listener_line = match &listener.error {
            Some(error) => format!(
                "<span class=\"badge danger\">Bind error</span> <code>{}</code>",
                escape(error)
            ),
            None if !listener.address.is_empty() => format!(
                "<span class=\"badge ok\">Listening</span> <code>{}</code>",
                escape(&listener.address)
            ),
            None => "<span class=\"badge neutral\">Disabled</span>".to_string(),
        };
        body.push_str(&format!(
            "<div class=\"detail-section\"><h3>{}</h3><p>{}</p></div>",
            escape(tr(lang, "Hybrid seeding listener")),
            listener_line
        ));
    }
    body
}

fn render_upload_detail(name: &str, upload: &UploadRow) -> String {
    let items = vec![
        ("Name", escape(name)),
        ("Network", network_badge(upload.network)),
        ("Status", upload_status_label(&upload.status).to_string()),
        (
            "Uploading",
            format!(
                "<code class=\"detail-upload-speed\" title=\"{} bytes/s\">{}</code>",
                upload.speed,
                speed_label(upload.speed)
            ),
        ),
        (
            "File size",
            format!(
                "<code title=\"{} bytes\">{}</code>",
                upload.requested,
                format_size(upload.requested)
            ),
        ),
    ];
    detail_grid(&items)
}

fn render_auto_match_candidates(torrent_id: usize, state: &WebState) -> String {
    let mut body = String::from(
        "<div class=\"detail-section\" data-auto-match-panel><h3>Cross-network matches</h3>",
    );
    let auto = state
        .auto_matches
        .iter()
        .find(|row| row.torrent_id == torrent_id);
    let Some(row) = auto else {
        body.push_str(
            "<p class=\"muted\" role=\"status\">Searching matches automatically on eDonkey / Kad…</p></div>",
        );
        return body;
    };
    let lang = state.lang();
    if !row.query.is_empty() {
        body.push_str(&format!(
            "<p class=\"muted\"><span>{}</span>: <strong>{}</strong></p>",
            escape(tr(lang, "Automatic search")),
            escape(&row.query)
        ));
    }
    match row.status.as_str() {
        "pending" | "searching" => body.push_str(
            "<p class=\"muted\" role=\"status\">Buscando coincidencias automáticamente en eDonkey / Kad…</p>",
        ),
        "skipped" => body.push_str(&format!(
            "<p class=\"muted\">{}</p>",
            escape(
                row.error
                    .as_deref()
                    .map(|error| tr(lang, error))
                    .unwrap_or_else(|| tr(lang, "This torrent cannot be matched automatically."))
            )
        )),
        _ => {}
    }
    if let Some(error) = &row.error {
        let class = if row.status == "error" {
            "error"
        } else {
            "muted"
        };
        let role = if row.status == "error" {
            " role=\"alert\""
        } else {
            ""
        };
        body.push_str(&format!(
            "<p class=\"{class}\"{role}><span>{}</span>: {}</p>",
            escape(tr(lang, "Match error")),
            escape(error)
        ));
    }
    if !row.candidates.is_empty() {
        let mut items = String::new();
        for candidate in &row.candidates {
            let confidence = match candidate.confidence.as_str() {
                "High" => "<span class=\"badge ok\">High</span>",
                "Medium" => "<span class=\"badge neutral\">Medium</span>",
                _ => "",
            };
            let target = candidate
                .ed2k_link
                .as_deref()
                .map(|link| format!("<code class=\"detail-link\">{}</code>", escape(link)))
                .unwrap_or_else(|| {
                    format!(
                        "<code class=\"detail-link\">{}</code>",
                        escape(&candidate.hash)
                    )
                });
            let action = if candidate.attachable {
                format!(
                    "<form method=\"post\" action=\"/match-attach\" class=\"control\"><input type=\"hidden\" name=\"torrent_id\" value=\"{torrent_id}\"><input type=\"hidden\" name=\"index\" value=\"{}\"><input type=\"hidden\" name=\"return_to\" value=\"/\"><button type=\"submit\" class=\"secondary\">Attach</button></form>",
                    candidate.index
                )
            } else {
                format!(
                    "<span class=\"muted\">{}</span>",
                    escape(tr(
                        lang,
                        candidate.note.as_deref().unwrap_or("not attachable")
                    ))
                )
            };
            items.push_str(&format!(
                "<li class=\"detail-item match-item\"><div class=\"detail-item-head\"><strong class=\"detail-item-title match-name\">{}</strong><span class=\"detail-item-badges\"><span class=\"badge neutral\">{}</span>{}</span></div><div class=\"detail-item-meta\"><span title=\"{} bytes\">{}</span> · {}</div>{target}<div class=\"detail-item-actions\">{action}</div></li>",
                escape(&candidate.name),
                escape(tr(lang, &candidate.source)),
                confidence,
                candidate.size,
                format_size(candidate.size),
                escape(&candidate.hash)
            ));
        }
        body.push_str(&format!(
            "<ul class=\"detail-list match-list\">{items}</ul>"
        ));
    } else if row.status == "done" {
        body.push_str("<p class=\"muted\">No compatible matches.</p>");
    }
    body.push_str("</div>");
    body
}

fn render_torrent_detail(torrent: &BtRow, state: &WebState) -> String {
    let lang = state.lang();
    let mut body = detail_grid(&[
        ("State", escape(&torrent.state)),
        (
            "Info hash",
            format!("<code>{}</code>", escape(&torrent.info_hash)),
        ),
        (
            "Progress",
            format!(
                "<code title=\"{} bytes\">{} / {} bytes</code>",
                torrent.progress_bytes, torrent.progress_bytes, torrent.total_bytes
            ),
        ),
        (
            "Uploaded",
            format!(
                "<code title=\"{} bytes\">{}</code>",
                torrent.uploaded_bytes,
                format_size(torrent.uploaded_bytes)
            ),
        ),
        (
            "Speed",
            format!(
                "<code>{} down / {} up</code>",
                speed_label(torrent.download_bytes_per_sec),
                speed_label(torrent.upload_bytes_per_sec)
            ),
        ),
        (
            "Peers",
            escape(&tr_fmt(
                lang,
                "{live} live ({seeders} seeders, {connecting} connecting, {queued} queued)",
                &[
                    ("live", &torrent.live_peers.to_string()),
                    ("seeders", &torrent.seeders.to_string()),
                    ("connecting", &torrent.connecting_peers.to_string()),
                    ("queued", &torrent.queued_peers.to_string()),
                ],
            )),
        ),
        (
            "Finished",
            if torrent.finished { "Yes" } else { "No" }.to_string(),
        ),
    ]);

    if !torrent.peers.is_empty() {
        let mut items = String::new();
        for peer in &torrent.peers {
            items.push_str(&format!(
                "<li class=\"detail-item peer-item\"><div class=\"detail-item-head\"><strong class=\"detail-item-title\"><code>{}</code></strong><span class=\"detail-item-badges\"><span class=\"badge neutral\">{}</span></span></div><dl class=\"detail-grid detail-grid-compact\"><div><dt>Client</dt><dd>{}</dd></div><div><dt>Fetched</dt><dd><code title=\"{} bytes\">{}</code></dd></div><div><dt>Uploaded</dt><dd><code title=\"{} bytes\">{}</code></dd></div></dl></li>",
                escape(&peer.address),
                escape(&peer.state),
                escape(if peer.client.is_empty() { "—" } else { &peer.client }),
                peer.fetched_bytes,
                format_size(peer.fetched_bytes),
                peer.uploaded_bytes,
                format_size(peer.uploaded_bytes)
            ));
        }
        body.push_str(&format!(
            "<div class=\"detail-section\"><h3>Torrent peers</h3><ul class=\"detail-list peer-list\">{items}</ul></div>"
        ));
    }

    let mut diagnostics = String::new();
    if state.bt_probe_pending {
        diagnostics.push_str(
            "<p class=\"muted\" role=\"status\">Checking trackers…</p><script>setTimeout(function(){window.location.reload();}, 2000);</script>",
        );
    }
    if let Some(dht) = &state.bt_dht {
        if dht.enabled {
            diagnostics.push_str(&format!(
                "<p class=\"muted\">DHT <span class=\"badge ok\">Enabled</span> <code>{}</code> · ID <code>{}</code> · IPv4 {} · IPv6 {} · <span>{}</span> {}</p>",
                escape(&dht.listen_addr),
                escape(&dht.id),
                dht.ipv4_nodes,
                dht.ipv6_nodes,
                escape(tr(lang, "outstanding")),
                dht.outstanding_requests
            ));
        } else {
            diagnostics.push_str(
                "<p class=\"muted\">DHT <span class=\"badge neutral\">Disabled</span></p>",
            );
        }
    }
    if !state.bt_trackers_enabled && state.bt_dht.is_some() {
        diagnostics
            .push_str("<p class=\"muted\">Tracker announces are disabled for this session.</p>");
    }
    for listener in state
        .hybrid_listeners
        .iter()
        .filter(|listener| listener.name == torrent.name)
    {
        let line = match &listener.error {
            Some(error) => format!(
                "<span class=\"badge danger\">Bind error</span> <code>{}</code>",
                escape(error)
            ),
            None if !listener.address.is_empty() => format!(
                "<span class=\"badge ok\">Listening</span> <code>{}</code>",
                escape(&listener.address)
            ),
            None => "<span class=\"badge neutral\">Disabled</span>".to_string(),
        };
        diagnostics.push_str(&format!(
            "<p class=\"muted\"><span>{}</span>: {}</p>",
            escape(tr(lang, "Hybrid seeding listener")),
            line
        ));
    }
    let trackers: Vec<&BtTrackerRow> = state
        .bt_trackers
        .iter()
        .filter(|tracker| tracker.torrent_id == torrent.id)
        .collect();
    if trackers.is_empty() {
        if state.bt_dht.as_ref().is_some_and(|dht| dht.enabled) {
            diagnostics.push_str(
                "<p class=\"muted\">No trackers configured; peer discovery uses DHT.</p>",
            );
        } else {
            diagnostics.push_str("<p class=\"muted\">No trackers configured.</p>");
        }
    } else {
        let mut items = String::new();
        for tracker in &trackers {
            let status = match tracker.status.as_str() {
                "ok" => "<span class=\"badge ok\">OK</span>".to_string(),
                "error" => "<span class=\"badge danger\">Error</span>".to_string(),
                "configured" => "<span class=\"badge neutral\">Configured</span>".to_string(),
                other => escape(other),
            };
            let checked = tracker
                .checked_secs_ago
                .map(|secs| tr_fmt(lang, "{secs}s ago", &[("secs", &secs.to_string())]))
                .unwrap_or_else(|| tr(lang, "never").to_string());
            let error = tracker
                .error
                .as_deref()
                .map(escape)
                .unwrap_or_else(|| "—".to_string());
            items.push_str(&format!(
                "<li class=\"detail-item tracker-item\"><div class=\"detail-item-head\"><code class=\"detail-link tracker-url\">{}</code><span class=\"detail-item-badges\">{}</span></div><dl class=\"detail-grid detail-grid-compact\"><div><dt>Latency</dt><dd>{}</dd></div><div><dt>Interval</dt><dd>{}</dd></div><div><dt>Seeders</dt><dd>{}</dd></div><div><dt>Leechers</dt><dd>{}</dd></div><div><dt>Peers</dt><dd>{}</dd></div><div><dt>Last check</dt><dd>{}</dd></div><div><dt>Error</dt><dd class=\"tracker-error\">{}</dd></div></dl></li>",
                escape(&tracker.url),
                status,
                render_bt_option(tracker.latency_ms, " ms"),
                render_bt_option(tracker.interval_secs, " s"),
                render_bt_option(tracker.seeders, ""),
                render_bt_option(tracker.leechers, ""),
                render_bt_option(tracker.peers, ""),
                escape(&checked),
                error
            ));
        }
        diagnostics.push_str(&format!(
            "<ul class=\"detail-list tracker-list\">{items}</ul>"
        ));
    }
    let mut actions = format!(
        "<form method=\"post\" action=\"/bt-match\" class=\"control\"><input type=\"hidden\" name=\"id\" value=\"{}\"><button type=\"submit\" class=\"secondary\">Search matches</button></form>",
        torrent.id
    );
    if !trackers.is_empty() {
        actions.push_str(&format!(
            "<form method=\"post\" action=\"/bt-probe\" class=\"control\"><input type=\"hidden\" name=\"id\" value=\"{}\"><input type=\"hidden\" name=\"return_to\" value=\"/\"><button type=\"submit\" class=\"secondary\">Check trackers</button></form>",
            torrent.id
        ));
    }
    body.push_str(&format!(
        "<div class=\"detail-section\"><h3>BitTorrent diagnostics</h3>{diagnostics}<div class=\"detail-actions\">{actions}</div></div>"
    ));
    body.push_str(&render_auto_match_candidates(torrent.id, state));
    body
}

fn render_home(state: &WebState) -> String {
    let controls = state.control_enabled();
    let lang = state.lang();
    let download_colspan = if controls { 8 } else { 7 };
    let mut downloads = String::new();
    for (index, download) in state.downloads.iter().enumerate() {
        let complete = download.size > 0 && download.progress >= download.size;
        let actions = if controls {
            format!(
                "<td class=\"cell-controls\">{}</td>",
                download_controls(lang, index, &download.name, download.stopped, complete)
            )
        } else {
            String::new()
        };
        let row_attrs = format!(
            " data-download-index=\"{index}\" data-download-name=\"{}\"",
            escape(&download.name)
        );
        let detail_id = format!("download-detail-{index}");
        let peers_title = tr_fmt(
            lang,
            "{downloading} downloading / {connected} connected",
            &[
                ("downloading", &download.peers_downloading.to_string()),
                ("connected", &download.peers_connected.to_string()),
            ],
        );
        downloads.push_str(&format!(
            "<tr><td class=\"details-cell\">{}</td><td class=\"cell-name\" data-label=\"Name\">{}</td><td class=\"cell-network\" data-label=\"Network\">{}</td><td class=\"cell-size num\" data-label=\"Size\" title=\"{} bytes\">{}</td><td class=\"cell-progress\" data-label=\"Progress\">{}</td><td class=\"cell-speed num download-speed\" data-label=\"Speed\" title=\"{} bytes/s\">{}</td><td class=\"cell-peers num\" data-label=\"Peers\"><span class=\"peer-count\" title=\"{}\">{}/{}</span></td>{actions}</tr>",
            details_toggle(lang, &detail_id, &download.name),
            escape(&download.name),
            network_badge(download.network),
            download.size,
            format_size(download.size),
            render_progress(download.progress, download.size, &row_attrs),
            download.speed,
            speed_label(download.speed),
            escape(&peers_title),
            download.peers_downloading,
            download.peers_connected
        ));
        downloads.push_str(&format!(
            "<tr class=\"detail-row\" id=\"{detail_id}\" hidden><td colspan=\"{download_colspan}\"><div class=\"detail-panel\">{}</div></td></tr>",
            render_download_detail(download, state)
        ));
    }
    for torrent in &state.bittorrent {
        let paused = torrent.state == "paused";
        let actions = if controls {
            format!(
                "<td class=\"cell-controls\">{}</td>",
                bt_controls(lang, torrent.id, &torrent.name, paused)
            )
        } else {
            String::new()
        };
        let row_attrs = format!(
            " data-torrent-index=\"{}\" data-torrent-name=\"{}\"",
            torrent.id,
            escape(&torrent.name)
        );
        let checking = torrent.state == "initializing";
        let speed_title = if checking {
            "Verifying existing files".to_string()
        } else {
            format!("{} bytes/s", torrent.download_bytes_per_sec)
        };
        let speed_text = if checking {
            "Checking…".to_string()
        } else {
            speed_label(torrent.download_bytes_per_sec)
        };
        let progress_html = if checking {
            render_checking_progress(
                lang,
                torrent.progress_bytes,
                torrent.total_bytes,
                &row_attrs,
            )
        } else {
            render_progress(torrent.progress_bytes, torrent.total_bytes, &row_attrs)
        };
        let detail_id = format!("torrent-detail-{}", torrent.id);
        let peers_title = tr_fmt(
            lang,
            "{live} live peers ({seeders} seeders, {connecting} connecting, {queued} queued)",
            &[
                ("live", &torrent.live_peers.to_string()),
                ("seeders", &torrent.seeders.to_string()),
                ("connecting", &torrent.connecting_peers.to_string()),
                ("queued", &torrent.queued_peers.to_string()),
            ],
        );
        downloads.push_str(&format!(
            "<tr><td class=\"details-cell\">{}</td><td class=\"cell-name\" data-label=\"Name\">{}</td><td class=\"cell-network\" data-label=\"Network\">{}</td><td class=\"cell-size num\" data-label=\"Size\" title=\"{} bytes\">{}</td><td class=\"cell-progress\" data-label=\"Progress\">{}</td><td class=\"cell-speed num download-speed\" data-label=\"Speed\" title=\"{}\">{}</td><td class=\"cell-peers num\" data-label=\"Peers\"><span class=\"peer-count\" title=\"{}\">{}</span></td>{actions}</tr>",
            details_toggle(lang, &detail_id, &torrent.name),
            escape(&torrent.name),
            network_badge(Network::Torrent),
            torrent.total_bytes,
            format_size(torrent.total_bytes),
            progress_html,
            escape(&speed_title),
            escape(&speed_text),
            escape(&peers_title),
            torrent.live_peers
        ));
        downloads.push_str(&format!(
            "<tr class=\"detail-row\" id=\"{detail_id}\" hidden><td colspan=\"{download_colspan}\"><div class=\"detail-panel\">{}</div></td></tr>",
            render_torrent_detail(torrent, state)
        ));
    }
    let downloads_empty = downloads.is_empty();
    if downloads_empty {
        downloads.push_str(&format!(
            "<tr><td class=\"empty\" colspan=\"{download_colspan}\">Empty — add an eDonkey link or a torrent above.</td></tr>"
        ));
    }
    let downloads_class = data_table_class(downloads_empty, "downloads-table");
    let download_header = if controls {
        "<tr><th class=\"details-cell\">Info</th><th>Name</th><th>Network</th><th class=\"num\">Size</th><th>Progress</th><th class=\"num\">Speed</th><th class=\"num\">Peers</th><th>Controls</th></tr>"
    } else {
        "<tr><th class=\"details-cell\">Info</th><th>Name</th><th>Network</th><th class=\"num\">Size</th><th>Progress</th><th class=\"num\">Speed</th><th class=\"num\">Peers</th></tr>"
    };
    let downloads_colgroup = if controls {
        "<colgroup><col class=\"col-info\"><col class=\"col-name\"><col class=\"col-network\"><col class=\"col-size\"><col class=\"col-progress\"><col class=\"col-speed\"><col class=\"col-peers\"><col class=\"col-controls\"></colgroup>"
    } else {
        "<colgroup><col class=\"col-info\"><col class=\"col-name\"><col class=\"col-network\"><col class=\"col-size\"><col class=\"col-progress\"><col class=\"col-speed\"><col class=\"col-peers\"></colgroup>"
    };
    let downloads_table = table_wrap(
        &downloads_class,
        &format!("{downloads_colgroup}<thead>{download_header}</thead><tbody>{downloads}</tbody>"),
    );

    let mut uploads = String::new();
    let mut upload_index = 0usize;
    for upload in &state.uploads {
        let detail_id = format!("upload-detail-{upload_index}");
        let detail = render_upload_detail(&upload.peer_name, upload);
        let upload_name = escape(&upload.peer_name);
        uploads.push_str(&format!(
            "<tr data-upload-index=\"{upload_index}\" data-upload-name=\"{upload_name}\"><td class=\"details-cell\">{}</td><td class=\"cell-name\" data-label=\"Peer / Torrent\">{}</td><td class=\"cell-network\" data-label=\"Network\">{}</td><td class=\"cell-meta num upload-speed\" data-label=\"Uploading\" title=\"{} bytes/s\">{}</td><td class=\"cell-meta num\" data-label=\"File size\" title=\"{} bytes\">{}</td><td class=\"cell-meta\" data-label=\"Status\">{}</td></tr>",
            details_toggle(lang, &detail_id, &upload.peer_name),
            upload_name,
            network_badge(upload.network),
            upload.speed,
            speed_label(upload.speed),
            upload.requested,
            format_size(upload.requested),
            upload_status_label(&upload.status)
        ));
        uploads.push_str(&format!(
            "<tr class=\"detail-row\" id=\"{detail_id}\" hidden><td colspan=\"6\"><div class=\"detail-panel\">{detail}</div></td></tr>"
        ));
        upload_index += 1;
    }
    for torrent in &state.bittorrent {
        let detail_id = format!("upload-detail-{upload_index}");
        let upload = UploadRow {
            peer_name: torrent.name.clone(),
            requested: torrent.total_bytes,
            granted: torrent.uploaded_bytes,
            speed: torrent.upload_bytes_per_sec,
            status: torrent_upload_status(torrent).to_string(),
            network: Network::Torrent,
        };
        let detail = render_upload_detail(&torrent.name, &upload);
        let upload_name = escape(&torrent.name);
        uploads.push_str(&format!(
            "<tr data-torrent-upload-id=\"{}\" data-upload-name=\"{upload_name}\"><td class=\"details-cell\">{}</td><td class=\"cell-name\" data-label=\"Peer / Torrent\">{}</td><td class=\"cell-network\" data-label=\"Network\">{}</td><td class=\"cell-meta num upload-speed\" data-label=\"Uploading\" title=\"{} bytes/s\">{}</td><td class=\"cell-meta num\" data-label=\"File size\" title=\"{} bytes\">{}</td><td class=\"cell-meta\" data-label=\"Status\">{}</td></tr>",
            torrent.id,
            details_toggle(lang, &detail_id, &torrent.name),
            upload_name,
            network_badge(Network::Torrent),
            torrent.upload_bytes_per_sec,
            speed_label(torrent.upload_bytes_per_sec),
            torrent.total_bytes,
            format_size(torrent.total_bytes),
            torrent_upload_status(torrent)
        ));
        uploads.push_str(&format!(
            "<tr class=\"detail-row\" id=\"{detail_id}\" hidden><td colspan=\"6\"><div class=\"detail-panel\">{detail}</div></td></tr>"
        ));
        upload_index += 1;
    }
    let uploads_empty = uploads.is_empty();
    if uploads_empty {
        uploads.push_str("<tr><td class=\"empty\" colspan=\"6\">Empty — uploads appear here when peers request shared files.</td></tr>");
    }
    let uploads_class = data_table_class(uploads_empty, "uploads-table");
    let uploads_table = table_wrap(
        &uploads_class,
        &format!(
            "<thead><tr><th class=\"details-cell\">Info</th><th>Peer / Torrent</th><th>Network</th><th class=\"num\" title=\"Current upload speed\">Uploading</th><th class=\"num\" title=\"Requested file size\">File size</th><th title=\"Upload status\">Status</th></tr></thead><tbody>{uploads}</tbody>"
        ),
    );

    let forms = format!(
        "<div class=\"quick-add\">{}{}</div>",
        render_addlink_form(),
        render_torrent_upload_form()
    );
    let auto_signature = state
        .auto_matches
        .iter()
        .map(|row| format!("{}:{}:{}", row.torrent_id, row.status, row.candidates.len()))
        .collect::<Vec<_>>()
        .join(",");
    let content = format!(
        "<div class=\"home-simple\" data-auto-match-signature=\"{}\"><h1>Home</h1>{forms}\
         <section class=\"card\"><h2>Downloads</h2>{downloads_table}</section>\
         <section class=\"card\"><h2>Uploads</h2>{uploads_table}</section></div>{HOME_SCRIPT}",
        escape(&auto_signature)
    );
    page_shell_with_logout(
        "Home",
        "Home",
        None,
        web_password_configured(state),
        &content,
    )
}

const HOME_SCRIPT: &str = r#"<script>
(function () {
  var addlinkForm = document.getElementById('add-link-form');
  if (addlinkForm) {
    window.enhanceForm(addlinkForm, {
      endpoint: '/add-link',
      input: addlinkForm.querySelector('input[name="link"]'),
      requireInput: true,
      saving: window.tr('Sending…'),
      invalidMessage: window.tr('Use an ed2k:// link, a magnet: link or an http(s):// .torrent URL.'),
      successMessage: window.tr('Added'),
      successUrl: '/'
    });
  }
  var torrentUploadForm = document.getElementById('bt-upload-form');
  if (torrentUploadForm) {
    window.enhanceForm(torrentUploadForm, {
      endpoint: '/bt-upload',
      saving: window.tr('Sending…'),
      invalidMessage: window.tr('Choose a valid .torrent file.'),
      successMessage: window.tr('Added'),
      successUrl: '/',
      contentType: 'application/octet-stream',
      body: function (form) {
        var input = form.querySelector('input[type="file"]');
        var file = input && input.files ? input.files[0] : null;
        if (!file) throw new Error(window.tr('Choose a .torrent file'));
        return file;
      }
    });
  }

  var detailButtons = Array.prototype.slice.call(
    document.querySelectorAll('[data-details-toggle]')
  );
  function setDetailOpen(button, open, scroll) {
    var target = document.getElementById(button.getAttribute('aria-controls'));
    if (!target) return;
    button.setAttribute('aria-expanded', open ? 'true' : 'false');
    target.hidden = !open;
    if (open && scroll) {
      var reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      var behavior = reduced ? 'auto' : 'smooth';
      var reveal = function () {
        target.scrollIntoView({ behavior: behavior, block: 'nearest' });
      };
      if (window.requestAnimationFrame) window.requestAnimationFrame(reveal);
      else reveal();
    }
  }
  function closeAllDetails(except) {
    detailButtons.forEach(function (button) {
      if (button !== except && button.getAttribute('aria-expanded') === 'true') {
        setDetailOpen(button, false, false);
      }
    });
  }
  detailButtons.forEach(function (button) {
    button.addEventListener('click', function () {
      var open = button.getAttribute('aria-expanded') !== 'true';
      closeAllDetails(button);
      setDetailOpen(button, open, open);
      try {
        if (open) sessionStorage.setItem('lphant-open-detail', button.getAttribute('aria-controls'));
        else sessionStorage.removeItem('lphant-open-detail');
      } catch (error) {}
    });
  });
  document.addEventListener('keydown', function (event) {
    if (event.key !== 'Escape') return;
    closeAllDetails(null);
    try { sessionStorage.removeItem('lphant-open-detail'); } catch (error) {}
  });
  try {
    var savedDetail = sessionStorage.getItem('lphant-open-detail');
    if (savedDetail) {
      var savedButton = detailButtons.find(function (button) {
        return button.getAttribute('aria-controls') === savedDetail;
      });
      if (savedButton) setDetailOpen(savedButton, true);
      else sessionStorage.removeItem('lphant-open-detail');
    }
  } catch (error) {}

  function formatSize(bytes) {
    var value = Number(bytes) || 0;
    if (value < 1024) return value + ' B';
    var units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'];
    var unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value = value / 1024;
      unit += 1;
    }
    return value.toFixed(2) + ' ' + units[unit];
  }
  function formatSpeed(bytes) {
    return formatSize(bytes) + '/s';
  }
  function updateUploadSpeed(row, bytesPerSec) {
    var speed = Number(bytesPerSec) || 0;
    var cell = row.querySelector('.upload-speed');
    if (cell) {
      cell.textContent = formatSpeed(speed);
      cell.title = speed + ' bytes/s';
    }
    var toggle = row.querySelector('[data-details-toggle]');
    var detailId = toggle ? toggle.getAttribute('aria-controls') : null;
    var detailRow = detailId ? document.getElementById(detailId) : null;
    var detailSpeed = detailRow ? detailRow.querySelector('.detail-upload-speed') : null;
    if (detailSpeed) {
      detailSpeed.textContent = formatSpeed(speed);
      detailSpeed.title = speed + ' bytes/s';
    }
  }
  function updateProgress(marker, progress, size, checking) {
    progress = Number(progress) || 0;
    size = Number(size) || 0;
    var ratio = size === 0 ? 100 : Math.max(0, Math.min(100, progress * 100 / size));
    var pct = size === 0 ? '100%' : (progress * 100 / size).toFixed(1) + '%';
    var progressLabel = formatSize(progress);
    var sizeLabel = formatSize(size);
    var track = marker.querySelector('.progress-track');
    if (track) {
      track.setAttribute('aria-valuenow', ratio.toFixed(1));
      track.setAttribute('aria-valuetext', checking ? window.tr('Checking') + ' ' + pct : pct + ' (' + progressLabel + ' / ' + sizeLabel + ')');
    }
    var fill = marker.querySelector('.progress-fill');
    if (fill) fill.style.width = ratio.toFixed(1) + '%';
    var percent = marker.querySelector('.progress-percent');
    if (percent) percent.textContent = checking ? window.tr('Checking') + ' ' + pct : pct;
    var bytes = marker.querySelector('.progress-bytes');
    if (bytes) {
      if (checking) {
        bytes.textContent = window.tr('Verifying existing files');
        bytes.title = window.tr('Verifying existing files');
      } else {
        bytes.textContent = progressLabel + ' / ' + sizeLabel;
        bytes.title = progress + ' / ' + size + ' ' + window.tr('bytes');
      }
    }
  }
  var lastStatus = null;
  function refreshStatus(status) {
    if (!status) return;
    lastStatus = status;
    if (document.hidden) return;
    {
      var homeRoot = document.querySelector('[data-auto-match-signature]');
      if (homeRoot) {
        var autoMatches = (status && status.auto_matches) || [];
        var nextSignature = autoMatches.map(function (row) {
          var count = (row && row.candidates) ? row.candidates.length : 0;
          return row.torrent_id + ':' + row.status + ':' + count;
        }).join(',');
        if (nextSignature !== homeRoot.getAttribute('data-auto-match-signature')) {
          window.location.reload();
          return;
        }
      }
      var markers = Array.prototype.slice.call(
        document.querySelectorAll('[data-download-index]')
      );
      var downloads = (status && status.downloads) || [];
      if (markers.length !== downloads.length) {
        window.location.reload();
        return;
      }
      for (var i = 0; i < markers.length; i++) {
        var item = downloads[i];
        if (!item || item.name !== markers[i].getAttribute('data-download-name')) {
          window.location.reload();
          return;
        }
      }
      for (var i = 0; i < markers.length; i++) {
        var marker = markers[i];
        var download = downloads[i];
        updateProgress(marker, download.progress, download.size);
        var row = marker.closest('tr');
        if (!row) continue;
        var speedCell = row.querySelector('.download-speed');
        if (speedCell) {
          var speed = Number(download.speed) || 0;
          speedCell.textContent = formatSpeed(speed);
          speedCell.title = speed + ' bytes/s';
        }
        var peer = row.querySelector('.peer-count');
        if (peer) {
          var downloading = Number(download.peers_downloading) || 0;
          var connected = Number(download.peers_connected) || 0;
          peer.textContent = downloading + '/' + connected;
          peer.title = downloading + ' ' + window.tr('downloading') + ' / ' + connected + ' ' + window.tr('connected');
        }
        var complete = Number(download.size) > 0 && Number(download.progress) >= Number(download.size);
        var resumeInput = row.querySelector('input[name="action"][value="resume"]');
        var stopInput = row.querySelector('input[name="action"][value="stop"]');
        var resume = resumeInput ? resumeInput.closest('form').querySelector('button') : null;
        var stop = stopInput ? stopInput.closest('form').querySelector('button') : null;
        if (resume) resume.disabled = !download.stopped || complete;
        if (stop) stop.disabled = download.stopped || complete;
      }
      var torrentMarkers = Array.prototype.slice.call(
        document.querySelectorAll('[data-torrent-index]')
      );
      var torrents = (status && status.bittorrent) || [];
      if (torrentMarkers.length === torrents.length) {
        for (var j = 0; j < torrentMarkers.length; j++) {
          var tmarker = torrentMarkers[j];
          var torrent = torrents[j];
          if (!torrent || torrent.name !== tmarker.getAttribute('data-torrent-name')) continue;
          updateProgress(tmarker, torrent.progress_bytes, torrent.total_bytes, torrent.state === 'initializing');
          var trow = tmarker.closest('tr');
          var tSpeed = trow ? trow.querySelector('.download-speed') : null;
          if (tSpeed) {
            var tSpeedValue = Number(torrent.download_bytes_per_sec) || 0;
            if (torrent.state === 'initializing') {
              tSpeed.textContent = window.tr('Checking…');
              tSpeed.title = window.tr('Verifying existing files');
            } else {
              tSpeed.textContent = formatSpeed(tSpeedValue);
              tSpeed.title = tSpeedValue + ' bytes/s';
            }
          }
        }
      }
      var uploadRows = Array.prototype.slice.call(
        document.querySelectorAll('[data-upload-index]')
      );
      var uploads = (status && status.uploads) || [];
      for (var u = 0; u < uploadRows.length && u < uploads.length; u++) {
        var uploadRow = uploadRows[u];
        var uploadItem = uploads[u];
        if (!uploadItem || uploadItem.peer_name !== uploadRow.getAttribute('data-upload-name')) continue;
        updateUploadSpeed(uploadRow, uploadItem.speed);
      }
      var torrentUploadRows = Array.prototype.slice.call(
        document.querySelectorAll('[data-torrent-upload-id]')
      );
      var torrentUploads = (status && status.bittorrent) || [];
      for (var ut = 0; ut < torrentUploadRows.length; ut++) {
        var tUploadRow = torrentUploadRows[ut];
        var tUploadId = Number(tUploadRow.getAttribute('data-torrent-upload-id'));
        var tUploadItem = null;
        for (var ti = 0; ti < torrentUploads.length; ti++) {
          if (torrentUploads[ti] && Number(torrentUploads[ti].id) === tUploadId) {
            tUploadItem = torrentUploads[ti];
            break;
          }
        }
        if (!tUploadItem) continue;
        updateUploadSpeed(tUploadRow, tUploadItem.upload_bytes_per_sec);
      }
    }
  }
  var statusSource = null;
  function connectStatusEvents() {
    if (!window.EventSource) return;
    if (statusSource) statusSource.close();
    statusSource = new EventSource('/api/v1/events');
    statusSource.addEventListener('status', function (event) {
      try {
        refreshStatus(JSON.parse(event.data));
      } catch (error) {}
    });
  }
  connectStatusEvents();
  document.addEventListener('visibilitychange', function () {
    if (document.hidden) return;
    if (statusSource && statusSource.readyState === 2) connectStatusEvents();
    if (lastStatus) refreshStatus(lastStatus);
  });
})();
</script>"#;

fn sort_direction_icon(dir: SortDir) -> &'static str {
    match dir {
        SortDir::Asc => {
            r#"<svg class="sort-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M12 19V5"/><path d="m6 11 6-6 6 6"/></svg>"#
        }
        SortDir::Desc => {
            r#"<svg class="sort-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M12 5v14"/><path d="m6 13 6 6 6-6"/></svg>"#
        }
    }
}

fn render_search_sort_controls(order: SearchOrder) -> String {
    let options = [
        (SearchSort::Size, SortDir::Asc, "Size", "Size ascending"),
        (SearchSort::Size, SortDir::Desc, "Size", "Size descending"),
        (
            SearchSort::Availability,
            SortDir::Asc,
            "Availability",
            "Availability ascending",
        ),
        (
            SearchSort::Availability,
            SortDir::Desc,
            "Availability",
            "Availability descending",
        ),
    ];
    let links = options
        .iter()
        .map(|&(sort, dir, label, accessible)| {
            let active = if order.sort == Some(sort) && order.dir == dir {
                " active"
            } else {
                ""
            };
            let href = escape(
                &SearchOrder {
                    sort: Some(sort),
                    dir,
                    page: 1,
                    per_page: order.per_page,
                }
                .query_string(),
            );
            let icon = sort_direction_icon(dir);
            format!(
                "<a href=\"/search{href}\" class=\"filter{active}\" aria-label=\"{accessible}\" title=\"{accessible}\"><span>{label}</span>{icon}</a>"
            )
        })
        .collect::<String>();
    format!("<nav class=\"filters\" aria-label=\"Sort search results\">{links}</nav>")
}
fn render_search_page_size_control(order: SearchOrder) -> String {
    let options = SEARCH_PER_PAGE_OPTIONS
        .iter()
        .map(|&per_page| {
            let selected = if per_page == order.per_page {
                " selected"
            } else {
                ""
            };
            format!("<option value=\"{per_page}\"{selected}>{per_page}</option>")
        })
        .collect::<String>();
    let mut hidden = String::new();
    if let Some(sort) = order.sort {
        hidden.push_str(&format!(
            "<input type=\"hidden\" name=\"sort\" value=\"{}\"><input type=\"hidden\" name=\"dir\" value=\"{}\">",
            sort.key(),
            order.dir.key()
        ));
    }
    format!(
        "<form method=\"get\" action=\"/search\" class=\"per-page-form\">\
         <div class=\"field\"><label for=\"search-per-page\">Results per page</label>\
         <select id=\"search-per-page\" name=\"per_page\">{options}</select></div>{hidden}</form>"
    )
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
    let lang = state.lang();
    if let Some(error) = &state.ed2k_search_error {
        let escaped = escape(error);
        out.push_str(&format!(
            "<p class=\"error\" role=\"alert\">{}</p>",
            tr_fmt(
                lang,
                "eDonkey search error: {error}",
                &[("error", &escaped)]
            )
        ));
    }
    if let Some(error) = &state.kad_search_error {
        let escaped = escape(error);
        out.push_str(&format!(
            "<p class=\"error\" role=\"alert\">{}</p>",
            tr_fmt(lang, "Kad search error: {error}", &[("error", &escaped)])
        ));
    }
    out
}

fn format_size(size: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    if size < 1024 {
        return format!("{size} B");
    }
    let mut value = size as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.2} {}", UNITS[unit])
}

enum SearchPageItem {
    Page(usize),
    Ellipsis,
}

fn search_page_items(current: usize, total_pages: usize) -> Vec<SearchPageItem> {
    if total_pages <= 7 {
        return (1..=total_pages).map(SearchPageItem::Page).collect();
    }
    let mut pages = vec![1, 2, total_pages.saturating_sub(1), total_pages];
    for page in current.saturating_sub(1)..=(current + 1).min(total_pages) {
        if page >= 1 {
            pages.push(page);
        }
    }
    pages.sort_unstable();
    pages.dedup();
    let mut items = Vec::new();
    let mut previous = None;
    for page in pages {
        if let Some(previous) = previous {
            if page > previous + 1 {
                items.push(SearchPageItem::Ellipsis);
            }
        }
        items.push(SearchPageItem::Page(page));
        previous = Some(page);
    }
    items
}

fn render_search_pagination(
    lang: Lang,
    total: usize,
    order: SearchOrder,
    start: usize,
    end: usize,
) -> String {
    let total_pages = total.div_ceil(order.per_page).max(1);
    let summary = format!(
        "<p class=\"pagination-summary\">{}</p>",
        escape(&tr_fmt(
            lang,
            "Showing {start}–{end} of {total}",
            &[
                ("start", &(start + 1).to_string()),
                ("end", &end.to_string()),
                ("total", &total.to_string()),
            ]
        ))
    );
    if total_pages <= 1 {
        return format!("<div class=\"pagination\">{summary}</div>");
    }
    let page_href = |page: usize| escape(&SearchOrder { page, ..order }.query_string());
    let mut controls = String::new();
    if order.page > 1 {
        controls.push_str(&format!(
            "<a class=\"pagination-link\" href=\"/search{}\" rel=\"prev\">Prev</a>",
            page_href(order.page - 1)
        ));
    } else {
        controls.push_str(
            "<span class=\"pagination-link disabled\" aria-disabled=\"true\">Prev</span>",
        );
    }
    for item in search_page_items(order.page, total_pages) {
        match item {
            SearchPageItem::Page(page) if page == order.page => {
                controls.push_str(&format!(
                    "<span class=\"pagination-link active\" aria-current=\"page\">{page}</span>"
                ));
            }
            SearchPageItem::Page(page) => {
                controls.push_str(&format!(
                    "<a class=\"pagination-link\" href=\"/search{}\">{page}</a>",
                    page_href(page)
                ));
            }
            SearchPageItem::Ellipsis => {
                controls.push_str("<span class=\"pagination-ellipsis\">…</span>");
            }
        }
    }
    if order.page < total_pages {
        controls.push_str(&format!(
            "<a class=\"pagination-link\" href=\"/search{}\" rel=\"next\">Next</a>",
            page_href(order.page + 1)
        ));
    } else {
        controls.push_str(
            "<span class=\"pagination-link disabled\" aria-disabled=\"true\">Next</span>",
        );
    }
    format!(
        "<div class=\"pagination\">{summary}\
         <nav class=\"pagination-controls\" aria-label=\"Search result pages\">{controls}</nav></div>"
    )
}

fn render_matches(state: &WebState) -> String {
    if state.match_query.is_empty()
        && state.match_candidates.is_empty()
        && state.match_error.is_none()
    {
        return String::new();
    }
    let mut body = String::from(
        "<p class=\"muted\">Candidates require exact size and a normalized-name match. Nothing is attached until you choose Attach.</p>",
    );
    if state.match_pending {
        body.push_str("<p class=\"muted\" role=\"status\">Matching…</p><script>setTimeout(function(){window.location.reload();}, 2000);</script>");
    }
    let lang = state.lang();
    if !state.match_query.is_empty() {
        body.push_str(&format!(
            "<p class=\"muted\"><span>{}</span>: <strong>{}</strong></p>",
            escape(tr(lang, "Last match query")),
            escape(&state.match_query)
        ));
    }
    if let Some(error) = &state.match_error {
        let escaped = escape(error);
        body.push_str(&format!(
            "<p class=\"error\" role=\"alert\">{}</p>",
            tr_fmt(lang, "Match error: {error}", &[("error", &escaped)])
        ));
    }
    if state.match_candidates.is_empty() {
        body.push_str("<p class=\"muted\">No compatible candidates.</p>");
    } else {
        let mut rows = String::new();
        for candidate in &state.match_candidates {
            let action = if candidate.attachable {
                format!(
                    "<form method=\"post\" action=\"/match-attach\" class=\"control\"><input type=\"hidden\" name=\"index\" value=\"{}\"><button type=\"submit\" class=\"secondary\">Attach</button></form>",
                    candidate.index
                )
            } else {
                format!(
                    "<span class=\"muted\">{}</span>",
                    escape(candidate.note.as_deref().unwrap_or("not attachable"))
                )
            };
            let ed2k = candidate
                .ed2k_link
                .as_deref()
                .map(|link| format!("<div class=\"muted\"><code>{}</code></div>", escape(link)))
                .unwrap_or_default();
            let confidence = match candidate.confidence.as_str() {
                "High" => "<span class=\"badge ok\">High</span>".to_string(),
                "Medium" => "<span class=\"badge neutral\">Medium</span>".to_string(),
                other => escape(other),
            };
            rows.push_str(&format!(
                "<tr><td>{}</td><td class=\"match-name\">{}</td><td class=\"num\" title=\"{} bytes\">{}</td><td>{}</td><td>{}</td><td><code>{}</code>{}</td><td>{}</td></tr>",
                escape(&candidate.source),
                escape(&candidate.name),
                candidate.size,
                format_size(candidate.size),
                confidence,
                if candidate.attachable { "yes" } else { "no" },
                escape(&candidate.hash),
                ed2k,
                action
            ));
        }
        body.push_str(&table_wrap(
            "data-table match-table",
            &format!(
                "<thead><tr><th>Source</th><th>Name</th><th class=\"num\">Size</th><th>Confidence</th><th>Attachable</th><th>Hash / eDonkey link</th><th>Action</th></tr></thead><tbody>{rows}</tbody>"
            ),
        ));
    }
    format!("<section class=\"card\"><h2>Cross-network matches</h2>{body}</section>")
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
            return "<p class=\"muted\">No results.</p><p class=\"muted\">Try a different file name or check that eDonkey/Kad are connected.</p>".to_string();
        }
        return String::new();
    }
    let total = ordered.len();
    let total_pages = total.div_ceil(order.per_page).max(1);
    let page = order.page.clamp(1, total_pages);
    let start = (page - 1) * order.per_page;
    let end = (start + order.per_page).min(total);
    let mut rows = String::new();
    for (network, index, row) in ordered.into_iter().skip(start).take(order.per_page) {
        let (sources_class, sources) = if network == Network::Ed2k {
            ("num", row.sources.to_string())
        } else {
            ("num", "—".to_string())
        };
        rows.push_str(&format!(
            "<tr><td class=\"search-name\">{}</td><td class=\"search-network\">{}</td><td class=\"num\" title=\"{} bytes\">{}</td><td class=\"{sources_class}\">{sources}</td><td class=\"search-hash\">{}</td><td class=\"search-actions\"><form method=\"post\" action=\"/search-download\" class=\"control\"><input type=\"hidden\" name=\"engine\" value=\"{engine}\"><input type=\"hidden\" name=\"index\" value=\"{index}\"><button type=\"submit\" class=\"secondary\">Download</button></form><form method=\"post\" action=\"/search-match\" class=\"control\"><input type=\"hidden\" name=\"engine\" value=\"{engine}\"><input type=\"hidden\" name=\"index\" value=\"{index}\"><button type=\"submit\" class=\"secondary\">Find torrent</button></form></td></tr>",
            escape(&row.name),
            network_badge(network),
            row.size,
            format_size(row.size),
            escape(&row.hash),
            engine = network.key()
        ));
    }
    let pagination = render_search_pagination(
        state.lang(),
        total,
        SearchOrder { page, ..order },
        start,
        end,
    );
    let results_table = table_wrap(
        "data-table",
        &format!(
            "<thead><tr><th>Name</th><th>Network</th><th class=\"num\">Size</th><th class=\"num\">Sources</th><th>Hash</th><th>Action</th></tr></thead><tbody>{rows}</tbody>"
        ),
    );
    format!("{results_table}{pagination}")
}

fn render_search(state: &WebState, order: SearchOrder) -> String {
    let refresh_url = format!("/search{}", order.query_string());
    let refresh = state.search_pending.then_some((2, refresh_url.as_str()));
    let kad_note = if state.kad.is_none() {
        format!(
            "<p class=\"muted\">{}</p>",
            tr_fmt(
                state.lang(),
                "Kad is disabled. Start lphant-engine with {flag} to use Kad search; eDonkey search still runs.",
                &[("flag", "<code>--kad-port</code>")]
            )
        )
    } else {
        String::new()
    };
    let sort_controls = render_search_sort_controls(order);
    let page_size_control = render_search_page_size_control(order);
    let feedback = render_search_feedback(state);
    let results = render_search_results(state, order);
    let has_results = !state.ed2k_search_results.is_empty() || !state.kad_search_results.is_empty();
    let download_all = if has_results {
        "<form method=\"post\" action=\"/search-download-all\" class=\"control search-download-all\"><button type=\"submit\" class=\"secondary\">Download all</button></form>"
    } else {
        ""
    };
    let results_block = if feedback.is_empty() && results.is_empty() {
        String::new()
    } else {
        format!("<div class=\"search-results\">{feedback}{download_all}{results}</div>")
    };
    let matches = render_matches(state);
    let query = search_query(state);
    let content = format!(
        "<h1>Search</h1><div class=\"search-controls\">{sort_controls}{page_size_control}</div>\
         <section class=\"card\"><h2>Search eDonkey + Kad</h2>\
         {kad_note}\
         <form method=\"post\" action=\"/search\">\
         <div class=\"field\"><label for=\"search-query\">File name or keyword</label>\
         <input id=\"search-query\" name=\"query\" type=\"text\" value=\"{}\" required></div>\
         <button type=\"submit\">Search</button></form>\
         {results_block}</section>{matches}{SEARCH_SCRIPT}",
        escape(query)
    );
    page_shell_with_logout(
        "Search",
        "Search",
        refresh,
        web_password_configured(state),
        &content,
    )
}

const SEARCH_SCRIPT: &str = r#"<script>
(function () {
  var perPage = document.getElementById('search-per-page');
  if (perPage) {
    perPage.addEventListener('change', function () {
      if (perPage.form) perPage.form.submit();
    });
  }
  document.querySelectorAll('form[action="/search-download"]').forEach(function (form) {
    window.enhanceForm(form, {
      endpoint: '/search-download',
      saving: window.tr('Downloading…'),
      successMessage: window.tr('Added'),
      flash: false,
      reenableOnSuccess: true
    });
  });
  document.querySelectorAll('form[action="/search-download-all"]').forEach(function (form) {
    window.enhanceForm(form, {
      endpoint: '/search-download-all',
      saving: window.tr('Downloading…'),
      successMessage: window.tr('Added'),
      flash: false,
      successUrl: '/search'
    });
  });
})();
</script>"#;

fn json_optional_string(value: Option<&str>) -> String {
    match value {
        Some(text) => format!("\"{}\"", escape_json(text)),
        None => "null".to_string(),
    }
}

fn server_priority_select(lang: Lang, index: usize, priority: u8, name: &str) -> String {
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
            "<option value=\"{value}\"{}>{}</option>",
            if selected { " selected" } else { "" },
            escape(tr(lang, label))
        ));
    }
    if !matched {
        options.push_str(&format!(
            "<option value=\"{priority}\" selected>{priority}</option>"
        ));
    }
    format!(
        "<div class=\"priority-cell\">\
         <select class=\"priority-select\" data-server-priority data-index=\"{index}\" data-current=\"{priority}\" aria-label=\"{}\">{options}</select>\
         <span class=\"config-status\" aria-live=\"polite\"></span></div>",
        escape(&tr_fmt(lang, "Priority for {name}", &[("name", name)]))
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
            "<span class=\"badge neutral\">Not Connected</span>"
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
        server_rows.push_str(&format!(
            "<tr><td class=\"num\">{index}</td><td class=\"server-name\">{}</td><td class=\"server-address\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td>{}</td><td class=\"server-status\">{status}</td><td class=\"server-action\">{}</td></tr>",
            escape(&server.name),
            escape(&server.address),
            server.users,
            server.files,
            server_priority_select(state.lang(), index, server.priority, &server.name),
            control_form("connect", index, "/server", tr(state.lang(), "Connect"))
        ));
    }
    let server_rows_empty = server_rows.is_empty();
    if server_rows_empty {
        server_rows.push_str(&format!(
            "<tr><td class=\"empty\" colspan=\"8\">{}</td></tr>",
            tr_fmt(
                state.lang(),
                "No servers loaded yet. Load a server.met from URL or file above, or start with {flag}.",
                &[("flag", "<code>--server-met PATH</code>")]
            )
        ));
    }
    let server_rows_class = data_table_class(server_rows_empty, "");
    let details_table = table_wrap("status-table", &format!("<tbody>{details}</tbody>"));
    let servers_table = table_wrap(
        &format!("{server_rows_class} servers-table"),
        &format!(
            "<thead><tr><th>#</th><th>Name</th><th>Address</th><th>Users</th><th>Files</th><th>Priority</th><th>Status</th><th>Action</th></tr></thead><tbody>{server_rows}</tbody>"
        ),
    );
    let content = format!(
        "<h1>Servers</h1>\
         <section class=\"card\"><h2>eDonkey / Kad</h2>{details_table}\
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
         <button type=\"submit\">Load from File</button></form>\
         <p id=\"server-load-status\" class=\"config-status\" role=\"status\" aria-live=\"polite\"></p></section>\
         <section class=\"card\"><h2>eDonkey servers</h2>{servers_table}\
         <div class=\"controls server-actions\"><a class=\"button-link\" href=\"/servers/export\" download=\"server.met\">Export server.met</a></div></section>{SERVER_SCRIPT}"
    );
    page_shell_with_logout(
        "Servers",
        "Servers",
        Some((20, "/servers")),
        web_password_configured(state),
        &content,
    )
}

const SERVER_SCRIPT: &str = r#"<script>
(function () {
  document.querySelectorAll('[data-server-priority]').forEach(function (select) {
    window.enhancePrioritySelect(
      select,
      'server-priority',
      'index',
      select.getAttribute('data-index')
    );
  });
  var loadUrlForm = document.getElementById('server-load-url-form');
  if (loadUrlForm) {
    window.enhanceForm(loadUrlForm, {
      endpoint: '/servers/load-url',
      saving: window.tr('Working…'),
      successFromResponse: true,
      reload: true,
      body: function (form) {
        var body = new URLSearchParams();
        var input = form.querySelector('input[name="url"]');
        body.set('url', input ? input.value : '');
        return body.toString();
      }
    });
  }
  var loadFileForm = document.getElementById('server-load-file-form');
  if (loadFileForm) {
    window.enhanceForm(loadFileForm, {
      endpoint: '/servers/load-file',
      saving: window.tr('Working…'),
      successFromResponse: true,
      reload: true,
      contentType: 'application/octet-stream',
      body: function (form) {
        var input = form.querySelector('input[type="file"]');
        var file = input && input.files ? input.files[0] : null;
        if (!file) throw new Error(window.tr('Choose a server.met file'));
        return file;
      }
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
    let ed2k_username = config_state_value(state, "UserName")
        .filter(|value| !value.is_empty())
        .map(escape)
        .unwrap_or_else(|| "—".to_string());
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
    let ip_filter = state
        .ip_filter
        .as_ref()
        .map(|summary| {
            format!(
                "<tr><th>{}</th><td>{}</td></tr>",
                escape(tr(state.lang(), "IP filter")),
                escape(summary)
            )
        })
        .unwrap_or_default();
    let reputation = state
        .reputation
        .as_ref()
        .map(|row| {
            format!(
                "<tr><th>{}</th><td>{} banned, {} corrupt bytes ({} tracked)</td></tr>",
                escape(tr(state.lang(), "Peer reputation")),
                row.banned_peers,
                row.corrupt_bytes,
                row.tracked_peers
            )
        })
        .unwrap_or_default();
    let disk = state
        .disk_free_bytes
        .map(|free| {
            format!(
                "<tr><th>{}</th><td title=\"{free} bytes\">{}</td></tr>",
                escape(tr(state.lang(), "Disk free")),
                format_size(free)
            )
        })
        .unwrap_or_default();
    format!(
        "<tr><th>eDonkey ID</th><td>{}</td></tr>\
         <tr><th>eDonkey Username</th><td>{}</td></tr>\
         <tr><th>Kad ID</th><td>{}</td></tr>\
         <tr><th>Kad IP</th><td>{}</td></tr>{}{}{}{}",
        escape(&ed2k_id),
        ed2k_username,
        escape(&kad_id),
        escape(&kad_ip),
        render_port_forward_details(state),
        ip_filter,
        reputation,
        disk
    )
}

fn render_port_forward_details(state: &WebState) -> String {
    let Some(row) = &state.port_forward else {
        return String::new();
    };
    let lang = state.lang();
    let value = match (&row.backend, &row.error) {
        (Some(backend), error) => {
            let mut parts = vec![backend.clone()];
            if let Some(gateway) = &row.gateway {
                parts.push(format!("gateway {gateway}"));
            }
            if let Some(local) = &row.local_ip {
                parts.push(format!("local {local}"));
            }
            if let Some(external) = &row.external_ip {
                parts.push(format!("external {external}"));
            }
            if !row.mappings.is_empty() {
                parts.push(row.mappings.join(", "));
            }
            let mut value = parts.join(" · ");
            if let Some(error) = error {
                value.push_str(&format!(" ({error})"));
            }
            value
        }
        (None, Some(error)) => format!("{}: {error}", tr(lang, "Unavailable")),
        (None, None) => tr(lang, "Discovering…").to_string(),
    };
    format!(
        "<tr><th>{}</th><td>{}</td></tr>",
        escape(tr(lang, "Port mapping")),
        escape(&value)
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
    let details_table = if details.is_empty() {
        String::new()
    } else {
        table_wrap("status-table", &format!("<tbody>{details}</tbody>"))
    };
    let runtime_table = table_wrap("status-table", &format!("<tbody>{runtime}</tbody>"));
    let content = format!(
        "<h1>Status</h1>\
         <section class=\"card\"><div class=\"status-head\"><div>\
         <h2 class=\"{status_class}\">{status_title}</h2></div>\
         <span class=\"badge neutral\">v{}</span></div>\
         {details_table}</section>\
         <section class=\"card\"><h2>Runtime</h2>{runtime_table}</section>",
        escape(&state.version)
    );
    page_shell_with_logout(
        "Status",
        "Status",
        Some((5, "/status")),
        web_password_configured(state),
        &content,
    )
}

fn upload_status_label(status: &str) -> &'static str {
    match status {
        "uploading" => "Uploading",
        "waiting" => "Waiting",
        "paused" => "Paused",
        "initializing" => "Checking",
        "error" => "Error",
        "live" => "Seeding",
        _ => "Idle",
    }
}

fn torrent_upload_status(torrent: &BtRow) -> &'static str {
    match torrent.state.as_str() {
        "initializing" => "Checking",
        "paused" => "Paused",
        "error" => "Error",
        "live" if torrent.upload_bytes_per_sec > 0 => "Uploading",
        "live" if torrent.finished => "Seeding",
        "live" => "Idle",
        _ => "Idle",
    }
}

fn shared_priority_select(lang: Lang, hash: &str, priority: u8, name: &str) -> String {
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
            "<option value=\"{value}\"{}>{}</option>",
            if selected { " selected" } else { "" },
            escape(tr(lang, label))
        ));
    }
    if !matched {
        options.push_str(&format!(
            "<option value=\"{priority}\" selected>{priority}</option>"
        ));
    }
    format!(
        "<div class=\"priority-cell\">\
         <select class=\"priority-select\" data-shared-priority data-hash=\"{}\" data-current=\"{priority}\" aria-label=\"{}\">{options}</select>\
         <span class=\"config-status\" aria-live=\"polite\"></span></div>",
        escape(hash),
        escape(&tr_fmt(lang, "Upload priority for {name}", &[("name", name)]))
    )
}

fn render_files(state: &WebState) -> String {
    let lang = state.lang();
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
            .join("")
    };
    let mut rows = String::new();
    for (index, file) in state.shared_files.iter().enumerate() {
        let path = if file.path.is_empty() {
            "—".to_string()
        } else {
            escape(&file.path)
        };
        let uploaded_title = format!(
            "{} {} · eDonkey: {} · BitTorrent: {}",
            file.uploaded,
            tr(lang, "bytes"),
            format_size(file.edk_uploaded),
            format_size(file.bt_uploaded)
        );
        rows.push_str(&format!(
            "<tr data-shared-index=\"{index}\" data-shared-name=\"{}\" data-shared-hash=\"{}\"><td class=\"num\">{index}</td><td class=\"file-name\">{}</td><td class=\"num\" title=\"{size} bytes\">{}</td><td class=\"file-hash\">{}</td><td>{}</td><td class=\"num shared-uploaded\" title=\"{}\">{}</td><td class=\"file-path\">{path}</td></tr>",
            escape(&file.name),
            escape(&file.hash),
            escape(&file.name),
            format_size(file.size),
            escape(&file.hash),
            shared_priority_select(lang, &file.hash, file.priority, &file.name),
            escape(&uploaded_title),
            format_size(file.uploaded),
            size = file.size
        ));
    }
    let rows_empty = rows.is_empty();
    if rows_empty {
        rows.push_str(
            "<tr><td class=\"empty\" colspan=\"7\">No shared files yet. Files placed in Shared folders and completed downloads are shared automatically when an eDonkey service is running; change folders in Config → Files / Sharing.</td></tr>",
        );
    }
    let rows_class = data_table_class(rows_empty, "");
    let rows_table = table_wrap(
        &format!("{rows_class} files-table"),
        &format!(
            "<thead><tr><th>#</th><th>Name</th><th class=\"num\">Size</th><th>Hash</th><th>Priority</th><th class=\"num\">Uploaded</th><th>Path</th></tr></thead><tbody>{rows}</tbody>"
        ),
    );
    let total_size_stat = format!(
        "<div class=\"stat\"><span class=\"stat-label\">Total size</span><strong class=\"shared-total-size\" title=\"{total_size} bytes\">{}</strong></div>",
        format_size(total_size)
    );
    let shared_files_stat = format!(
        "<div class=\"stat\"><span class=\"stat-label\">Shared files</span><strong class=\"shared-file-count\">{}</strong></div>",
        state.shared_files.len()
    );
    let content = format!(
        "<h1>Files</h1>\
         <div class=\"grid\">{}{}</div>\
         <section class=\"card\"><h2>Shared folders</h2><div class=\"shared-folders\">{folders_html}</div></section>\
         <section class=\"card\"><h2>Shared files</h2>{rows_table}</section>{FILES_SCRIPT}",
        shared_files_stat, total_size_stat
    );
    page_shell_with_logout(
        "Files",
        "Files",
        None,
        web_password_configured(state),
        &content,
    )
}

const FILES_SCRIPT: &str = r#"<script>
(function () {
  document.querySelectorAll('[data-shared-priority]').forEach(function (select) {
    window.enhancePrioritySelect(
      select,
      'shared-priority',
      'hash',
      select.getAttribute('data-hash')
    );
  });
  function formatSize(bytes) {
    var value = Number(bytes) || 0;
    if (value < 1024) return value + ' B';
    var units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'];
    var unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value = value / 1024;
      unit += 1;
    }
    return value.toFixed(2) + ' ' + units[unit];
  }
  var lastStatus = null;
  function refreshFiles(status) {
    if (!status) return;
    lastStatus = status;
    if (document.hidden) return;
    var rows = Array.prototype.slice.call(
      document.querySelectorAll('[data-shared-index]')
    );
    var shared = (status && status.shared) || [];
    if (rows.length !== shared.length) {
      window.location.reload();
      return;
    }
    for (var i = 0; i < rows.length; i++) {
      var item = shared[i];
      if (!item ||
          item.name !== rows[i].getAttribute('data-shared-name') ||
          item.hash !== rows[i].getAttribute('data-shared-hash')) {
        window.location.reload();
        return;
      }
    }
    var total = 0;
    for (var j = 0; j < rows.length; j++) {
      var row = rows[j];
      var file = shared[j];
      total += Number(file.size) || 0;
      var uploaded = Number(file.uploaded) || 0;
      var edk = Number(file.edk_uploaded) || 0;
      var bt = Number(file.bt_uploaded) || 0;
      var cell = row.querySelector('.shared-uploaded');
      if (cell) {
        cell.textContent = formatSize(uploaded);
        cell.title = uploaded + ' ' + window.tr('bytes') + ' · eDonkey: ' +
          formatSize(edk) + ' · BitTorrent: ' + formatSize(bt);
      }
      var select = row.querySelector('[data-shared-priority]');
      if (select && document.activeElement !== select) {
        var priority = String(file.priority);
        if (select.value !== priority) select.value = priority;
        select.setAttribute('data-current', priority);
      }
    }
    var totalEl = document.querySelector('.shared-total-size');
    if (totalEl) {
      totalEl.textContent = formatSize(total);
      totalEl.title = total + ' bytes';
    }
    var countEl = document.querySelector('.shared-file-count');
    if (countEl) countEl.textContent = String(shared.length);
  }
  var statusSource = null;
  function connectStatusEvents() {
    if (!window.EventSource) return;
    if (statusSource) statusSource.close();
    statusSource = new EventSource('/api/v1/events');
    statusSource.addEventListener('status', function (event) {
      try {
        refreshFiles(JSON.parse(event.data));
      } catch (error) {}
    });
  }
  connectStatusEvents();
  document.addEventListener('visibilitychange', function () {
    if (document.hidden) return;
    if (statusSource && statusSource.readyState === 2) connectStatusEvents();
    if (lastStatus) refreshFiles(lastStatus);
  });
})();
</script>"#;

fn render_torrent_upload_form() -> &'static str {
    "<form id=\"bt-upload-form\" class=\"quick-add-upload\" method=\"post\" action=\"/bt-upload\">\
     <label class=\"sr-only\" for=\"torrent-file\">Torrent file (.torrent)</label>\
     <input id=\"torrent-file\" name=\"file\" type=\"file\" accept=\".torrent,application/x-bittorrent\" required>\
     <button type=\"submit\">Upload</button></form>"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigGroup {
    Ed2k,
    BitTorrent,
    Network,
    Files,
    Others,
    Runtime,
}

impl ConfigGroup {
    const ORDER: [Self; 5] = [
        Self::Ed2k,
        Self::BitTorrent,
        Self::Network,
        Self::Files,
        Self::Others,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Ed2k => "eDonkey / Kad",
            Self::BitTorrent => "BitTorrent",
            Self::Network => "Network",
            Self::Files => "Files / Sharing",
            Self::Others => "Others",
            Self::Runtime => "Runtime",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Ed2k => "ed2k",
            Self::BitTorrent => "bittorrent",
            Self::Network => "network",
            Self::Files => "files",
            Self::Others => "others",
            Self::Runtime => "runtime",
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
        | "AutoExtendSearch"
        | "AutoReconnect"
        | "AutoReconnectKad"
        | "TCPPort"
        | "UDPPort"
        | "MaxServerFails"
        | "UpdateServerListFromServer"
        | "UserName" => ConfigGroup::Ed2k,
        "BTListenPort"
        | "HybridListenPort"
        | "BTMaxConnectionsTotal"
        | "BTMaxConnectionsPerFile"
        | "BTAutoaddTorrents"
        | "BTAutostartTorrents"
        | "BTCopyToIncoming"
        | "BTSeedRatio"
        | "BTSeedIdleTimeout"
        | "BTCompletedScript"
        | "BTWatchDir"
        | "BTWorkerThreads" => ConfigGroup::BitTorrent,
        "UPNPEnabled" | "IPFilterEnabled" | "MaxDownloadRate" | "MaxUploadRate"
        | "MaxWriteRate" | "AltSpeedEnabled" | "AltDownloadRate" | "AltUploadRate"
        | "AltScheduleStart" | "AltScheduleEnd" | "AltScheduleDays" => ConfigGroup::Network,
        "SharedFolders" | "TempFolders" | "AllowViewShared" | "PreallocateFiles" => {
            ConfigGroup::Files
        }
        "WebInterfaceEnabled"
        | "WebInterfacePort"
        | "Language"
        | "ClientObfuscationEnabled"
        | "ClientObfuscationRequested"
        | "ServerObfuscationEnabled"
        | "ReceiveMessageFromFriendOnly"
        | "MessageFilter"
        | "DownloadServerMet"
        | "ServerMetUri" => ConfigGroup::Others,
        "RemotePassword" => ConfigGroup::Others,
        "ID" | "KadID" | "KadIP" => ConfigGroup::Runtime,
        _ => ConfigGroup::Others,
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
    if key == "HybridListenPort" {
        return "Hybrid Seeding Listen Port".to_string();
    }
    if key == "BTCompletedScript" {
        return "BitTorrent Completed Script".to_string();
    }
    if key == "BTWorkerThreads" {
        return "BitTorrent Worker Threads".to_string();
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

fn config_language_select_html(id: &str, current: &str) -> String {
    let options = [
        ("en-US", "English"),
        ("es-ES", "Español"),
        ("eu-ES", "Euskara"),
        ("fr-FR", "Français"),
    ];
    let mut out = format!("<select id=\"{id}\" name=\"value\" data-config-control>");
    let mut matched = false;
    for (value, label) in options {
        let selected = current.eq_ignore_ascii_case(value);
        matched |= selected;
        out.push_str(&format!(
            "<option value=\"{value}\"{}>{label}</option>",
            if selected { " selected" } else { "" }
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
        "TCPPort" | "UDPPort" | "BTListenPort" | "HybridListenPort" | "WebInterfacePort"
    ) {
        return (Some("0"), Some("65535"), "1");
    }
    if key == "BTWorkerThreads" {
        return (Some("2"), Some("4"), "1");
    }
    let step = if ty == "float" { "0.1" } else { "1" };
    let non_negative = matches!(
        key,
        "MaxConnections"
            | "MaxSourcesPerFile"
            | "MaxDownloadRate"
            | "MaxUploadRate"
            | "MaxWriteRate"
            | "AltDownloadRate"
            | "AltUploadRate"
            | "QueueLength"
            | "MaxServerFails"
            | "BTMaxConnectionsTotal"
            | "BTMaxConnectionsPerFile"
            | "BTSeedRatio"
            | "BTSeedIdleTimeout"
            | "BTWorkerThreads"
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
        "MaxDownloadRate" | "MaxUploadRate" | "MaxWriteRate" | "AltDownloadRate"
        | "AltUploadRate" => Some("KB/s"),
        "MaxConnections" | "BTMaxConnectionsTotal" => Some("connections"),
        "BTMaxConnectionsPerFile" => Some("connections/file"),
        "MaxSourcesPerFile" => Some("sources"),
        "QueueLength" => Some("files"),
        "MaxServerFails" => Some("fails"),
        "BTSeedRatio" => Some("%"),
        "BTSeedIdleTimeout" => Some("min"),
        "BTWorkerThreads" => Some("threads"),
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
        "Language" => config_language_select_html(id, value),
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

fn render_web_password_item(configured: bool) -> String {
    let label = if configured {
        "Change web password"
    } else {
        "Set web password"
    };
    format!(
        "<div class=\"config-item\">\
         <div class=\"config-info\"><label for=\"config-password\">{label}</label></div>\
         <div class=\"config-control\"><form method=\"post\" action=\"/config/password\" class=\"config-password-form\">\
         <input id=\"config-password\" name=\"password\" type=\"password\" placeholder=\"New password\" maxlength=\"256\" required autocomplete=\"new-password\" aria-label=\"New web password\">\
         <input id=\"config-password-confirm\" name=\"confirm\" type=\"password\" placeholder=\"Confirm password\" maxlength=\"256\" required autocomplete=\"new-password\" aria-label=\"Confirm web password\">\
         <button type=\"submit\">Save</button></form></div></div>"
    )
}

fn render_config(state: &WebState) -> String {
    let mut content = String::from("<h1>Configuration</h1>");
    if state.config.is_empty() {
        content.push_str(
            "<section class=\"card\"><p class=\"muted\">No configuration values yet. Start lphant-engine with a config.xml or reload after saving changes.</p></section>",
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
            .filter(|(_, (key, _))| {
                key != "ServerMetUri" && key != "RemotePassword" && config_group(key) == group
            })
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
            let control = config_control(&id, key, ty, value, config_is_readonly(key));
            if config_is_readonly(key) {
                items.push_str(&format!(
                    "<div class=\"config-item\">\
                     <div class=\"config-info\"><label for=\"{id}\" title=\"{key_escaped}\">{label}</label></div>\
                     <div class=\"config-control\">{control}</div></div>"
                ));
            } else {
                items.push_str(&format!(
                    "<div class=\"config-item\" data-config-key=\"{key_escaped}\">\
                     <div class=\"config-info\"><label for=\"{id}\" title=\"{key_escaped}\">{label}</label></div>\
                     <div class=\"config-control\">{control}</div></div>"
                ));
            }
        }
        if group == ConfigGroup::Others {
            items.push_str(&render_web_password_item(web_password_configured(state)));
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
             <div class=\"config-list\">{items}</div></section>",
            if active { "" } else { " hidden" }
        ));
    }
    if !tabs.is_empty() {
        content.push_str(&format!(
            "<nav class=\"tabs\" role=\"tablist\" aria-label=\"Configuration sections\">{tabs}</nav>{panels}"
        ));
    }
    content.push_str(CONFIG_SCRIPT);
    page_shell_with_logout(
        "Configuration",
        "Config",
        None,
        web_password_configured(state),
        &content,
    )
}

const CONFIG_SCRIPT: &str = r#"<script>
(function () {
  var tabs = Array.prototype.slice.call(document.querySelectorAll('[role="tab"]'));
  var panels = Array.prototype.slice.call(document.querySelectorAll('[role="tabpanel"]'));
  function setStatus(text, kind) {
    window.showToast(text, kind || '', kind === 'saved' ? 1500 : undefined);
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
      setStatus(window.tr('Saving…'), 'saving');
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
        setStatus(window.tr('Saved'), 'saved');
        if (key === 'Language') {
          setTimeout(function () { window.location.reload(); }, 300);
        }
      }).catch(function (error) {
        setStatus(window.tr('Error') + ': ' + error.message, 'error-text');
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
  var passwordForm = document.querySelector('form[action="/config/password"]');
  if (passwordForm) {
    window.enhanceForm(passwordForm, {
      endpoint: '/config/password',
      input: passwordForm.querySelector('input[name="password"]'),
      requireInput: true,
      validate: function (form) {
        var password = form.querySelector('input[name="password"]');
        var confirm = form.querySelector('input[name="confirm"]');
        if (!password || !confirm || password.value !== confirm.value) {
          return window.tr('Passwords do not match.');
        }
        return '';
      },
      invalidMessage: window.tr('Enter a web password between 1 and 256 characters.'),
      successMessage: window.tr('Saved'),
      successUrl: '/login'
    });
  }
})();
</script>"#;

fn render_metrics(state: &WebState) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let mut metric = |name: &str, kind: &str, help: &str, samples: &[String]| {
        let _ = writeln!(out, "# HELP {name} {help}");
        let _ = writeln!(out, "# TYPE {name} {kind}");
        for sample in samples {
            let _ = writeln!(out, "{sample}");
        }
    };

    let version = state.version.replace('\\', "\\\\").replace('"', "\\\"");
    metric(
        "lphant_build_info",
        "gauge",
        "Lphant engine version metadata.",
        &[format!("lphant_build_info{{version=\"{version}\"}} 1")],
    );
    metric(
        "lphant_ed2k_connected",
        "gauge",
        "Whether the eDonkey server connection is active.",
        &[format!(
            "lphant_ed2k_connected {}",
            u8::from(state.ed2k_connection.connected)
        )],
    );
    metric(
        "lphant_ed2k_high_id",
        "gauge",
        "Whether the eDonkey session has a HighID.",
        &[format!(
            "lphant_ed2k_high_id {}",
            u8::from(state.ed2k_connection.high_id)
        )],
    );
    let active_downloads = state.downloads.iter().filter(|d| !d.stopped).count();
    let stopped_downloads = state.downloads.iter().filter(|d| d.stopped).count();
    metric(
        "lphant_downloads",
        "gauge",
        "Download queue entries by state.",
        &[
            format!("lphant_downloads{{state=\"active\"}} {active_downloads}"),
            format!("lphant_downloads{{state=\"stopped\"}} {stopped_downloads}"),
        ],
    );
    let download_size: u64 = state.downloads.iter().map(|d| d.size).sum();
    let download_progress: u64 = state.downloads.iter().map(|d| d.progress).sum();
    let download_speed: u64 = state
        .downloads
        .iter()
        .map(|d| d.speed)
        .fold(0u64, u64::saturating_add);
    metric(
        "lphant_download_bytes",
        "gauge",
        "Total bytes in the download queue (size/progress).",
        &[
            format!("lphant_download_bytes{{kind=\"size\"}} {download_size}"),
            format!("lphant_download_bytes{{kind=\"progress\"}} {download_progress}"),
        ],
    );
    metric(
        "lphant_download_speed_bytes_per_second",
        "gauge",
        "Current download speed in bytes per second.",
        &[format!(
            "lphant_download_speed_bytes_per_second {download_speed}"
        )],
    );
    let active_uploads = state
        .uploads
        .iter()
        .filter(|u| u.status == "uploading")
        .count();
    let waiting_uploads = state
        .uploads
        .iter()
        .filter(|u| u.status == "waiting")
        .count();
    let upload_speed = state
        .uploads
        .iter()
        .map(|u| u.speed)
        .fold(0u64, u64::saturating_add);
    metric(
        "lphant_uploads",
        "gauge",
        "Upload queue entries by state.",
        &[
            format!("lphant_uploads{{state=\"uploading\"}} {active_uploads}"),
            format!("lphant_uploads{{state=\"waiting\"}} {waiting_uploads}"),
        ],
    );
    metric(
        "lphant_upload_speed_bytes_per_second",
        "gauge",
        "Current upload speed in bytes per second.",
        &[format!(
            "lphant_upload_speed_bytes_per_second {upload_speed}"
        )],
    );
    let shared_count = state.shared_files.len();
    let shared_size: u64 = state.shared_files.iter().map(|f| f.size).sum();
    let shared_uploaded: u64 = state
        .shared_files
        .iter()
        .map(|f| f.uploaded)
        .fold(0u64, u64::saturating_add);
    metric(
        "lphant_shared_files",
        "gauge",
        "Number of locally shared files.",
        &[format!("lphant_shared_files {shared_count}")],
    );
    metric(
        "lphant_shared_bytes",
        "gauge",
        "Bytes represented by locally shared files.",
        &[
            format!("lphant_shared_bytes{{kind=\"size\"}} {shared_size}"),
            format!("lphant_shared_bytes{{kind=\"uploaded\"}} {shared_uploaded}"),
        ],
    );
    let bt_total = state.bittorrent.len();
    let bt_downloading = state.bittorrent.iter().filter(|t| !t.finished).count();
    let bt_seeding = state.bittorrent.iter().filter(|t| t.finished).count();
    let bt_uploaded: u64 = state
        .bittorrent
        .iter()
        .map(|t| t.uploaded_bytes)
        .fold(0u64, u64::saturating_add);
    metric(
        "lphant_bittorrent_torrents",
        "gauge",
        "Managed BitTorrent torrents by phase.",
        &[
            format!("lphant_bittorrent_torrents{{phase=\"downloading\"}} {bt_downloading}"),
            format!("lphant_bittorrent_torrents{{phase=\"seeding\"}} {bt_seeding}"),
            format!("lphant_bittorrent_torrents{{phase=\"total\"}} {bt_total}"),
        ],
    );
    metric(
        "lphant_bittorrent_uploaded_bytes",
        "gauge",
        "Cumulative uploaded bytes across managed torrents.",
        &[format!("lphant_bittorrent_uploaded_bytes {bt_uploaded}")],
    );
    let (kad_present, kad_nodes, kad_values) = match &state.kad {
        Some(kad) => (1u8, kad.nodes, kad.value_keys),
        None => (0, 0, 0),
    };
    metric(
        "lphant_kad_enabled",
        "gauge",
        "Whether the Kad node is running.",
        &[format!("lphant_kad_enabled {kad_present}")],
    );
    metric(
        "lphant_kad_nodes",
        "gauge",
        "Known Kad contacts in the routing table.",
        &[format!("lphant_kad_nodes {kad_nodes}")],
    );
    metric(
        "lphant_kad_value_keys",
        "gauge",
        "Keys in the local Kad value store.",
        &[format!("lphant_kad_value_keys {kad_values}")],
    );
    metric(
        "lphant_disk_free_bytes",
        "gauge",
        "Cached free bytes on the temporary download filesystem.",
        &[format!(
            "lphant_disk_free_bytes {}",
            state.disk_free_bytes.unwrap_or(0)
        )],
    );
    metric(
        "lphant_write_limit_bytes_per_second",
        "gauge",
        "Configured shared disk-write limit in bytes per second (0 = unlimited).",
        &[format!(
            "lphant_write_limit_bytes_per_second {}",
            state.write_limit_bps.unwrap_or(0)
        )],
    );
    metric(
        "lphant_write_bytes_total",
        "counter",
        "Cumulative bytes written through the shared download write limiter.",
        &[format!("lphant_write_bytes_total {}", state.write_bytes)],
    );
    let startup = &state.startup_diag;
    metric(
        "lphant_shared_hash_cache_hits_total",
        "counter",
        "SharedFolders startup/first-pass hash cache hits by decision.",
        &[
            format!(
                "lphant_shared_hash_cache_hits_total{{kind=\"exact\"}} {}",
                startup.shared_cache_exact
            ),
            format!(
                "lphant_shared_hash_cache_hits_total{{kind=\"grace\"}} {}",
                startup.shared_cache_grace
            ),
        ],
    );
    metric(
        "lphant_shared_hash_misses_total",
        "counter",
        "SharedFolders files scheduled for hashing during the startup/first pass.",
        &[format!(
            "lphant_shared_hash_misses_total {}",
            startup.shared_cache_miss
        )],
    );
    metric(
        "lphant_shared_hash_deferred_total",
        "counter",
        "SharedFolders startup/first-pass scan decisions that deferred hashing.",
        &[format!(
            "lphant_shared_hash_deferred_total {}",
            startup.shared_cache_deferred
        )],
    );
    metric(
        "lphant_shared_hash_bytes_total",
        "counter",
        "Bytes hashed for SharedFolders during the startup/first pass.",
        &[format!(
            "lphant_shared_hash_bytes_total {}",
            startup.shared_hash_bytes
        )],
    );
    metric(
        "lphant_shared_hash_duration_seconds_total",
        "counter",
        "Time spent hashing SharedFolders files during the startup/first pass.",
        &[format!(
            "lphant_shared_hash_duration_seconds_total {:.9}",
            startup.shared_hash_nanos as f64 / 1_000_000_000.0
        )],
    );
    metric(
        "lphant_bittorrent_restore_duration_seconds",
        "gauge",
        "Time spent initializing the BitTorrent session at startup.",
        &[format!(
            "lphant_bittorrent_restore_duration_seconds {:.9}",
            startup.bt_restore_nanos as f64 / 1_000_000_000.0
        )],
    );
    metric(
        "lphant_bittorrent_restore_settled_seconds",
        "gauge",
        "Time from startup until restored BitTorrent torrents left initializing.",
        &[format!(
            "lphant_bittorrent_restore_settled_seconds {:.9}",
            startup.bt_restore_settled_nanos as f64 / 1_000_000_000.0
        )],
    );
    metric(
        "lphant_bittorrent_restored_torrents",
        "gauge",
        "Torrents present when the BitTorrent session finished starting.",
        &[format!(
            "lphant_bittorrent_restored_torrents {}",
            startup.bt_restore_torrents
        )],
    );
    let restore_state = if startup.bt_restore_state.is_empty() {
        "none".to_string()
    } else {
        startup
            .bt_restore_state
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    };
    metric(
        "lphant_bittorrent_restore_state_info",
        "gauge",
        "Initial BitTorrent torrent state counts after startup.",
        &[format!(
            "lphant_bittorrent_restore_state_info{{state=\"{restore_state}\"}} 1"
        )],
    );
    let (corrupt, banned, tracked) = state
        .reputation
        .as_ref()
        .map(|row| (row.corrupt_bytes, row.banned_peers, row.tracked_peers))
        .unwrap_or((0, 0, 0));
    metric(
        "lphant_reputation_corrupt_bytes",
        "counter",
        "Cumulative corrupt bytes attributed to peers.",
        &[format!("lphant_reputation_corrupt_bytes {corrupt}")],
    );
    metric(
        "lphant_reputation_banned_peers",
        "gauge",
        "Peers currently banned for corrupt data.",
        &[format!("lphant_reputation_banned_peers {banned}")],
    );
    metric(
        "lphant_reputation_tracked_peers",
        "gauge",
        "Peers with a corruption reputation record.",
        &[format!("lphant_reputation_tracked_peers {tracked}")],
    );
    let port_forward_active = state
        .port_forward
        .as_ref()
        .and_then(|row| row.backend.as_ref())
        .is_some();
    metric(
        "lphant_port_forward_active",
        "gauge",
        "Whether NAT-PMP/UPnP port forwarding has an active backend.",
        &[format!(
            "lphant_port_forward_active {}",
            u8::from(port_forward_active)
        )],
    );
    out
}

fn render_json(state: &WebState) -> String {
    let downloads: Vec<String> = state
        .downloads
        .iter()
        .map(|download| {
            format!(
                "{{\"name\":\"{}\",\"size\":{},\"progress\":{},\"speed\":{},\"network\":\"{}\",\"stopped\":{},\"peers_downloading\":{},\"peers_connected\":{},\"peers\":{},\"known_sources\":{},\"retry_pending\":{},\"error\":{}}}",
                escape_json(&download.name),
                download.size,
                download.progress,
                download.speed,
                download.network.key(),
                download.stopped,
                download.peers_downloading,
                download.peers_connected,
                download.peers_connected,
                download.known_sources,
                download.retry_pending,
                match &download.error {
                    Some(error) => format!("\"{}\"", escape_json(error)),
                    None => "null".to_string(),
                }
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
                "{{\"peer_name\":\"{}\",\"requested\":{},\"granted\":{},\"speed\":{},\"status\":\"{}\",\"network\":\"{}\"}}",
                escape_json(&upload.peer_name),
                upload.requested,
                upload.granted,
                upload.speed,
                escape_json(&upload.status),
                upload.network.key()
            )
        })
        .collect();

    let config: Vec<String> = state
        .config
        .iter()
        .filter(|(key, _)| key != "RemotePassword")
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
            let peers: Vec<String> = torrent
                .peers
                .iter()
                .map(|peer| {
                    format!(
                        "{{\"address\":\"{}\",\"state\":\"{}\",\"client\":\"{}\",\"uploaded_bytes\":{},\"fetched_bytes\":{}}}",
                        escape_json(&peer.address),
                        escape_json(&peer.state),
                        escape_json(&peer.client),
                        peer.uploaded_bytes,
                        peer.fetched_bytes
                    )
                })
                .collect();
            format!(
                "{{\"id\":{},\"name\":\"{}\",\"state\":\"{}\",\"progress_bytes\":{},\"total_bytes\":{},\"uploaded_bytes\":{},\"info_hash\":\"{}\",\"download_bytes_per_sec\":{},\"upload_bytes_per_sec\":{},\"finished\":{},\"live_peers\":{},\"seeders\":{},\"connecting_peers\":{},\"queued_peers\":{},\"peers\":[{}]}}",
                torrent.id,
                escape_json(&torrent.name),
                escape_json(&torrent.state),
                torrent.progress_bytes,
                torrent.total_bytes,
                torrent.uploaded_bytes,
                escape_json(&torrent.info_hash),
                torrent.download_bytes_per_sec,
                torrent.upload_bytes_per_sec,
                torrent.finished,
                torrent.live_peers,
                torrent.seeders,
                torrent.connecting_peers,
                torrent.queued_peers,
                peers.join(",")
            )
        })
        .collect();

    let bt_dht = match &state.bt_dht {
        Some(dht) => format!(
            "{{\"enabled\":{},\"listen_addr\":\"{}\",\"id\":\"{}\",\"ipv4_nodes\":{},\"ipv6_nodes\":{},\"outstanding_requests\":{}}}",
            dht.enabled,
            escape_json(&dht.listen_addr),
            escape_json(&dht.id),
            dht.ipv4_nodes,
            dht.ipv6_nodes,
            dht.outstanding_requests
        ),
        None => "null".to_string(),
    };
    let bt_trackers: Vec<String> = state
        .bt_trackers
        .iter()
        .map(|tracker| {
            let optional_u64 = |value: Option<u64>| {
                value
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "null".to_string())
            };
            format!(
                "{{\"torrent_id\":{},\"torrent_name\":\"{}\",\"url\":\"{}\",\"status\":\"{}\",\"error\":{},\"latency_ms\":{},\"interval_secs\":{},\"seeders\":{},\"leechers\":{},\"peers\":{},\"checked_secs_ago\":{}}}",
                tracker.torrent_id,
                escape_json(&tracker.torrent_name),
                escape_json(&tracker.url),
                escape_json(&tracker.status),
                json_optional_string(tracker.error.as_deref()),
                optional_u64(tracker.latency_ms),
                optional_u64(tracker.interval_secs),
                optional_u64(tracker.seeders),
                optional_u64(tracker.leechers),
                optional_u64(tracker.peers),
                optional_u64(tracker.checked_secs_ago)
            )
        })
        .collect();

    let hybrid_listeners: Vec<String> = state
        .hybrid_listeners
        .iter()
        .map(|listener| {
            format!(
                "{{\"name\":\"{}\",\"address\":\"{}\",\"error\":{}}}",
                escape_json(&listener.name),
                escape_json(&listener.address),
                json_optional_string(listener.error.as_deref())
            )
        })
        .collect();

    let auto_matches: Vec<String> = state
        .auto_matches
        .iter()
        .map(|row| {
            let candidates: Vec<String> = row
                .candidates
                .iter()
                .map(|candidate| {
                    format!(
                        "{{\"index\":{},\"source\":\"{}\",\"name\":\"{}\",\"size\":{},\"confidence\":\"{}\",\"hash\":\"{}\",\"torrent_id\":{},\"ed2k_link\":{},\"attachable\":{},\"note\":{}}}",
                        candidate.index,
                        escape_json(&candidate.source),
                        escape_json(&candidate.name),
                        candidate.size,
                        escape_json(&candidate.confidence),
                        escape_json(&candidate.hash),
                        candidate
                            .torrent_id
                            .map(|id| id.to_string())
                            .unwrap_or_else(|| "null".to_string()),
                        json_optional_string(candidate.ed2k_link.as_deref()),
                        candidate.attachable,
                        json_optional_string(candidate.note.as_deref())
                    )
                })
                .collect();
            format!(
                "{{\"torrent_id\":{},\"query\":\"{}\",\"status\":\"{}\",\"error\":{},\"candidates\":[{}]}}",
                row.torrent_id,
                escape_json(&row.query),
                escape_json(&row.status),
                json_optional_string(row.error.as_deref()),
                candidates.join(",")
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
                "{{\"name\":\"{}\",\"size\":{},\"hash\":\"{}\",\"priority\":{},\"path\":\"{}\",\"uploading\":{},\"waiting\":{},\"uploaded\":{},\"edk_uploaded\":{},\"bt_uploaded\":{}}}",
                escape_json(&file.name),
                file.size,
                escape_json(&file.hash),
                file.priority,
                escape_json(&file.path),
                file.uploading,
                file.waiting,
                file.uploaded,
                file.edk_uploaded,
                file.bt_uploaded
            )
        })
        .collect();

    let disk_free = state
        .disk_free_bytes
        .map(|bytes| bytes.to_string())
        .unwrap_or_else(|| "null".to_string());
    let write_limit = state
        .write_limit_bps
        .map(|bps| bps.to_string())
        .unwrap_or_else(|| "null".to_string());
    let reputation = state
        .reputation
        .as_ref()
        .map(|row| {
            format!(
                "{{\"corrupt_bytes\":{},\"banned_peers\":{},\"tracked_peers\":{}}}",
                row.corrupt_bytes, row.banned_peers, row.tracked_peers
            )
        })
        .unwrap_or_else(|| "null".to_string());
    let startup = &state.startup_diag;
    let startup_diag = format!(
        "{{\"shared_cache_exact\":{},\"shared_cache_grace\":{},\"shared_cache_miss\":{},\"shared_cache_deferred\":{},\"shared_hash_bytes\":{},\"shared_hash_nanos\":{},\"bt_restore_nanos\":{},\"bt_restore_torrents\":{},\"bt_restore_state\":\"{}\",\"bt_restore_settled_nanos\":{}}}",
        startup.shared_cache_exact,
        startup.shared_cache_grace,
        startup.shared_cache_miss,
        startup.shared_cache_deferred,
        startup.shared_hash_bytes,
        startup.shared_hash_nanos,
        startup.bt_restore_nanos,
        startup.bt_restore_torrents,
        escape_json(&startup.bt_restore_state),
        startup.bt_restore_settled_nanos
    );
    format!(
        "{{\"version\":\"{}\",\"downloads\":[{}],\"servers\":[{}],\"uploads\":[{}],\"config\":{{{}}},\"ed2k_search\":{},\"kad_search\":{},\"kad\":{},\"bittorrent\":[{}],\"bt_dht\":{},\"bt_trackers_enabled\":{},\"bt_trackers\":[{}],\"hybrid_listeners\":[{}],\"auto_matches\":[{}],\"ed2k_connection\":{},\"shared\":[{}],\"disk_free_bytes\":{},\"write_limit_bytes_per_second\":{},\"write_bytes\":{},\"reputation\":{},\"startup_diag\":{}}}",
        escape_json(&state.version),
        downloads.join(","),
        servers.join(","),
        uploads.join(","),
        config.join(","),
        ed2k_search,
        kad_search,
        kad,
        bittorrent.join(","),
        bt_dht,
        state.bt_trackers_enabled,
        bt_trackers.join(","),
        hybrid_listeners.join(","),
        auto_matches.join(","),
        ed2k_connection,
        shared_files.join(","),
        disk_free,
        write_limit,
        state.write_bytes,
        reputation,
        startup_diag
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
    format!("{}/s", format_size(bytes_per_sec))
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
mod tests;
