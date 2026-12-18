use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

const MAX_REQUEST_LINE: usize = 8 * 1024;
const MAX_HEADER_LINE: usize = 8 * 1024;
const MAX_HEADERS: usize = 100;
const MAX_REQUEST_BODY: usize = 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadRow {
    pub name: String,
    pub size: u64,
    pub progress: u64,
    /// Current download speed in bytes/second.
    pub speed: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerRow {
    pub name: String,
    pub address: String,
    pub users: u32,
    pub files: u32,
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
    pub uploads: Vec<UploadRow>,
    /// MD5 (uppercase hex) of the web password, matching the kernel's
    /// `RemotePassword` property.
    pub password: Option<String>,
    pub pending_links: Vec<String>,
    pub config: Vec<(String, String)>,
    pub kad: Option<KadRow>,
    pub bittorrent: Vec<BtRow>,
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
            uploads: Vec::new(),
            password: None,
            pending_links: Vec::new(),
            config: Vec::new(),
            kad: None,
            bittorrent: Vec::new(),
            control_socket: None,
            pending_commands: Vec::new(),
        }
    }
}

impl WebState {
    /// Sets a config key in place, or appends it if it is not present yet.
    pub fn set_config(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        match self.config.iter_mut().find(|(name, _)| *name == key) {
            Some((_, current)) => *current = value,
            None => self.config.push((key, value)),
        }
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

    let stored_password = {
        let state = state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.password.clone()
    };
    let authenticated = stored_password.is_none() || request.cookie.contains("lphant_session=ok");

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
                return redirect(
                    &mut stream,
                    "/WelcomePage.asp",
                    Some("lphant_session=ok; Path=/; HttpOnly"),
                );
            }
            return respond(
                &mut stream,
                200,
                "text/html; charset=utf-8",
                &render_login(true),
            );
        }
        // Already validated sessions skip the form (1.09 `m_ProcessLogonScreen`).
        if request.method == "GET" && request.cookie.contains("lphant_session=ok") {
            return redirect(&mut stream, "/WelcomePage.asp", None);
        }
        return respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_login(request.method == "POST"),
        );
    }

    if request.path == "/logout" {
        return redirect(
            &mut stream,
            "/login",
            Some("lphant_session=; Path=/; Max-Age=0"),
        );
    }

    if !authenticated {
        return redirect(&mut stream, "/login", None);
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
            if !link.is_empty() {
                let mut state = state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state.pending_links.push(link);
            }
        }
        return redirect(&mut stream, "/downloads", None);
    }

    if is_config_path(&request.path) && request.method == "POST" {
        let key = request_param(&request, &["key"]).unwrap_or_default();
        if !key.is_empty() {
            let value = request_param(&request, &["value"]).unwrap_or_default();
            let mut state = state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.set_config(key, value);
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

    let state = state
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut html = |body: String| respond(&mut stream, 200, "text/html; charset=utf-8", &body);
    if is_welcome_path(&request.path) {
        html(render_welcome(&state))
    } else if is_status_path(&request.path) {
        html(render_status(&state))
    } else if is_downloads_path(&request.path) {
        html(render_downloads(&state))
    } else if is_servers_path(&request.path) {
        html(render_servers(&state))
    } else if is_uploads_path(&request.path) {
        html(render_uploads(&state))
    } else if is_config_path(&request.path) {
        html(render_config(&state))
    } else if is_kad_path(&request.path) {
        html(render_kad(&state))
    } else if is_bittorrent_path(&request.path) {
        html(render_bittorrent(&state))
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
    let socket = {
        let state = state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.control_socket.clone()
    };
    let Some(socket) = socket else {
        // Foreground: queue the validated command; the REPL loop drains
        // it on its next iteration and renders the result on the terminal.
        let mut state = state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.pending_commands.push(command.clone());
        return redirect(stream, control_return_to(request, &command), None);
    };
    match forward_control_command(&socket, &command) {
        Ok(_) => redirect(stream, control_return_to(request, &command), None),
        Err(error) => respond(
            stream,
            502,
            "text/plain; charset=utf-8",
            &format!("control socket error: {error}\n"),
        ),
    }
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
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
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
            _ => {}
        }
    }
    if command.starts_with("bt ") {
        "/bittorrent"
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

/// Every page is reachable under its clean Rust name and its amuleweb name,
/// e.g. `/login` and `/LoginPage.asp` render the same template.
fn is_login_path(path: &str) -> bool {
    matches!(
        path,
        "/login" | "/LoginPage.asp" | "/LoginPage.html" | "/logon.asp"
    )
}

fn is_welcome_path(path: &str) -> bool {
    matches!(
        path,
        "/" | "/index.html" | "/WelcomePage.asp" | "/WelcomePage.html" | "/main.asp"
    )
}

fn is_downloads_path(path: &str) -> bool {
    matches!(
        path,
        "/downloads" | "/DownloadsPage.asp" | "/DownloadsPage.html"
    )
}

fn is_servers_path(path: &str) -> bool {
    matches!(path, "/servers" | "/ServersPage.asp" | "/ServersPage.html")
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

/// Inline page style shared by every template, lifted from the 1.09
/// `servers.asp`/`uploads.asp` `<STYLE>` blocks (Arial 11px, `#D4D0CB`
/// header cells with the bevelled borders).
const PAGE_STYLE: &str = "<style>\
TH{font-family:Arial,Helvetica,sans-serif;font-size:11px;color:#000000;background-color:#D4D0CB;border-top:1px solid #F1EFE2;border-right:1px solid #000000;border-bottom:1px solid #000000;border-left:1px solid #F1EFE2;}\
TD{font-family:Arial,Helvetica,sans-serif;font-size:11px;color:#000000;padding:2px 4px 0px 4px;}\
TR{background-color:#FFFFFF;}\
.normal{font-family:Arial,Helvetica,sans-serif;font-size:11px;color:#000000;}\
.active{font-weight:bold;}\
.toolbar{background-color:#d4d0cb;padding:4px;font-family:Arial,Helvetica,sans-serif;font-size:11px;}\
BODY{background-color:#FFFFFF;margin:0px;font-family:Arial,Helvetica,sans-serif;}\
</style>";

/// Common amuleweb chrome (3.51 WelcomePage resume bar): toolbar nav to every
/// page under its `.asp` name, on the `#d4d0cb` background of the 1.09
/// templates. `refresh` mirrors the auto-reload `<meta>` of the 1.09
/// `status.asp` (20 s) and `uploads.asp` (30 s) templates.
fn page_shell(title: &str, active: &str, refresh: Option<(u32, &str)>, content: &str) -> String {
    let links = [
        ("/WelcomePage.asp", "Home"),
        ("/DownloadsPage.asp", "Downloads"),
        ("/ServersPage.asp", "Servers"),
        ("/UploadsPage.asp", "Uploads"),
        ("/StatusPage.asp", "Status"),
        ("/KadPage.asp", "Kad"),
        ("/BittorrentPage.asp", "BitTorrent"),
        ("/ConfigurationPage.asp", "Config"),
        ("/logout", "Logout"),
    ];
    let nav = links
        .iter()
        .map(|(href, label)| {
            let class = if *label == active {
                "normal active"
            } else {
                "normal"
            };
            format!("<a href=\"{href}\" class=\"{class}\">{label}</a>")
        })
        .collect::<Vec<_>>()
        .join(" | ");
    let refresh_meta = match refresh {
        Some((seconds, url)) => {
            format!("<meta http-equiv=\"Refresh\" content=\"{seconds};URL={url}\">")
        }
        None => String::new(),
    };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title>{refresh_meta}{PAGE_STYLE}</head>\
         <body><p class=\"toolbar\">{nav}</p>{content}</body></html>",
        escape(title)
    )
}

/// 1.09 `logon.asp` / 3.51 `LoginPage.asp`: centred form on `#d4d0cb`
/// posting `Password` to `/LoginPage.asp`.
fn render_login(error: bool) -> String {
    let message = if error {
        "<p style=\"color:red\">wrong password</p>"
    } else {
        ""
    };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Login</title>{PAGE_STYLE}</head>\
         <body bgcolor=\"#d4d0cb\"><center><h1>lphant login</h1>{message}\
         <form method=\"post\" action=\"/LoginPage.asp\">\
         <label>Password: <input type=\"password\" name=\"Password\" autofocus></label>\
         <button type=\"submit\">login</button></form></center></body></html>"
    )
}

/// One `POST /control` button form (hidden structured fields).
fn control_form(action: &str, index: usize, return_to: &str, label: &str) -> String {
    format!(
        "<form method=\"post\" action=\"/control\" class=\"control\">\
         <input type=\"hidden\" name=\"action\" value=\"{action}\">\
         <input type=\"hidden\" name=\"index\" value=\"{index}\">\
         <input type=\"hidden\" name=\"return_to\" value=\"{return_to}\">\
         <button type=\"submit\">{label}</button></form>"
    )
}

/// `stop`/`resume`/`cancel` buttons for the download at `index`.
fn download_controls(index: usize) -> String {
    format!(
        "{} {} {}",
        control_form("stop", index, "/downloads", "stop"),
        control_form("resume", index, "/downloads", "resume"),
        control_form("cancel", index, "/downloads", "cancel")
    )
}

/// `bt pause`/`bt resume`/`bt remove` buttons for torrent `id`.
fn bt_controls(id: usize) -> String {
    format!(
        "{} {} {}",
        control_form("bt-pause", id, "/bittorrent", "pause"),
        control_form("bt-resume", id, "/bittorrent", "resume"),
        control_form("bt-remove", id, "/bittorrent", "remove")
    )
}

/// Foreground notice paragraph (empty in daemon mode).
fn control_notice(_state: &WebState) -> String {
    String::new()
}

fn render_addlink_form() -> &'static str {
    "<form method=\"post\" action=\"/addlink\">\
     <input type=\"hidden\" name=\"op\" value=\"addelink\">\
     <input name=\"elink\" size=\"60\" placeholder=\"ed2k://|file|...\">\
     <button type=\"submit\">add link</button></form>"
}

/// 3.51 `WelcomePage` (`<title>Home</title>`): resume counts for the
/// downloads/servers/uploads sections plus the addlink form.
fn render_welcome(state: &WebState) -> String {
    let content = format!(
        "<h1>lphant {}</h1>\
         <ul>\
         <li><a href=\"/DownloadsPage.asp\">Downloads</a> ({})</li>\
         <li><a href=\"/ServersPage.asp\">Servers</a> ({})</li>\
         <li><a href=\"/UploadsPage.asp\">Uploads</a> ({})</li>\
         <li><a href=\"/StatusPage.asp\">Status</a></li>\
         <li><a href=\"/KadPage.asp\">Kad</a> ({})</li>\
         <li><a href=\"/BittorrentPage.asp\">BitTorrent</a> ({})</li>\
         <li><a href=\"/ConfigurationPage.asp\">Config</a></li>\
         <li><a href=\"/logout\">Logout</a></li>\
         </ul>\
         {}",
        escape(&state.version),
        state.downloads.len(),
        state.servers.len(),
        state.uploads.len(),
        state.kad.as_ref().map(|kad| kad.nodes).unwrap_or(0),
        state.bittorrent.len(),
        render_addlink_form()
    );
    page_shell("Home", "Home", None, &content)
}

fn render_status(state: &WebState) -> String {
    let kad = match &state.kad {
        Some(row) => format!("{} nodes", row.nodes),
        None => "disabled".to_string(),
    };
    let content = format!(
        "<h1>status</h1><p>version: {}</p><p>downloads: {}</p><p>servers: {}</p><p>uploads: {}</p><p>kad: {}</p><p>bittorrent: {} torrents</p>",
        escape(&state.version),
        state.downloads.len(),
        state.servers.len(),
        state.uploads.len(),
        escape(&kad),
        state.bittorrent.len()
    );
    page_shell("Status", "Status", Some((20, "/StatusPage.asp")), &content)
}

fn render_downloads(state: &WebState) -> String {
    let controls = state.control_enabled();
    let mut rows = String::new();
    for (index, download) in state.downloads.iter().enumerate() {
        let actions = if controls {
            format!("<td>{}</td>", download_controls(index))
        } else {
            String::new()
        };
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} ({} / {})</td><td>{}</td>{actions}</tr>",
            escape(&download.name),
            download.size,
            percent(download.progress, download.size),
            download.progress,
            download.size,
            speed_label(download.speed)
        ));
    }
    let (header, colspan) = if controls {
        (
            "<tr><th>name</th><th>size</th><th>progress</th><th>speed</th><th>controls</th></tr>",
            5,
        )
    } else {
        (
            "<tr><th>name</th><th>size</th><th>progress</th><th>speed</th></tr>",
            4,
        )
    };
    if rows.is_empty() {
        rows.push_str(&format!("<tr><td colspan=\"{colspan}\">(none)</td></tr>"));
    }
    let form = render_addlink_form();
    let notice = control_notice(state);
    let content =
        format!("<h1>downloads</h1>{notice}{form}<table border=\"1\">{header}{rows}</table>");
    page_shell("Downloads", "Downloads", None, &content)
}

fn render_servers(state: &WebState) -> String {
    let mut rows = String::new();
    for server in &state.servers {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(&server.name),
            escape(&server.address),
            server.users,
            server.files
        ));
    }
    let content = format!(
        "<h1>servers</h1><table border=\"1\"><tr><th>name</th><th>address</th><th>users</th><th>files</th></tr>{rows}</table>"
    );
    page_shell("Servers", "Servers", None, &content)
}

fn render_uploads(state: &WebState) -> String {
    let mut rows = String::new();
    for upload in &state.uploads {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(&upload.peer_name),
            upload.requested,
            upload.granted,
            escape(&upload.status)
        ));
    }
    if rows.is_empty() {
        rows.push_str("<tr><td colspan=\"5\">(none)</td></tr>");
    }
    let content = format!(
        "<h1>uploads</h1><table border=\"1\">\
         <tr><th>peer</th><th>requested</th><th>granted</th><th>status</th></tr>{rows}</table>"
    );
    page_shell(
        "Uploads",
        "Uploads",
        Some((30, "/UploadsPage.asp")),
        &content,
    )
}

fn render_kad(state: &WebState) -> String {
    let content = match &state.kad {
        Some(row) => {
            if let Some(error) = &row.error {
                format!(
                    "<h1>kad</h1><p style=\"color:red\">error: {}</p>",
                    escape(error)
                )
            } else {
                format!(
                    "<h1>kad</h1><table border=\"1\">\
                     <tr><th>listening</th><td>{}</td></tr>\
                     <tr><th>node id</th><td>{}</td></tr>\
                     <tr><th>nodes</th><td>{}</td></tr>\
                     <tr><th>value keys</th><td>{}</td></tr></table>",
                    escape(&row.addr),
                    escape(&row.id),
                    row.nodes,
                    row.value_keys
                )
            }
        }
        None => "<h1>kad</h1><p>disabled (start lphant-engine with --kad-port)</p>".to_string(),
    };
    page_shell("Kad", "Kad", Some((20, "/KadPage.asp")), &content)
}

fn render_bt_add_form() -> &'static str {
    "<form method=\"post\" action=\"/control\">\
     <input type=\"hidden\" name=\"action\" value=\"bt-add\">\
     <input type=\"hidden\" name=\"return_to\" value=\"/bittorrent\">\
     <input name=\"target\" size=\"60\" placeholder=\"magnet:... or .torrent path\">\
     <button type=\"submit\">add torrent</button></form>"
}

fn render_bittorrent(state: &WebState) -> String {
    let controls = state.control_enabled();
    let mut rows = String::new();
    for torrent in &state.bittorrent {
        let actions = if controls {
            format!("<td>{}</td>", bt_controls(torrent.id))
        } else {
            String::new()
        };
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} ({} / {})</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td>{actions}</tr>",
            torrent.id,
            escape(&torrent.name),
            percent(torrent.progress_bytes, torrent.total_bytes),
            torrent.progress_bytes,
            torrent.total_bytes,
            torrent.uploaded_bytes,
            escape(&torrent.state),
            torrent.download_bytes_per_sec,
            torrent.upload_bytes_per_sec
        ));
    }
    let (header, colspan) = if controls {
        (
            "<tr><th>id</th><th>name</th><th>progress</th><th>uploaded</th><th>state</th><th>down B/s</th><th>up B/s</th><th>controls</th></tr>",
            8,
        )
    } else {
        (
            "<tr><th>id</th><th>name</th><th>progress</th><th>uploaded</th><th>state</th><th>down B/s</th><th>up B/s</th></tr>",
            7,
        )
    };
    if rows.is_empty() {
        rows.push_str(&format!("<tr><td colspan=\"{colspan}\">(none)</td></tr>"));
    }
    let notice = control_notice(state);
    let add_form = if controls { render_bt_add_form() } else { "" };
    let content =
        format!("<h1>bittorrent</h1>{notice}{add_form}<table border=\"1\">{header}{rows}</table>");
    page_shell(
        "BitTorrent",
        "BitTorrent",
        Some((20, "/BittorrentPage.asp")),
        &content,
    )
}

fn render_config(state: &WebState) -> String {
    let mut rows = String::new();
    for (key, value) in &state.config {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td></tr>",
            escape(key),
            escape(value)
        ));
    }
    if rows.is_empty() {
        rows.push_str("<tr><td colspan=\"2\">(none)</td></tr>");
    }
    let content = format!(
        "<h1>config</h1>\
         <form method=\"post\" action=\"/config\">\
         <input name=\"key\" size=\"30\" placeholder=\"key\">\
         <input name=\"value\" size=\"30\" placeholder=\"value\">\
         <button type=\"submit\">save</button></form>\
         <table border=\"1\"><tr><th>key</th><th>value</th></tr>{rows}</table>"
    );
    page_shell("Configuration", "Config", None, &content)
}

fn render_json(state: &WebState) -> String {
    let downloads: Vec<String> = state
        .downloads
        .iter()
        .map(|download| {
            format!(
                "{{\"name\":\"{}\",\"size\":{},\"progress\":{},\"speed\":{}}}",
                escape_json(&download.name),
                download.size,
                download.progress,
                download.speed
            )
        })
        .collect();
    let servers: Vec<String> = state
        .servers
        .iter()
        .map(|server| {
            format!(
                "{{\"name\":\"{}\",\"address\":\"{}\",\"users\":{},\"files\":{}}}",
                escape_json(&server.name),
                escape_json(&server.address),
                server.users,
                server.files
            )
        })
        .collect();

    let uploads: Vec<String> = state
        .uploads
        .iter()
        .map(|upload| {
            format!(
                "{{\"peer_name\":\"{}\",\"requested\":{},\"granted\":{},\"status\":\"{}\"}}",
                escape_json(&upload.peer_name),
                upload.requested,
                upload.granted,
                escape_json(&upload.status)
            )
        })
        .collect();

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

    format!(
        "{{\"version\":\"{}\",\"downloads\":[{}],\"servers\":[{}],\"uploads\":[{}],\"kad\":{},\"bittorrent\":[{}]}}",
        escape_json(&state.version),
        downloads.join(","),
        servers.join(","),
        uploads.join(","),
        kad,
        bittorrent.join(",")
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
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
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
            });
            state.servers.push(ServerRow {
                name: "Razorback 2.0".into(),
                address: "195.245.244.243:4661".into(),
                users: 1000,
                files: 2000,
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
        assert!(response.contains("Set-Cookie: lphant_session=ok"));

        let response = http_request(address, "GET", "/", Some("lphant_session=ok"), "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));

        let response = http_request(
            address,
            "POST",
            "/addlink",
            Some("lphant_session=ok"),
            "elink=ed2k%3A%2F%2F%7Cfile%7Ca%7C1%7CH%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));

        let response = http_request(address, "GET", "/downloads", Some("lphant_session=ok"), "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().pending_links,
            vec!["ed2k://|file|a|1|H|/".to_string()]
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
            });
            state.downloads.push(DownloadRow {
                name: "a<b>.iso".into(),
                size: 0,
                progress: 0,
                speed: 0,
            });
        }

        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/downloads", None, "");
        worker.join().unwrap().unwrap();

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        // Integrated addlink form posting to /addlink with the elink field.
        assert!(response.contains("<form method=\"post\" action=\"/addlink\">"));
        assert!(response.contains("name=\"elink\""));
        assert!(response.contains("add link"));
        // Listing table: name / size / progress columns.
        assert!(response.contains("<th>name</th><th>size</th><th>progress</th>"));
        assert!(response.contains("<td>file.bin</td><td>200</td><td>25.0% (50 / 200)</td>"));
        // Zero-size download renders 100% and the name is HTML-escaped.
        assert!(response.contains("<td>a&lt;b&gt;.iso</td><td>0</td><td>100% (0 / 0)</td>"));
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
        assert!(response.contains("<tr><td colspan=\"5\">(none)</td></tr>"));
    }

    #[test]
    fn config_post_changes_a_key_and_renders() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.config = vec![
                ("MaxConnections".into(), "140".into()),
                ("Language".into(), "en-US".into()),
            ];
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..5 {
                let _ = server.serve_once();
            }
        });

        // The config page renders an editable form and the current values.
        let response = http_request(address, "GET", "/config", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<form method=\"post\" action=\"/config\">"));
        assert!(response.contains("name=\"key\""));
        assert!(response.contains("name=\"value\""));
        assert!(response.contains("<td>MaxConnections</td><td>140</td>"));
        assert!(response.contains("<td>Language</td><td>en-US</td>"));

        // Changing an existing key redirects back to /config.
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

        let response = http_request(address, "GET", "/config", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<td>MaxConnections</td><td>200</td>"));
        assert!(response.contains("<td>WebInterfacePort</td><td>4711</td>"));
        assert!(response.contains("<td>Language</td><td>en-US</td>"));
        assert!(!response.contains("<td>140</td>"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().config,
            vec![
                ("MaxConnections".to_string(), "200".to_string()),
                ("Language".to_string(), "en-US".to_string()),
                ("WebInterfacePort".to_string(), "4711".to_string()),
            ]
        );
    }

    #[test]
    fn config_post_requires_login() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let state = server.state();
        {
            let mut state = state.write().unwrap();
            state.password = Some(lphant_core::md5::md5_hex(b"secret"));
            state.config = vec![("Language".into(), "en-US".into())];
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let _ = server.serve_once();
            }
        });

        // Without the session cookie the POST never reaches the handler.
        let response = http_request(address, "POST", "/config", None, "key=Language&value=es");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /login"));
        assert_eq!(
            state.read().unwrap().config,
            vec![("Language".to_string(), "en-US".to_string())]
        );

        let response = http_request(
            address,
            "POST",
            "/config",
            Some("lphant_session=ok"),
            "key=Language&value=es-ES",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /config"));

        let response = http_request(address, "GET", "/config", Some("lphant_session=ok"), "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<td>Language</td><td>es-ES</td>"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().config,
            vec![("Language".to_string(), "es-ES".to_string())]
        );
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
            });
            state.uploads.push(UploadRow {
                peer_name: "a<b>".into(),
                requested: 5_000,
                granted: 250,
                status: "uploading".into(),
            });
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let _ = server.serve_once();
            }
        });

        let response = http_request(address, "GET", "/uploads", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<th>peer</th><th>requested</th><th>granted</th><th>status</th>"));
        assert!(response.contains("<td>peer-1</td><td>1000</td><td>0</td><td>waiting</td>"));
        assert!(response.contains("<td>a&lt;b&gt;</td><td>5000</td><td>250</td><td>uploading</td>"));

        let response = http_request(address, "GET", "/api/status", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains(
            "\"uploads\":[{\"peer_name\":\"peer-1\",\"requested\":1000,\"granted\":0,\"status\":\"waiting\"}"
        ));

        let response = http_request(address, "GET", "/status", None, "");
        assert!(response.contains("<p>uploads: 2</p>"));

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
        assert!(response.contains("<tr><td colspan=\"5\">(none)</td></tr>"));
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
            });
            state.servers.push(ServerRow {
                name: "Razorback 2.0".into(),
                address: "195.245.244.243:4661".into(),
                users: 1000,
                files: 2000,
            });
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..9 {
                let _ = server.serve_once();
            }
        });

        // 3.51 LoginPage.asp (and its clean `/login` alias): same template,
        // posting `Password` to `/LoginPage.asp`, on the 1.09 `#d4d0cb` ground.
        for path in ["/LoginPage.asp", "/login"] {
            let response = http_request(address, "GET", path, None, "");
            assert!(
                response.starts_with("HTTP/1.1 200 OK"),
                "{path}: {response}"
            );
            assert!(
                response.contains("<title>Login</title>"),
                "{path}: {response}"
            );
            assert!(
                response.contains("<form method=\"post\" action=\"/LoginPage.asp\">"),
                "{path}: {response}"
            );
            assert!(response.contains("name=\"Password\""), "{path}: {response}");
            assert!(
                response.contains("bgcolor=\"#d4d0cb\""),
                "{path}: {response}"
            );
        }

        // Wrong password re-renders the form with an error, without a cookie.
        let response = http_request(address, "POST", "/LoginPage.asp", None, "Password=wrong");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("wrong password"));
        assert!(!response.contains("Set-Cookie: lphant_session=ok"));

        // Correct password (3.51 field name) -> 302 to the welcome page.
        let response = http_request(address, "POST", "/LoginPage.asp", None, "Password=secret");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /WelcomePage.asp"));
        assert!(response.contains("Set-Cookie: lphant_session=ok"));

        // 3.51 WelcomePage: `<title>Home</title>`, amuleweb nav, real counts.
        for path in ["/WelcomePage.asp", "/WelcomePage.html"] {
            let response = http_request(address, "GET", path, Some("lphant_session=ok"), "");
            assert!(
                response.starts_with("HTTP/1.1 200 OK"),
                "{path}: {response}"
            );
            assert!(
                response.contains("<title>Home</title>"),
                "{path}: {response}"
            );
            assert!(
                response.contains("<a href=\"/WelcomePage.asp\" class=\"normal active\">Home</a>"),
                "{path}: {response}"
            );
            assert!(
                response.contains("<a href=\"/DownloadsPage.asp\""),
                "{path}: {response}"
            );
            assert!(
                response.contains("<a href=\"/ConfigurationPage.asp\""),
                "{path}: {response}"
            );
            assert!(
                response.contains("<a href=\"/DownloadsPage.asp\">Downloads</a> (1)"),
                "{path}: {response}"
            );
        }

        // Unauthenticated .asp pages bounce to the login form, like `/`.
        let response = http_request(address, "GET", "/DownloadsPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /login"));

        // 1.09 logon: `GET /logon.asp?psw=...` also validates.
        let response = http_request(address, "GET", "/logon.asp?psw=secret", None, "");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /WelcomePage.asp"));
        assert!(response.contains("Set-Cookie: lphant_session=ok"));

        // An already validated session is taken straight to the welcome page.
        let response = http_request(address, "GET", "/login", Some("lphant_session=ok"), "");
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /WelcomePage.asp"));

        worker.join().unwrap();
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
            });
            state.servers.push(ServerRow {
                name: "Razorback 2.0".into(),
                address: "195.245.244.243:4661".into(),
                users: 1000,
                files: 2000,
            });
            state.uploads.push(UploadRow {
                peer_name: "peer-1".into(),
                requested: 1_000,
                granted: 250,
                status: "uploading".into(),
            });
            state.config = vec![("Language".into(), "en-US".into())];
        }

        let worker = std::thread::spawn(move || {
            for _ in 0..7 {
                let _ = server.serve_once();
            }
        });

        // DownloadsPage.asp: title, active nav, addlink form (with the 3.51
        // `op=addelink` marker) and the seeded row.
        let response = http_request(address, "GET", "/DownloadsPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Downloads</title>"));
        assert!(response
            .contains("<a href=\"/DownloadsPage.asp\" class=\"normal active\">Downloads</a>"));
        assert!(response.contains("<input type=\"hidden\" name=\"op\" value=\"addelink\">"));
        assert!(response.contains("<td>file.bin</td><td>200</td><td>25.0% (50 / 200)</td>"));

        // ServersPage.asp renders the seeded server row.
        let response = http_request(address, "GET", "/ServersPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Servers</title>"));
        assert!(response.contains(
            "<td>Razorback 2.0</td><td>195.245.244.243:4661</td><td>1000</td><td>2000</td>"
        ));

        // UploadsPage.asp auto-refreshes every 30 s (1.09 `uploads.asp`).
        let response = http_request(address, "GET", "/UploadsPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Uploads</title>"));
        assert!(
            response.contains("<meta http-equiv=\"Refresh\" content=\"30;URL=/UploadsPage.asp\">")
        );
        assert!(response.contains("<td>peer-1</td><td>1000</td><td>250</td><td>uploading</td>"));

        // ConfigurationPage.asp renders the editable config state.
        let response = http_request(address, "GET", "/ConfigurationPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Configuration</title>"));
        assert!(response.contains("<form method=\"post\" action=\"/config\">"));
        assert!(response.contains("<td>Language</td><td>en-US</td>"));

        // StatusPage.asp auto-refreshes every 20 s (1.09 `status.asp`).
        let response = http_request(address, "GET", "/StatusPage.asp", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<title>Status</title>"));
        assert!(
            response.contains("<meta http-equiv=\"Refresh\" content=\"20;URL=/StatusPage.asp\">")
        );
        assert!(response.contains("<p>downloads: 1</p><p>servers: 1</p><p>uploads: 1</p>"));

        // The clean names keep rendering the same templates.
        let response = http_request(address, "GET", "/servers", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<td>Razorback 2.0</td>"));

        let response = http_request(address, "GET", "/config", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("<td>Language</td><td>en-US</td>"));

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
            "op=addelink&elink=ed2k%3A%2F%2F%7Cfile%7Ctest.txt%7C100%7CH%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));
        assert!(response.contains("Location: /downloads"));

        // 1.09 style: the same variables as a GET query string.
        let response = http_request(
            address,
            "GET",
            "/DownloadsPage.asp?op=addelink&elink=ed2k%3A%2F%2F%7Cfile%7Cb.txt%7C5%7CH2%7C%2F",
            None,
            "",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));

        // The clean form keeps working.
        let response = http_request(
            address,
            "POST",
            "/addlink",
            None,
            "op=addelink&elink=ed2k%3A%2F%2F%7Cc%7C1%7C%2F",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"));

        worker.join().unwrap();
        assert_eq!(
            state.read().unwrap().pending_links,
            vec![
                "ed2k://|file|test.txt|100|H|/".to_string(),
                "ed2k://|file|b.txt|5|H2|/".to_string(),
                "ed2k://|c|1|/".to_string(),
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
        for bad in [
            "",
            "setpass secret",
            "setconfig Evil 1",
            "shutdown",
            "exit",
            "download 1",
            "cancel",
            "cancel x",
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
            state.control_socket = Some(socket_path.clone());
            state.downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 100,
                progress: 10,
                speed: 0,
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
        let cookie = Some("lphant_session=ok");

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
