use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadRow {
    pub name: String,
    pub size: u64,
    pub progress: u64,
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
    let request = match read_request(&mut stream) {
        Ok(Some(request)) => request,
        Ok(None) => return Ok(()),
        Err(error) => return Err(error),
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

fn read_request(stream: &mut TcpStream) -> io::Result<Option<Request>> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(None);
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let target = parts.next().unwrap_or("/");
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, query),
        None => (target, ""),
    };
    let query = query.to_string();

    let mut content_length = 0usize;
    let mut cookie = String::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header == "\r\n" || header == "\n" {
            break;
        }
        let lower = header.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            content_length = value.trim().parse().unwrap_or(0);
        } else if lower.starts_with("cookie:") {
            cookie = header["cookie:".len()..].trim().to_string();
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }

    Ok(Some(Request {
        method,
        path: path.to_string(),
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
                if let Ok(byte) = u8::from_str_radix(&value[index + 1..index + 3], 16) {
                    out.push(byte);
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
        404 => "Not Found",
        405 => "Method Not Allowed",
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
    let mut rows = String::new();
    for download in &state.downloads {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} ({} / {})</td></tr>",
            escape(&download.name),
            download.size,
            percent(download.progress, download.size),
            download.progress,
            download.size
        ));
    }
    if rows.is_empty() {
        rows.push_str("<tr><td colspan=\"3\">(none)</td></tr>");
    }
    let form = render_addlink_form();
    let content = format!(
        "<h1>downloads</h1>{form}<table border=\"1\">\
         <tr><th>name</th><th>size</th><th>progress</th></tr>{rows}</table>"
    );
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
        rows.push_str("<tr><td colspan=\"4\">(none)</td></tr>");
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

fn render_bittorrent(state: &WebState) -> String {
    let mut rows = String::new();
    for torrent in &state.bittorrent {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} ({} / {})</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            torrent.id,
            escape(&torrent.name),
            percent(torrent.progress_bytes, torrent.total_bytes),
            torrent.progress_bytes,
            torrent.total_bytes,
            escape(&torrent.state),
            torrent.download_bytes_per_sec,
            torrent.upload_bytes_per_sec
        ));
    }
    if rows.is_empty() {
        rows.push_str("<tr><td colspan=\"6\">(none)</td></tr>");
    }
    let content = format!(
        "<h1>bittorrent</h1><table border=\"1\">\
         <tr><th>id</th><th>name</th><th>progress</th><th>state</th><th>down B/s</th><th>up B/s</th></tr>{rows}</table>"
    );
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
                "{{\"name\":\"{}\",\"size\":{},\"progress\":{}}}",
                escape_json(&download.name),
                download.size,
                download.progress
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
                "{{\"id\":{},\"name\":\"{}\",\"state\":\"{}\",\"progress_bytes\":{},\"total_bytes\":{},\"info_hash\":\"{}\",\"finished\":{}}}",
                torrent.id,
                escape_json(&torrent.name),
                escape_json(&torrent.state),
                torrent.progress_bytes,
                torrent.total_bytes,
                escape_json(&torrent.info_hash),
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
            });
            state.downloads.push(DownloadRow {
                name: "a<b>.iso".into(),
                size: 0,
                progress: 0,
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
        assert!(response.contains("<td>live</td>"));

        let response = http_request(address, "GET", "/api/status", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("\"kad\":{\"addr\":\"0.0.0.0:4672\""));
        assert!(response.contains("\"bittorrent\":[{\"id\":0,\"name\":\"payload.bin\""));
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
        assert!(response.contains("<tr><td colspan=\"3\">(none)</td></tr>"));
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
        assert!(response.contains("<tr><td colspan=\"4\">(none)</td></tr>"));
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
    fn returns_404() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/nope", None, "");
        worker.join().unwrap().unwrap();
        assert!(response.starts_with("HTTP/1.1 404"));
    }
}
