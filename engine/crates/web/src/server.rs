use std::io::{self, BufRead, BufReader, Write};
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebState {
    pub version: String,
    pub downloads: Vec<DownloadRow>,
    pub servers: Vec<ServerRow>,
}

impl Default for WebState {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            downloads: Vec::new(),
            servers: Vec::new(),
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

    /// Accepts and serves exactly one connection (useful for tests).
    pub fn serve_once(&self) -> io::Result<()> {
        let (stream, _) = self.listener.accept()?;
        handle_connection(stream, &self.state)
    }

    /// Serves connections forever, one thread per connection.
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

pub fn handle_connection(mut stream: TcpStream, state: &Arc<RwLock<WebState>>) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header == "\r\n" || header == "\n" {
            break;
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/").split('?').next().unwrap_or("/");

    if method != "GET" {
        return respond(
            &mut stream,
            405,
            "text/plain; charset=utf-8",
            "method not allowed",
        );
    }

    let state = state
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match path {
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
        "/api/status" => respond(
            &mut stream,
            200,
            "application/json; charset=utf-8",
            &render_json(&state),
        ),
        _ => respond(&mut stream, 404, "text/plain; charset=utf-8", "not found"),
    }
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

fn render_index(state: &WebState) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>lphant</title></head>\
         <body><h1>lphant {}</h1>\
         <ul>\
         <li><a href=\"/status\">status</a></li>\
         <li><a href=\"/downloads\">downloads ({})</a></li>\
         <li><a href=\"/servers\">servers ({})</a></li>\
         <li><a href=\"/api/status\">api/status</a></li>\
         </ul></body></html>",
        escape(&state.version),
        state.downloads.len(),
        state.servers.len()
    )
}

fn render_status(state: &WebState) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>status</title></head>\
         <body><h1>status</h1><p>version: {}</p><p>downloads: {}</p><p>servers: {}</p>\
         <p><a href=\"/\">home</a></p></body></html>",
        escape(&state.version),
        state.downloads.len(),
        state.servers.len()
    )
}

fn render_downloads(state: &WebState) -> String {
    let mut rows = String::new();
    for download in &state.downloads {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{} / {}</td></tr>",
            escape(&download.name),
            percent(download.progress, download.size),
            download.progress,
            download.size
        ));
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>downloads</title></head>\
         <body><h1>downloads</h1><table border=\"1\"><tr><th>name</th><th>progress</th><th>bytes</th></tr>{rows}</table>\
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

    format!(
        "{{\"version\":\"{}\",\"downloads\":[{}],\"servers\":[{}]}}",
        escape_json(&state.version),
        downloads.join(","),
        servers.join(",")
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
    use std::io::Read;

    fn http_get(address: SocketAddr, path: &str) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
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
        let response = http_get(address, "/api/status");
        worker.join().unwrap().unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("\"downloads\":[{\"name\":\"file.bin\""));
        assert!(response.contains("\"servers\":[{\"name\":\"Razorback 2.0\""));

        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        {
            let state = server.state();
            state.write().unwrap().downloads.push(DownloadRow {
                name: "file.bin".into(),
                size: 100,
                progress: 50,
            });
        }
        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_get(address, "/downloads");
        worker.join().unwrap().unwrap();
        assert!(response.contains("file.bin"));
        assert!(response.contains("50.0%"));
    }

    #[test]
    fn returns_404() {
        let server = WebServer::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || server.serve_once());
        let response = http_get(address, "/nope");
        worker.join().unwrap().unwrap();
        assert!(response.starts_with("HTTP/1.1 404"));
    }
}
