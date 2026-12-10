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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebState {
    pub version: String,
    pub downloads: Vec<DownloadRow>,
    pub servers: Vec<ServerRow>,
    pub uploads: Vec<UploadRow>,
    pub password: Option<String>,
    pub pending_links: Vec<String>,
    pub config: Vec<(String, String)>,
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

    if request.path == "/login" {
        if request.method == "POST" {
            let password = form_value(&request.body, "password").unwrap_or_default();
            if stored_password.as_deref() == Some(password.as_str()) {
                return redirect(
                    &mut stream,
                    "/",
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
        return respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_login(false),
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

    if request.path == "/addlink" && request.method == "POST" {
        if let Some(link) = form_value(&request.body, "elink") {
            if !link.is_empty() {
                let mut state = state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state.pending_links.push(link);
            }
        }
        return redirect(&mut stream, "/downloads", None);
    }

    if request.path == "/config" && request.method == "POST" {
        let key = form_value(&request.body, "key").unwrap_or_default();
        if !key.is_empty() {
            let value = form_value(&request.body, "value").unwrap_or_default();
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
    match request.path.as_str() {
        "/" | "/index.html" => respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_index(&state),
        ),
        "/status" => respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_status(&state),
        ),
        "/downloads" => respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_downloads(&state),
        ),
        "/servers" => respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_servers(&state),
        ),
        "/uploads" => respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_uploads(&state),
        ),
        "/config" => respond(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            &render_config(&state),
        ),
        "/api/status" => respond(
            &mut stream,
            200,
            "application/json; charset=utf-8",
            &render_json(&state),
        ),
        _ => respond(&mut stream, 404, "text/plain; charset=utf-8", "not found"),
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
    let (path, _query) = match target.split_once('?') {
        Some((path, query)) => (path, query),
        None => (target, ""),
    };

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
        cookie,
        body,
    }))
}

fn form_value(body: &[u8], key: &str) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    for pair in text.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if url_decode(name) == key {
            return Some(url_decode(value));
        }
    }
    None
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

fn render_login(error: bool) -> String {
    let message = if error {
        "<p style=\"color:red\">wrong password</p>"
    } else {
        ""
    };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>login</title></head>\
         <body><h1>lphant login</h1>{message}\
         <form method=\"post\" action=\"/login\">\
         <input type=\"password\" name=\"password\" autofocus>\
         <button type=\"submit\">login</button></form></body></html>"
    )
}

fn render_addlink_form() -> &'static str {
    "<form method=\"post\" action=\"/addlink\">\
     <input name=\"elink\" size=\"60\" placeholder=\"ed2k://|file|...\">\
     <button type=\"submit\">add link</button></form>"
}

fn render_index(state: &WebState) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>lphant</title></head>\
         <body><h1>lphant {}</h1>\
         <ul>\
         <li><a href=\"/status\">status</a></li>\
         <li><a href=\"/downloads\">downloads ({})</a></li>\
         <li><a href=\"/servers\">servers ({})</a></li>\
         <li><a href=\"/uploads\">uploads ({})</a></li>\
         <li><a href=\"/config\">config</a></li>\
         <li><a href=\"/logout\">logout</a></li>\
         </ul>\
         {}\
         </body></html>",
        escape(&state.version),
        state.downloads.len(),
        state.servers.len(),
        state.uploads.len(),
        render_addlink_form()
    )
}

fn render_status(state: &WebState) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>status</title></head>\
         <body><h1>status</h1><p>version: {}</p><p>downloads: {}</p><p>servers: {}</p><p>uploads: {}</p>\
         <p><a href=\"/\">home</a></p></body></html>",
        escape(&state.version),
        state.downloads.len(),
        state.servers.len(),
        state.uploads.len()
    )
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
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>downloads</title></head>\
         <body><h1>downloads</h1>{form}<table border=\"1\">\
         <tr><th>name</th><th>size</th><th>progress</th></tr>{rows}</table>\
         <p><a href=\"/\">home</a></p></body></html>"
    )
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
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>servers</title></head>\
         <body><h1>servers</h1><table border=\"1\"><tr><th>name</th><th>address</th><th>users</th><th>files</th></tr>{rows}</table>\
         <p><a href=\"/\">home</a></p></body></html>"
    )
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
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>uploads</title></head>\
         <body><h1>uploads</h1><table border=\"1\">\
         <tr><th>peer</th><th>requested</th><th>granted</th><th>status</th></tr>{rows}</table>\
         <p><a href=\"/\">home</a></p></body></html>"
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
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>config</title></head>\
         <body><h1>config</h1>\
         <form method=\"post\" action=\"/config\">\
         <input name=\"key\" size=\"30\" placeholder=\"key\">\
         <input name=\"value\" size=\"30\" placeholder=\"value\">\
         <button type=\"submit\">save</button></form>\
         <table border=\"1\"><tr><th>key</th><th>value</th></tr>{rows}</table>\
         <p><a href=\"/\">home</a></p></body></html>"
    )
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

    format!(
        "{{\"version\":\"{}\",\"downloads\":[{}],\"servers\":[{}],\"uploads\":[{}]}}",
        escape_json(&state.version),
        downloads.join(","),
        servers.join(","),
        uploads.join(",")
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
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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
        state.write().unwrap().password = Some("secret".into());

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
            state.password = Some("secret".into());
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
    fn returns_404() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_request(address, "GET", "/nope", None, "");
        worker.join().unwrap().unwrap();
        assert!(response.starts_with("HTTP/1.1 404"));
    }
}
