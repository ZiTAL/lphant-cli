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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        });
        state.uploads.push(UploadRow {
            peer_name: "peer-1".into(),
            requested: 1_000,
            granted: 250,
            speed: 0,
            status: "uploading".into(),
            network: Network::Kad,
        });
        state.config = vec![
            ("Language".into(), "en-US".into()),
            (
                "RemotePassword".into(),
                "5EBE2294ECD0E0F08EAB7690D2A6EE69".into(),
            ),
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
            "\"downloads\":[{\"name\":\"download.bin\",\"size\":100,\"progress\":50,\"speed\":7,\"network\":\"kad\",\"stopped\":false,\"peers_downloading\":0,\"peers_connected\":0,\"peers\":0,\"known_sources\":0,\"retry_pending\":false,\"error\":null}]"
        ));
    assert!(response.contains("\"servers\":[]"));
    assert!(response.contains(
            "\"uploads\":[{\"peer_name\":\"peer-1\",\"requested\":1000,\"granted\":250,\"speed\":0,\"status\":\"uploading\",\"network\":\"kad\"}]"
        ));
    assert!(response.contains("\"kad\":null"));
    assert!(response.contains("\"bittorrent\":[]"));
    assert!(response.contains("\"bt_dht\":null"));
    assert!(response.contains("\"bt_trackers_enabled\":false"));
    assert!(response.contains("\"bt_trackers\":[]"));
    // Config keys/values and search state are JSON-escaped.
    assert!(response.contains(r#""config":{"Language":"en-US","Weird":"a\"b\\c\n\t\u0001"}"#));
    assert!(!response.contains("5EBE2294ECD0E0F08EAB7690D2A6EE69"));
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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        });
        state.downloads.push(DownloadRow {
            name: "a<b>.iso".into(),
            size: 0,
            progress: 0,
            speed: 0,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        });
    }

    let worker = std::thread::spawn(move || server.serve_once());
    let response = http_request(address, "GET", "/downloads", None, "");
    worker.join().unwrap().unwrap();

    assert!(response.starts_with("HTTP/1.1 200 OK"));
    // Unified link form and torrent upload form.
    assert!(response.contains(
        "<form id=\"add-link-form\" class=\"quick-add-link\" method=\"post\" action=\"/add-link\">"
    ));
    assert!(response.contains("name=\"link\""));
    assert!(response.contains("<form id=\"bt-upload-form\" class=\"quick-add-upload\" method=\"post\" action=\"/bt-upload\">"));
    assert!(response.contains("type=\"file\""));
    assert!(response.contains(">Add</button>"));
    assert!(response.contains(">Upload</button>"));
    // Listing table: name / network / size / progress columns.
    assert!(response.contains("<tr><th class=\"details-cell\">Info</th><th>Name</th><th>Network</th><th class=\"num\">Size</th><th>Progress</th><th class=\"num\">Speed</th><th class=\"num\">Peers</th><th>Controls</th></tr>"));
    assert!(!response.contains("<th>Speed</th><th>Uploaded</th>"));
    assert!(response.contains("<td class=\"cell-name\" data-label=\"Name\">file.bin</td>"));
    assert!(response.contains(
        "<td class=\"cell-size num\" data-label=\"Size\" title=\"200 bytes\">200 B</td>"
    ));
    assert!(response.contains("<td class=\"cell-speed num download-speed\" data-label=\"Speed\" title=\"0 bytes/s\">0 B/s</td>"));
    assert!(response.contains(
            "aria-valuenow=\"25.0\" aria-valuetext=\"25.0% (50 B / 200 B)\"><span class=\"progress-fill\" style=\"width:25.0%\"></span>"
        ));
    assert!(response.contains(
            "<span class=\"progress-percent\">25.0%</span><span class=\"progress-bytes\" title=\"50 / 200 bytes\">50 B / 200 B</span>"
        ));
    // Zero-size download renders 100% and the name is HTML-escaped.
    assert!(response.contains("<td class=\"cell-name\" data-label=\"Name\">a&lt;b&gt;.iso</td>"));
    assert!(response.contains(
            "aria-valuenow=\"100.0\" aria-valuetext=\"100% (0 B / 0 B)\"><span class=\"progress-fill\" style=\"width:100.0%\"></span>"
        ));
}

#[test]
fn download_controls_reflect_state_without_state_column() {
    let state = WebState {
        downloads: vec![
            DownloadRow {
                name: "stopped.bin".into(),
                size: 100,
                progress: 25,
                speed: 0,
                network: Network::Ed2k,
                stopped: true,
                peers_downloading: 0,
                peers_connected: 0,
                error: None,
                known_sources: 0,
                retry_pending: false,
            },
            DownloadRow {
                name: "active.bin".into(),
                size: 100,
                progress: 25,
                speed: 10,
                network: Network::Kad,
                stopped: false,
                peers_downloading: 0,
                peers_connected: 0,
                error: None,
                known_sources: 0,
                retry_pending: false,
            },
            DownloadRow {
                name: "complete.bin".into(),
                size: 100,
                progress: 100,
                speed: 0,
                network: Network::Ed2k,
                stopped: false,
                peers_downloading: 0,
                peers_connected: 0,
                error: None,
                known_sources: 0,
                retry_pending: false,
            },
        ],
        ..WebState::default()
    };
    let html = render_home(&state);
    assert!(!html.contains("<th>State</th>"));
    assert!(!html.contains("state-badge"));
    let row_for = |name: &str| {
        html.split("<tr>")
            .find(|row| row.contains(name))
            .unwrap_or_else(|| panic!("missing row {name}"))
    };
    let stopped = row_for("stopped.bin");
    assert!(stopped.contains("aria-label=\"Resume\" title=\"Resume — stopped\">"));
    assert!(stopped.contains("aria-label=\"Stop\" title=\"Stop — already stopped\" disabled>"));
    assert!(stopped.contains("aria-label=\"Cancel\" title=\"Cancel download\">"));
    let active = row_for("active.bin");
    assert!(active.contains("aria-label=\"Resume\" title=\"Resume — already active\" disabled>"));
    assert!(active.contains("aria-label=\"Stop\" title=\"Stop — active\">"));
    let complete = row_for("complete.bin");
    assert!(complete.contains("aria-label=\"Resume\" title=\"Resume — completed\" disabled>"));
    assert!(complete.contains("aria-label=\"Stop\" title=\"Stop — completed\" disabled>"));
    assert!(complete.contains("aria-label=\"Cancel\" title=\"Cancel download\">"));
    let json = render_json(&state);
    assert!(json.contains("\"name\":\"stopped.bin\",\"size\":100,\"progress\":25,\"speed\":0,\"network\":\"ed2k\",\"stopped\":true,\"peers_downloading\":0,\"peers_connected\":0,\"peers\":0,\"known_sources\":0,\"retry_pending\":false,\"error\":null"));
    assert!(json.contains("\"name\":\"active.bin\",\"size\":100,\"progress\":25,\"speed\":10,\"network\":\"kad\",\"stopped\":false,\"peers_downloading\":0,\"peers_connected\":0,\"peers\":0,\"known_sources\":0,\"retry_pending\":false,\"error\":null"));
}

#[test]
fn download_ui_shows_downloading_over_connected_peers() {
    let state = WebState {
        downloads: vec![DownloadRow {
            name: "queued.bin".into(),
            size: 100,
            progress: 10,
            speed: 0,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 2,
            error: None,
            known_sources: 0,
            retry_pending: false,
        }],
        ..WebState::default()
    };
    let html = render_home(&state);
    assert!(html
        .contains("<span class=\"peer-count\" title=\"0 downloading / 2 connected\">0/2</span>"));
    assert!(!html.contains("progress-peers"));
    assert!(html.contains("<th class=\"num\">Peers</th>"));
    let json = render_json(&state);
    assert!(json.contains("\"peers_downloading\":0,\"peers_connected\":2,\"peers\":2"));
}

#[cfg(unix)]
#[test]
fn control_socket_timeout_allows_slow_replies() {
    use std::os::unix::net::UnixListener;
    assert_eq!(CONTROL_SOCKET_TIMEOUT, Duration::from_secs(30));
    let dir = std::env::temp_dir().join(format!(
        "lphant-web-control-timeout-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let socket_path = dir.join("control.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(&mut stream), &mut line);
        std::thread::sleep(Duration::from_millis(150));
        let _ = stream.write_all(b"queued\n");
    });
    let reply =
        forward_control_command_with_timeout(&socket_path, "download 0", Duration::from_secs(1))
            .unwrap();
    assert_eq!(reply, "queued\n");
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn concurrent_control_forwards_complete_with_retrying_io() {
    use std::os::unix::net::UnixListener;
    let dir = std::env::temp_dir().join(format!(
        "lphant-web-control-concurrent-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let socket_path = dir.join("control.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    let server = std::thread::spawn(move || {
        for _ in 0..8 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            let _ =
                std::io::BufRead::read_line(&mut std::io::BufReader::new(&mut stream), &mut line);
            std::thread::sleep(Duration::from_millis(60));
            let _ = stream.write_all(b"ok\n");
            let _ = stream.flush();
        }
    });
    let mut clients = Vec::new();
    for _ in 0..8 {
        let socket_path = socket_path.clone();
        clients.push(std::thread::spawn(move || {
            forward_control_command_with_timeout(&socket_path, "status", Duration::from_secs(2))
        }));
    }
    for client in clients {
        assert_eq!(client.join().unwrap().unwrap(), "ok\n");
    }
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn download_error_and_source_diagnostics_are_visible() {
    let state = WebState {
        downloads: vec![DownloadRow {
            name: "stalled.bin".into(),
            size: 100,
            progress: 0,
            speed: 0,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: Some("no <sources> yet".into()),
            known_sources: 3,
            retry_pending: true,
        }],
        ..WebState::default()
    };
    let html = render_home(&state);
    assert!(!html.contains("class=\"download-error\""));
    assert!(!html.contains("download.error"));
    assert!(!html.contains(".download-error{"));
    assert_eq!(html.matches("no &lt;sources&gt; yet").count(), 1);
    assert!(html.contains(
        "<dt>Error</dt><dd><span class=\"detail-error\">no &lt;sources&gt; yet</span></dd>"
    ));
    let json = render_json(&state);
    assert!(
        json.contains("\"known_sources\":3,\"retry_pending\":true,\"error\":\"no <sources> yet\"")
    );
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

            live_peers: 0,
            seeders: 0,
            connecting_peers: 0,
            queued_peers: 0,
            peers: Vec::new(),
        });
    }

    let worker = std::thread::spawn(move || {
        for _ in 0..3 {
            let _ = server.serve_once();
        }
    });

    let response = http_request(address, "GET", "/KadPage.asp", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("<title>Home</title>"));
    assert!(response.contains("<div class=\"quick-add\">"));
    assert!(!response.contains("Kad network"));

    let response = http_request(address, "GET", "/bittorrent", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("<td class=\"cell-name\" data-label=\"Name\">payload.bin</td>"));
    assert!(response.contains(
            "aria-valuenow=\"50.0\" aria-valuetext=\"50.0% (6 B / 12 B)\"><span class=\"progress-fill\" style=\"width:50.0%\"></span>"
        ));
    assert!(response.contains(
            "<span class=\"progress-percent\">50.0%</span><span class=\"progress-bytes\" title=\"6 / 12 bytes\">6 B / 12 B</span>"
        ));
    assert!(response.contains(
        "<td class=\"cell-meta num upload-speed\" data-label=\"Uploading\" title=\"8 bytes/s\">8 B/s</td>"
    ));
    assert!(response.contains(
        "<td class=\"cell-meta num\" data-label=\"File size\" title=\"12 bytes\">12 B</td>"
    ));
    assert!(response.contains("<td class=\"cell-meta\" data-label=\"Status\">Uploading</td>"));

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
    assert!(response.contains(
        "<form id=\"add-link-form\" class=\"quick-add-link\" method=\"post\" action=\"/add-link\">"
    ));
    assert!(response.contains("name=\"link\""));
    assert!(response.contains("<form id=\"bt-upload-form\" class=\"quick-add-upload\" method=\"post\" action=\"/bt-upload\">"));
    assert!(response.contains("<tr><td class=\"empty\" colspan=\"8\">Empty — add an eDonkey link or a torrent above.</td></tr>"));
}

#[test]
fn add_link_route_dispatches_ed2k_magnet_url_and_rejects_invalid() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    let worker = std::thread::spawn(move || {
        for _ in 0..7 {
            let _ = server.serve_once();
        }
    });
    let ed2k = "ed2k://|file|foo.bin|10|0123456789ABCDEF0123456789ABCDEF|/";
    let magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
    let url = "https://example.com/files/foo.torrent";
    for (body, expected_location) in [
        (format!("link={ed2k}"), "/"),
        (format!("link={magnet}"), "/"),
        (format!("link={url}"), "/"),
    ] {
        let response = http_request(address, "POST", "/add-link", None, &body);
        assert!(
            response.starts_with("HTTP/1.1 302 Found"),
            "{body}: {response}"
        );
        assert!(
            response.contains(&format!("Location: {expected_location}\r\n")),
            "{response}"
        );
    }
    for body in [
        "link=ftp%3A%2F%2Fexample.com%2Ffile",
        "link=ed2k%3A%2F%2Fbad",
        "link=magnet%3A%3Fxt%3Dbad%20space",
        "link=",
    ] {
        let response = http_request(address, "POST", "/add-link", None, body);
        assert!(response.starts_with("HTTP/1.1 400"), "{body}: {response}");
    }
    worker.join().unwrap();
    let state = state.read().unwrap();
    assert_eq!(
        state.pending_commands,
        vec![
            ed2k.to_string(),
            format!("bt add {magnet}"),
            format!("bt add {url}"),
        ]
    );
}

#[test]
fn bt_upload_route_validates_and_dispatches_torrent_file() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    let worker = std::thread::spawn(move || {
        for _ in 0..3 {
            let _ = server.serve_once();
        }
    });
    let empty = http_request(address, "POST", "/bt-upload", None, "");
    assert!(empty.starts_with("HTTP/1.1 400"), "{empty}");
    assert!(empty.contains("empty torrent file"), "{empty}");
    let invalid = http_raw_request(
        address,
        "POST",
        "/bt-upload",
        None,
        "application/octet-stream",
        b"not a torrent",
    );
    assert!(invalid.starts_with("HTTP/1.1 400"), "{invalid}");
    assert!(invalid.contains("invalid torrent file"), "{invalid}");

    let mut torrent = b"d4:infod6:lengthi4e4:name8:test.bin12:piece lengthi4e6:pieces20:".to_vec();
    torrent.extend_from_slice(&[0xAA; 20]);
    torrent.extend_from_slice(b"ee");
    let valid = http_raw_request(
        address,
        "POST",
        "/bt-upload",
        None,
        "application/octet-stream",
        &torrent,
    );
    assert!(valid.starts_with("HTTP/1.1 302 Found"), "{valid}");
    assert!(valid.contains("Location: /\r\n"), "{valid}");
    worker.join().unwrap();
    let state = state.read().unwrap();
    assert_eq!(state.pending_commands.len(), 1);
    let command = &state.pending_commands[0];
    let path = command.strip_prefix("bt add ").expect("bt add command");
    assert!(path.ends_with(".torrent"), "{path}");
    assert_eq!(std::fs::read(path).unwrap(), torrent);
    let _ = std::fs::remove_file(path);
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
            uploaded: 1536,
            edk_uploaded: 512,
            bt_uploaded: 1024,
        }];
        state.uploads.push(UploadRow {
            peer_name: "peer-1".into(),
            requested: 100,
            granted: 50,
            speed: 0,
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
    assert!(response.contains("Cache-Control: no-store"));
    assert!(response.contains("<title>Files</title>"));
    assert_nav(&response, "/files", "normal active", "Files");
    assert!(response.contains(
        "<span class=\"stat-label\">Shared files</span><strong class=\"shared-file-count\">1</strong>"
    ));
    assert!(response.contains("<div class=\"shared-folders\"><code>/tmp/Lphant/Downloads</code><code>/srv/share</code></div>"));
    assert!(response.contains("<table class=\"data-table files-table\">"));
    assert!(response.contains("class=\"file-hash\""));
    assert!(response.contains("class=\"file-path\""));
    assert!(response.contains("shared&lt;&amp;&gt;.bin"));
    assert!(response.contains("4152056eb61a3333d54aeb51bc442b8d"));
    assert!(response.contains("data-shared-priority"));
    assert!(response.contains("<option value=\"2\" selected>High</option>"));
    assert!(response.contains("shared-priority"));
    assert!(response.contains(
            "<thead><tr><th>#</th><th>Name</th><th class=\"num\">Size</th><th>Hash</th><th>Priority</th><th class=\"num\">Uploaded</th><th>Path</th></tr></thead>"
        ));
    assert!(!response.contains("<th>Uploading</th>"));
    assert!(!response.contains("<th>Waiting</th>"));
    assert!(!response.contains("Uploading peers"));
    assert!(response.contains("<td class=\"file-name\">shared&lt;&amp;&gt;.bin</td>"));
    assert!(response.contains("<td class=\"num\" title=\"123 bytes\">123 B</td>"));
    assert!(response.contains(
        "<tr data-shared-index=\"0\" data-shared-name=\"shared&lt;&amp;&gt;.bin\" data-shared-hash=\"4152056eb61a3333d54aeb51bc442b8d\">"
    ));
    assert!(response
        .contains("title=\"1536 bytes · eDonkey: 512 B · BitTorrent: 1.00 KB\">1.50 KB</td>"));
    assert!(response.contains(
        "<span class=\"stat-label\">Total size</span><strong class=\"shared-total-size\" title=\"123 bytes\">123 B</strong>"
    ));
    assert!(response.contains(
        "<span class=\"stat-label\">Shared files</span><strong class=\"shared-file-count\">1</strong>"
    ));
    assert!(response.contains("data-shared-index"));
    assert!(response.contains("refreshFiles(JSON.parse(event.data))"));
    assert!(response.contains(".shared-uploaded"));
    assert!(response.contains("select.setAttribute('data-current', priority)"));

    let response = http_request(address, "GET", "/api/status", None, "");
    assert!(response.contains(
            "\"shared\":[{\"name\":\"shared<&>.bin\",\"size\":123,\"hash\":\"4152056eb61a3333d54aeb51bc442b8d\",\"priority\":2,\"path\":\"/tmp/Lphant/Downloads/shared.bin\",\"uploading\":1,\"waiting\":2,\"uploaded\":1536,\"edk_uploaded\":512,\"bt_uploaded\":1024}]"
        ));
    worker.join().unwrap();

    let empty = render_files(&WebState::default());
    assert!(empty.contains("No shared files yet."));
    assert!(empty.contains("Files placed in Shared folders"));
    assert!(!empty.contains("<meta http-equiv=\"Refresh\""));
    assert!(empty.contains("new EventSource('/api/v1/events')"));
    assert!(empty.contains("refreshFiles(JSON.parse(event.data))"));
    assert!(empty.contains("data-shared-priority"));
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
    assert!(html.contains("<span class=\"badge neutral\">v0.5.8</span>"));
    assert!(html.contains("<h2 class=\"status-title connected\">Connected</h2>"));
    assert!(!html.contains("<span class=\"badge\">Connected</span>"));
    assert!(html.contains("MockServer"));
    assert!(html.contains("127.0.0.1:4661"));
    assert!(html.contains("HighID"));
    assert!(html.contains("12345"));
    assert!(html.contains("Reconnects"));
    assert!(html.contains("<h2>Runtime</h2>"));
    assert!(html.contains("<tr><th>eDonkey ID</th><td>12345</td></tr>"));
    assert!(html.contains("<tr><th>eDonkey Username</th><td>alice</td></tr>"));
    assert!(!html.contains("action=\"/status/username\""));
    assert!(!html.contains("id=\"status-username\""));
    assert!(!html.contains("endpoint: '/status/username'"));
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
    assert!(html.contains("<tr><th>eDonkey Username</th><td>—</td></tr>"));
    assert!(!html.contains("action=\"/status/username\""));
    assert!(html.contains("<tr><th>Kad ID</th><td>config-kad-id</td></tr>"));
    assert!(html.contains("<tr><th>Kad IP</th><td>10.0.0.5</td></tr>"));
}

#[test]
fn disconnected_status_omits_empty_connection_table() {
    let html = render_status(&WebState::default());
    assert!(html.contains("<h2 class=\"status-title disconnected\">Not Connected</h2>"));
    assert!(html.contains("<h2>Runtime</h2>"));
    assert!(!html.contains("<table class=\"status-table\"><tbody></tbody></table>"));
    assert!(!html.contains("<tbody></tbody>"));
}

#[test]
fn config_post_updates_ed2k_username() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    {
        let mut guard = state.write().unwrap();
        guard.config = vec![("UserName".into(), "alice".into())];
        guard.config_types = vec![("UserName".into(), "string".into())];
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..5 {
            let _ = server.serve_once();
        }
    });

    let page = http_request(address, "GET", "/config", None, "");
    assert!(page.contains("data-config-key=\"UserName\""), "{page}");
    assert!(page.contains("value=\"alice\""), "{page}");

    let response = http_request(
        address,
        "POST",
        "/config",
        None,
        "key=UserName&value=new%20name",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /config"), "{response}");

    for bad in [
        "key=UserName&value=".to_string(),
        "key=UserName&value=bad%0Aname".to_string(),
        format!("key=UserName&value={}", "a".repeat(257)),
    ] {
        let response = http_request(address, "POST", "/config", None, &bad);
        assert!(
            response.starts_with("HTTP/1.1 400 Bad Request"),
            "{bad}: {response}"
        );
    }

    worker.join().unwrap();
    assert_eq!(
        state.write().unwrap().take_commands(),
        vec!["setconfig UserName new name".to_string()]
    );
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
fn config_password_form_renders_set_or_change_copy_depending_on_configuration() {
    let without = render_config(&WebState::default());
    assert!(without.contains(">Others</button>"));
    assert!(without.contains("<form method=\"post\" action=\"/config/password\""));
    assert!(without.contains("id=\"config-password\""));
    assert!(without.contains("id=\"config-password-confirm\""));
    assert!(without.contains("<label for=\"config-password\">Set web password</label>"));
    assert!(!without.contains("Set a password to protect access to the web interface."));
    assert!(without.contains("endpoint: '/config/password'"));
    assert!(!without.contains("Change web password"));

    let with = render_config(&WebState {
        password: Some(lphant_core::md5::md5_hex(b"secret")),
        ..WebState::default()
    });
    assert!(with.contains(">Others</button>"));
    assert!(with.contains("<form method=\"post\" action=\"/config/password\""));
    assert!(with.contains("id=\"config-password\""));
    assert!(with.contains("id=\"config-password-confirm\""));
    assert!(with.contains("<label for=\"config-password\">Change web password</label>"));
    assert!(!with.contains("Change the password used to sign in to the web interface."));
    assert!(with.contains("endpoint: '/config/password'"));
    assert!(with.contains("Passwords do not match."));
    assert!(with.contains("class=\"config-password-form\""));
    assert!(with.contains(
        ".config-password-form{display:flex;flex-wrap:nowrap;align-items:center;gap:8px;margin:0;width:100%;max-width:100%;min-width:0}"
    ));
    assert!(with
        .contains(".config-password-form input{flex:1 1 0;width:0;min-width:0;min-height:40px}"));
    assert!(with.contains(".config-password-form button{flex:0 0 auto;white-space:nowrap}"));
    assert!(with.contains("<button type=\"submit\">Save</button></form>"));
    assert!(!with.contains("<button type=\"submit\" class=\"secondary\">Save</button>"));
    assert!(!with.contains("id=\"config-password-status\""));
    assert!(!with.contains("5EBE2294ECD0E0F08EAB7690D2A6EE69"));

    let status = render_status(&WebState {
        password: Some(lphant_core::md5::md5_hex(b"secret")),
        ..WebState::default()
    });
    assert!(!status.contains("Web password"));
    assert!(!status.contains("/config/password"));
}

#[test]
fn logout_link_is_hidden_without_a_configured_password() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let worker = std::thread::spawn(move || {
        for _ in 0..4 {
            let _ = server.serve_once();
        }
    });

    let home = http_request(address, "GET", "/", None, "");
    assert!(home.starts_with("HTTP/1.1 200 OK"), "{home}");
    assert!(!home.contains("href=\"/logout\""));
    assert_nav(&home, "/status", "normal", "Status");
    let status = http_request(address, "GET", "/status", None, "");
    assert!(status.starts_with("HTTP/1.1 200 OK"), "{status}");
    assert!(!status.contains("Web password"));
    let config = http_request(address, "GET", "/config", None, "");
    assert!(config.starts_with("HTTP/1.1 200 OK"), "{config}");
    assert!(!config.contains("href=\"/logout\""));
    assert!(config.contains("Set web password"));
    assert!(config.contains("action=\"/config/password\""));
    let login = http_request(address, "GET", "/login", None, "");
    assert!(login.starts_with("HTTP/1.1 302 Found"), "{login}");
    assert!(login.contains("Location: /\r\n"), "{login}");

    worker.join().unwrap();
}

#[test]
fn config_password_change_requires_login_matches_confirmation_and_sends_setconfig() {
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

    let response = http_request(
        address,
        "POST",
        "/config/password",
        None,
        "password=newpass&confirm=newpass",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /login"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/config/password",
        cookie,
        "password=newpass&confirm=newpass",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /login"), "{response}");
    assert!(response.contains("lphant_session=;"), "{response}");
    assert!(response.contains("Max-Age=0"), "{response}");

    for bad in [
        "password=newpass&confirm=other",
        "password=&confirm=",
        "password=a%0Ab&confirm=a%0Ab",
    ] {
        let response = http_request(address, "POST", "/config/password", cookie, bad);
        assert!(
            response.starts_with("HTTP/1.1 400 Bad Request"),
            "{bad}: {response}"
        );
    }
    let too_long = format!("password={0}&confirm={0}", "a".repeat(257));
    let response = http_request(address, "POST", "/config/password", cookie, &too_long);
    assert!(
        response.starts_with("HTTP/1.1 400 Bad Request"),
        "{response}"
    );

    worker.join().unwrap();
    assert_eq!(
        state.write().unwrap().take_commands(),
        vec!["setconfig RemotePassword newpass".to_string()]
    );
}

#[test]
fn password_can_be_set_when_no_password_is_configured() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    let worker = std::thread::spawn(move || {
        let _ = server.serve_once();
    });
    let response = http_request(
        address,
        "POST",
        "/config/password",
        None,
        "password=newpass&confirm=newpass",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /login"), "{response}");
    assert!(response.contains("lphant_session=;"), "{response}");
    worker.join().unwrap();
    assert_eq!(
        state.write().unwrap().take_commands(),
        vec!["setconfig RemotePassword newpass".to_string()]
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
    assert!(!response.contains("<th>Ping</th>"));
    assert!(!response.contains("<th>Description</th>"));
    assert!(!response.contains("server-description"));
    assert!(!response.contains("42 ms"));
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
fn servers_export_downloads_current_server_met() {
    let source = sample_server_met("ExportedServer", 4661);
    let entries = lphant_ed2k::servermet::parse_server_met(&source).unwrap();
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state_ref = server.state();
    {
        let mut state = state_ref.write().unwrap();
        state.server_entries = entries;
        state.servers.push(ServerRow {
            name: "ExportedServer".into(),
            address: "127.0.0.1:4661".into(),
            ..ServerRow::default()
        });
    }
    let page = {
        let state = state_ref.read().unwrap();
        render_server(&state)
    };
    assert!(page.contains("href=\"/servers/export\""));
    assert!(page.contains("Export server.met"));
    assert!(
        page.find("<h2>eDonkey servers</h2>").unwrap()
            < page.find("href=\"/servers/export\"").unwrap()
    );
    assert!(page.contains(
            ".button-link{display:inline-flex;align-items:center;justify-content:center;min-height:44px;padding:0 16px;border:1px solid var(--accent);border-radius:var(--radius-sm);background:var(--accent);color:var(--surface)"
        ));

    let worker = std::thread::spawn(move || server.serve_once());
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .write_all(b"GET /servers/export HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    worker.join().unwrap().unwrap();
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap();
    let headers = String::from_utf8_lossy(&response[..split]);
    let body = &response[split + 4..];
    assert!(headers.contains("HTTP/1.1 200 OK"), "{headers}");
    assert!(headers.contains("Content-Type: application/octet-stream"));
    assert!(headers.contains("Content-Disposition: attachment; filename=\"server.met\""));
    let exported = lphant_ed2k::servermet::parse_server_met(body).unwrap();
    assert_eq!(exported.len(), 1);
    assert_eq!(exported[0].name(), Some("ExportedServer"));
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
    assert!(
        page.contains("<button type=\"submit\">Load from URL</button>"),
        "{page}"
    );
    assert!(
        page.contains("<button type=\"submit\">Load from File</button>"),
        "{page}"
    );
    assert!(
        !page.contains("class=\"secondary\">Load from File"),
        "{page}"
    );
    assert!(page.contains("endpoint: '/servers/load-url'"), "{page}");
    assert!(page.contains("endpoint: '/servers/load-file'"), "{page}");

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
    assert!(response.contains(">eDonkey / Kad</button>"));
    assert!(response.contains(">Others</button>"));
    assert!(response.contains("title=\"MaxConnections\""));
    assert!(response.contains("data-config-key=\"MaxConnections\""));
    assert!(
        response.contains("type=\"number\" step=\"1\" min=\"0\" data-config-control value=\"140\"")
    );
    assert!(response.contains("<option value=\"en-US\" selected>English</option>"));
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
    assert!(response.contains("<option value=\"en-US\" selected>English</option>"));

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
            ("UDPPort".into(), "4672".into()),
            ("MaxServerFails".into(), "2".into()),
            ("UpdateServerListFromServer".into(), "True".into()),
            (
                "ServerMetUri".into(),
                "https://example.test/server.met".into(),
            ),
            ("AllowViewShared".into(), "Nobody".into()),
            ("TempFolders".into(), "/tmp/Lphant/Temp".into()),
            ("AutoReconnectKad".into(), "False".into()),
            ("KadID".into(), String::new()),
            ("UserName".into(), "alice".into()),
            ("WebInterfacePort".into(), "0".into()),
            ("ClientObfuscationEnabled".into(), "True".into()),
            ("BTListenPort".into(), "51413".into()),
            ("BTSeedRatio".into(), "130".into()),
            ("Language".into(), "en-US".into()),
            ("ID".into(), "0".into()),
            (
                "RemotePassword".into(),
                "5EBE2294ECD0E0F08EAB7690D2A6EE69".into(),
            ),
            ("CustomThing".into(), "x".into()),
        ],
        password: Some("5EBE2294ECD0E0F08EAB7690D2A6EE69".into()),
        config_types: vec![
            ("MaxConnections".into(), "int".into()),
            ("MaxDownloadRate".into(), "float".into()),
            ("CompressionMethod".into(), "enum".into()),
            ("TCPPort".into(), "ushort".into()),
            ("UDPPort".into(), "ushort".into()),
            ("MaxServerFails".into(), "short".into()),
            ("UpdateServerListFromServer".into(), "bool".into()),
            ("ServerMetUri".into(), "string".into()),
            ("AllowViewShared".into(), "enum".into()),
            ("TempFolders".into(), "string[]".into()),
            ("AutoReconnectKad".into(), "bool".into()),
            ("KadID".into(), "string".into()),
            ("UserName".into(), "string".into()),
            ("WebInterfacePort".into(), "ushort".into()),
            ("ClientObfuscationEnabled".into(), "bool".into()),
            ("BTListenPort".into(), "ushort".into()),
            ("BTSeedRatio".into(), "int".into()),
            ("Language".into(), "string".into()),
            ("ID".into(), "uint".into()),
            ("RemotePassword".into(), "string".into()),
            ("CustomThing".into(), "string".into()),
        ],
        ..WebState::default()
    };

    let html = render_config(&state);
    for title in [
        "eDonkey / Kad",
        "BitTorrent",
        "Network",
        "Files / Sharing",
        "Others",
    ] {
        assert!(
            html.contains(&format!(">{title}</button>")),
            "missing tab {title}"
        );
    }
    assert!(!html.contains("<h2>"));
    for removed in [
        "<h2>Kad</h2>",
        "<h2>Runtime</h2>",
        "<h2>Advanced</h2>",
        "<h2>Other</h2>",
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
    for tab in ["ed2k", "bittorrent", "network", "files", "others"] {
        assert!(
            html.contains(&format!("role=\"tab\" id=\"tab-{tab}\"")),
            "{tab}"
        );
        assert!(
            html.contains(&format!("id=\"panel-{tab}\" role=\"tabpanel\"")),
            "{tab}"
        );
    }
    for removed in [
        "kad", "web", "webcache", "privacy", "runtime", "advanced", "other",
    ] {
        assert!(
            !html.contains(&format!("id=\"tab-{removed}\"")),
            "unexpected tab {removed}"
        );
    }
    assert_eq!(html.matches(">Save</button>").count(), 1);
    assert!(html.contains("<form method=\"post\" action=\"/config/password\""));
    assert!(!html.contains("Add custom setting"));
    assert!(!html.contains("ServerMetUri"));
    assert!(!html.contains("<code>TCPPort</code>"));
    assert!(!html.contains("config-meta"));
    assert!(html.contains("title=\"TCPPort\""));
    assert!(html.contains(">TCP Port</label>"));
    // Numeric controls carry readable unit suffixes.
    assert!(html.contains("<div class=\"input-with-unit\">"), "{html}");
    assert!(html.contains("<span class=\"unit\">KB/s</span>"), "{html}");
    assert!(
        html.contains("<span class=\"unit\">connections</span>"),
        "{html}"
    );
    assert!(html.contains("<span class=\"unit\">%</span>"), "{html}");
    assert!(!html.contains("BTSeedTime"), "{html}");
    assert!(!html.contains("WebCacheEnabled"), "{html}");
    assert!(!html.contains("BTUpSpeedBalance"), "{html}");
    assert!(html.contains("min-height:44px"));
    assert!(html.contains("data-config-control"));
    assert!(html.contains("Saving…"));
    assert!(!html.contains("class=\"badge neutral\""));
    assert!(html.contains(".files-table .file-hash{"));
    assert!(html.contains(".servers-table .server-address{white-space:nowrap}"));
    // Tabs follow the declared group order.
    let mut previous = 0;
    for tab in ["ed2k", "bittorrent", "network", "files", "others"] {
        let position = html.find(&format!("id=\"tab-{tab}\"")).unwrap();
        assert!(position >= previous, "unexpected tab order at {tab}");
        previous = position;
    }
    // eDonkey group: number, two enum selects and comma-separated list.
    assert!(html.contains("type=\"number\" step=\"1\" min=\"0\" data-config-control value=\"140\""));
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
    assert!(html.contains("<option value=\"en-US\" selected>English</option>"));
    // Runtime keys are not part of Config at all.
    assert!(!html.contains("<span class=\"badge\">Read-only</span>"));
    assert!(!html.contains("<span class=\"config-status\">Read-only</span>"));
    assert!(!html.contains("data-config-key=\"KadID\""));
    assert!(!html.contains("data-config-key=\"ID\""));
    assert!(!html.contains("title=\"KadID\""));
    assert!(!html.contains("title=\"ID\""));
    assert!(!html.contains(">eDonkey ID</label>"));
    // eDonkey Username is editable from the eDonkey / Kad panel.
    assert!(html.contains(">eDonkey Username</label>"));
    assert!(html.contains("data-config-key=\"UserName\""));
    assert!(html.contains("value=\"alice\""));
    let ed2k_panel = html.find("id=\"panel-ed2k\"").unwrap();
    let bittorrent_panel = html.find("id=\"panel-bittorrent\"").unwrap();
    assert!(html[ed2k_panel..bittorrent_panel].contains("data-config-key=\"UserName\""));
    assert!(!html.contains("<span class=\"config-status\" aria-live=\"polite\"></span>"));
    assert!(!html.contains("config-toast"));
    assert!(html.contains("window.showToast(text"));
    assert!(html.contains("position:fixed;right:24px;bottom:24px"));
    // Keys inside each panel are sorted alphabetically by visible label.
    let ordered_keys = ["AutoReconnectKad", "CompressionMethod", "MaxConnections"];
    let mut previous_key = 0;
    for key in ordered_keys {
        let position = html.find(&format!("title=\"{key}\"")).unwrap();
        assert!(position >= previous_key, "unexpected key order at {key}");
        previous_key = position;
    }
    // eDonkey ports moved to eDonkey / Kad while shared rate limits stay in Network.
    let ed2k_panel = html.find("id=\"panel-ed2k\"").unwrap();
    let bt_panel = html.find("id=\"panel-bittorrent\"").unwrap();
    let network_panel = html.find("id=\"panel-network\"").unwrap();
    let files_panel = html.find("id=\"panel-files\"").unwrap();
    let tcp_port = html.find("title=\"TCPPort\"").unwrap();
    let udp_port = html.find("title=\"UDPPort\"").unwrap();
    let max_server_fails = html.find("title=\"MaxServerFails\"").unwrap();
    let update_server_list = html.find("title=\"UpdateServerListFromServer\"").unwrap();
    let max_download = html.find("title=\"MaxDownloadRate\"").unwrap();
    assert!(ed2k_panel < tcp_port && tcp_port < bt_panel);
    assert!(ed2k_panel < udp_port && udp_port < bt_panel);
    assert!(ed2k_panel < max_server_fails && max_server_fails < bt_panel);
    assert!(ed2k_panel < update_server_list && update_server_list < bt_panel);
    assert!(network_panel < max_download && max_download < files_panel);
    for key in [
        "TCPPort",
        "UDPPort",
        "MaxServerFails",
        "UpdateServerListFromServer",
    ] {
        assert!(!html[network_panel..files_panel].contains(&format!("title=\"{key}\"")));
    }
    assert!(html.contains("<span class=\"unit\">KB/s</span>"));
    // Unknown keys and advanced keys share the Others panel and remain editable.
    assert!(html.contains("data-config-key=\"CustomThing\""));
    let others_panel = html.find("id=\"panel-others\"").unwrap();
    assert!(html[others_panel..].contains("data-config-key=\"CustomThing\""));
    assert!(html[others_panel..].contains("data-config-key=\"Language\""));
    // The web password hash is managed from Others, never rendered as a row.
    assert!(!html.contains("data-config-key=\"RemotePassword\""));
    assert!(!html.contains("title=\"RemotePassword\""));
    assert!(!html.contains("5EBE2294ECD0E0F08EAB7690D2A6EE69"));
}

#[test]
fn config_catalog_covers_all_default_keys() {
    let config = lphant_core::config::Config::lphant_defaults();
    assert_eq!(config.properties.len(), 54);
    assert!(config.get("StartNextStoppedFile").is_none());
    for property in &config.properties {
        assert!(
            matches!(
                config_group(&property.key),
                ConfigGroup::Ed2k
                    | ConfigGroup::BitTorrent
                    | ConfigGroup::Network
                    | ConfigGroup::Files
                    | ConfigGroup::Others
                    | ConfigGroup::Runtime
            ),
            "default key {} is not grouped",
            property.key
        );
    }
    assert_eq!(config_group("BTListenPort"), ConfigGroup::BitTorrent);
    assert_eq!(config_unit("BTListenPort"), None);
    assert_eq!(config_label("BTListenPort"), "BitTorrent Listen Port");
    assert_eq!(config_group("HybridListenPort"), ConfigGroup::BitTorrent);
    assert_eq!(config_unit("HybridListenPort"), None);
    assert_eq!(
        config_label("HybridListenPort"),
        "Hybrid Seeding Listen Port"
    );
    assert_eq!(config_group("MaxConnections"), ConfigGroup::Ed2k);
    assert_eq!(config_group("AutoReconnectKad"), ConfigGroup::Ed2k);
    assert_eq!(config_group("AutoReconnect"), ConfigGroup::Ed2k);
    assert_eq!(config_unit("AutoReconnect"), None);
    assert_eq!(config_group("KadID"), ConfigGroup::Runtime);
    assert_eq!(config_group("KadIP"), ConfigGroup::Runtime);
    assert_eq!(config_group("TCPPort"), ConfigGroup::Ed2k);
    assert_eq!(config_group("UDPPort"), ConfigGroup::Ed2k);
    assert_eq!(config_group("MaxServerFails"), ConfigGroup::Ed2k);
    assert_eq!(
        config_group("UpdateServerListFromServer"),
        ConfigGroup::Ed2k
    );
    assert_eq!(config_group("UPNPEnabled"), ConfigGroup::Network);
    assert_eq!(config_group("IPFilterEnabled"), ConfigGroup::Network);
    assert_eq!(config_group("MaxDownloadRate"), ConfigGroup::Network);
    assert_eq!(config_group("MaxUploadRate"), ConfigGroup::Network);
    assert_eq!(config_group("MaxWriteRate"), ConfigGroup::Network);
    assert_eq!(config_unit("MaxWriteRate"), Some("KB/s"));
    assert_eq!(config_label("MaxWriteRate"), "Max Write Rate");
    assert_eq!(config_group("ServerMetUri"), ConfigGroup::Others);
    assert_eq!(config_group("DownloadServerMet"), ConfigGroup::Others);
    assert_eq!(config_group("BTSeedRatio"), ConfigGroup::BitTorrent);
    assert_eq!(config_group("BTSeedIdleTimeout"), ConfigGroup::BitTorrent);
    assert_eq!(config_unit("BTSeedIdleTimeout"), Some("min"));
    assert_eq!(config_group("BTCompletedScript"), ConfigGroup::BitTorrent);
    assert_eq!(
        config_label("BTCompletedScript"),
        "BitTorrent Completed Script"
    );
    assert_eq!(config_group("BTWatchDir"), ConfigGroup::BitTorrent);
    assert_eq!(config_group("BTWorkerThreads"), ConfigGroup::BitTorrent);
    assert_eq!(config_label("BTWorkerThreads"), "BitTorrent Worker Threads");
    assert_eq!(config_unit("BTWorkerThreads"), Some("threads"));
    assert_eq!(
        config_numeric_bounds("BTWorkerThreads", "int"),
        (Some("2"), Some("4"), "1")
    );
    assert_eq!(config_group("AltSpeedEnabled"), ConfigGroup::Network);
    assert_eq!(config_unit("AltDownloadRate"), Some("KB/s"));
    assert_eq!(config_group("Language"), ConfigGroup::Others);
    assert_eq!(config_group("MessageFilter"), ConfigGroup::Others);
    assert_eq!(config_group("TempFolders"), ConfigGroup::Files);
    assert_eq!(config_group("PreallocateFiles"), ConfigGroup::Files);
    assert_eq!(config_label("PreallocateFiles"), "Preallocate Files");
    assert_eq!(config_group("ID"), ConfigGroup::Runtime);
    assert_eq!(config_group("UserName"), ConfigGroup::Ed2k);
    assert_eq!(config_group("RemotePassword"), ConfigGroup::Others);
    assert_eq!(config_unit("MaxDownloadRate"), Some("KB/s"));
    assert_eq!(config_unit("MaxUploadRate"), Some("KB/s"));
    assert_eq!(config_unit("BTSeedRatio"), Some("%"));
    assert_eq!(config_unit("BTSeedTime"), None);
    assert!(config.get("BTSeedTime").is_none());
    assert_eq!(config_unit("TCPPort"), None);
    assert!(config_is_readonly("KadID"));
    assert!(config_is_readonly("KadIP"));
    assert!(config_is_readonly("ID"));
    assert!(!config_is_readonly("UserName"));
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
            speed: 0,
            status: "waiting".into(),
            network: Network::Ed2k,
        });
        state.uploads.push(UploadRow {
            peer_name: "a<b>".into(),
            requested: 5_000,
            granted: 250,
            speed: 1024,
            status: "uploading".into(),
            network: Network::Ed2k,
        });
        state.bittorrent.push(BtRow {
            id: 1,
            name: "idle-seed.bin".into(),
            state: "live".into(),
            total_bytes: 8192,
            uploaded_bytes: 9000,
            upload_bytes_per_sec: 0,
            finished: true,
            ..BtRow::default()
        });
        state.bittorrent.push(BtRow {
            id: 2,
            name: "active-seed.bin".into(),
            state: "live".into(),
            total_bytes: 4096,
            uploaded_bytes: 2048,
            upload_bytes_per_sec: 512,
            ..BtRow::default()
        });
        state.bittorrent.push(BtRow {
            id: 3,
            name: "checking.bin".into(),
            state: "initializing".into(),
            total_bytes: 2048,
            ..BtRow::default()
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
            "<th>Peer / Torrent</th><th>Network</th><th class=\"num\" title=\"Current upload speed\">Uploading</th><th class=\"num\" title=\"Requested file size\">File size</th><th title=\"Upload status\">Status</th>"
        ));
    let uploads_html = response
        .split("<h2>Uploads</h2>")
        .nth(1)
        .expect("uploads section");
    for (name, network, speed, speed_title, size, size_title, status) in [
        (
            "peer-1",
            "eDonkey",
            "0 B/s",
            "0 bytes/s",
            "1000 B",
            "1000 bytes",
            "Waiting",
        ),
        (
            "a&lt;b&gt;",
            "eDonkey",
            "1.00 KB/s",
            "1024 bytes/s",
            "4.88 KB",
            "5000 bytes",
            "Uploading",
        ),
        (
            "idle-seed.bin",
            "Torrent",
            "0 B/s",
            "0 bytes/s",
            "8.00 KB",
            "8192 bytes",
            "Seeding",
        ),
        (
            "active-seed.bin",
            "Torrent",
            "512 B/s",
            "512 bytes/s",
            "4.00 KB",
            "4096 bytes",
            "Uploading",
        ),
        (
            "checking.bin",
            "Torrent",
            "0 B/s",
            "0 bytes/s",
            "2.00 KB",
            "2048 bytes",
            "Checking",
        ),
    ] {
        assert!(uploads_html.contains(&format!(
            "<td class=\"cell-name\" data-label=\"Peer / Torrent\">{name}</td><td class=\"cell-network\" data-label=\"Network\"><span class=\"badge\">{network}</span></td><td class=\"cell-meta num upload-speed\" data-label=\"Uploading\" title=\"{speed_title}\">{speed}</td><td class=\"cell-meta num\" data-label=\"File size\" title=\"{size_title}\">{size}</td><td class=\"cell-meta\" data-label=\"Status\">{status}</td>"
        )), "{name}");
    }

    let response = http_request(address, "GET", "/api/status", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains(
            "\"uploads\":[{\"peer_name\":\"peer-1\",\"requested\":1000,\"granted\":0,\"speed\":0,\"status\":\"waiting\",\"network\":\"ed2k\"}"
        ));

    let response = http_request(address, "GET", "/status", None, "");
    assert!(response.contains("status-title disconnected\">Not Connected"));
    assert!(response.contains("<span class=\"badge neutral\">v"));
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
    assert!(response.contains("<tr><td class=\"empty\" colspan=\"6\">Empty — uploads appear here when peers request shared files.</td></tr>"));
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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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
    assert!(response.contains("id=\"login-error\""));
    assert!(response.contains("aria-invalid=\"true\" aria-describedby=\"login-error\""));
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
    assert!(!response.contains("aria-label=\"Network filter\""));
    assert!(!response.contains("?network="));
    assert!(response.contains("<div class=\"quick-add\">"));
    assert!(
        response.contains("<td class=\"cell-name\" data-label=\"Name\">file.bin</td>"),
        "{response}"
    );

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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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
            speed: 512,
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
    assert!(response.contains(
        "<form id=\"add-link-form\" class=\"quick-add-link\" method=\"post\" action=\"/add-link\">"
    ));
    assert!(response.contains("<td class=\"cell-name\" data-label=\"Name\">file.bin</td>"));
    assert!(response.contains("aria-valuetext=\"25.0% (50 B / 200 B)\""));

    // ServersPage.asp renders the dedicated Server tab with the table.
    let response = http_request(address, "GET", "/ServersPage.asp", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("<title>Servers</title>"));
    assert!(response.contains(
        "<td class=\"server-name\">Razorback 2.0</td><td class=\"server-address\">195.245.244.243:4661</td><td class=\"num\">1000</td><td class=\"num\">2000</td>"
    ));

    // UploadsPage.asp is a Home alias with the upload queue row.
    let response = http_request(address, "GET", "/UploadsPage.asp", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("<title>Home</title>"));
    assert!(response.contains("<td class=\"cell-name\" data-label=\"Peer / Torrent\">peer-1</td>"));
    assert!(response.contains(
            "<td class=\"cell-meta num upload-speed\" data-label=\"Uploading\" title=\"512 bytes/s\">512 B/s</td><td class=\"cell-meta num\" data-label=\"File size\" title=\"1000 bytes\">1000 B</td><td class=\"cell-meta\" data-label=\"Status\">Uploading</td>"
        ));

    // ConfigurationPage.asp renders the editable config state.
    let response = http_request(address, "GET", "/ConfigurationPage.asp", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("<title>Configuration</title>"));
    assert!(response.contains("role=\"tablist\""));
    assert!(response.contains("title=\"Language\""));
    assert!(response.contains("<option value=\"en-US\" selected>English</option>"));

    // StatusPage.asp auto-refreshes every 20 s and shows only the
    // version + server connection summary (no server table).
    let response = http_request(address, "GET", "/StatusPage.asp", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("<title>Status</title>"));
    assert!(response.contains("<meta http-equiv=\"Refresh\" content=\"5;URL=/status\">"));
    assert!(response.contains("<span class=\"badge neutral\">v"));
    assert!(response.contains("status-title disconnected\">Not Connected"));
    assert!(!response.contains("Razorback 2.0"));
    assert!(!response.contains("<span class=\"stat-label\">Downloads</span>"));

    // The clean names keep rendering the same templates.
    let response = http_request(address, "GET", "/servers", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("<td class=\"server-name\">Razorback 2.0</td>"));

    let response = http_request(address, "GET", "/config", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("title=\"Language\""));
    assert!(response.contains("<option value=\"en-US\" selected>English</option>"));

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
        validate_control_command("callback 42"),
        Some("callback 42".to_string())
    );
    assert_eq!(
        validate_control_command("callback 0x00ABCDEF"),
        Some("callback 11259375".to_string())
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
        "callback",
        "callback nope",
        "callback 4294967296",
        "callback 1 2",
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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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

            live_peers: 0,
            seeders: 0,
            connecting_peers: 0,
            queued_peers: 0,
            peers: Vec::new(),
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
    assert!(response.contains("action=\"/bt-upload\""));
    assert!(response.contains("name=\"link\""));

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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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

            live_peers: 0,
            seeders: 0,
            connecting_peers: 0,
            queued_peers: 0,
            peers: Vec::new(),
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
    assert!(response.contains("action=\"/add-link\""));
    assert!(response.contains("action=\"/bt-upload\""));
    assert!(response.contains("name=\"link\""));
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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        });
        state.downloads.push(DownloadRow {
            name: "kad.bin".into(),
            size: 200,
            progress: 50,
            speed: 0,
            network: Network::Kad,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        });
        state.uploads.push(UploadRow {
            peer_name: "peer-ed2k".into(),
            requested: 10,
            granted: 5,
            speed: 0,
            status: "uploading".into(),
            network: Network::Ed2k,
        });
        state.uploads.push(UploadRow {
            peer_name: "peer-kad".into(),
            requested: 20,
            granted: 15,
            speed: 0,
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

            live_peers: 0,
            seeders: 0,
            connecting_peers: 0,
            queued_peers: 0,
            peers: Vec::new(),
        });
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..14 {
            let _ = server.serve_once();
        }
    });

    let home = http_request(address, "GET", "/", None, "");
    assert_nav(&home, "/", "normal active", "Home");
    assert_nav(&home, "/search", "normal", "Search");
    assert_nav(&home, "/config", "normal", "Config");
    assert_nav(&home, "/status", "normal", "Status");
    assert!(!home.contains("href=\"/logout\""));
    assert!(!home.contains("action=\"/config/password\""));
    assert!(!home.contains("aria-label=\"Network filter\""));
    assert!(!home.contains("?network="));
    assert!(!home.contains("Kad network"));
    assert!(home.contains("<div class=\"quick-add\">"));
    assert!(!home.contains("<details"));
    assert!(!home.contains("Add link"));
    assert!(!home.contains("Add torrent"));
    assert_eq!(
        home.matches("<button type=\"submit\">Add</button>").count(),
        1
    );
    assert_eq!(
        home.matches("<button type=\"submit\">Upload</button>")
            .count(),
        1
    );
    assert!(home.contains("ed2k.bin"));
    assert!(home.contains("kad.bin"));
    assert!(home.contains("torrent.bin"));
    assert!(home.contains("peer-ed2k"));
    assert!(home.contains("peer-kad"));
    assert!(home.contains("<span class=\"badge\">eDonkey</span>"));
    assert!(home.contains("<span class=\"badge\">Kad</span>"));
    assert!(home.contains("<span class=\"badge\">Torrent</span>"));

    // All legacy home aliases and network query filters render the same unfiltered home.
    for path in [
        "/?network=edk",
        "/?network=torrent",
        "/downloads",
        "/kad",
        "/bittorrent",
    ] {
        let page = http_request(address, "GET", path, None, "");
        assert!(page.contains("ed2k.bin"), "{path}: {page}");
        assert!(page.contains("kad.bin"), "{path}: {page}");
        assert!(page.contains("torrent.bin"), "{path}: {page}");
        assert!(page.contains("peer-ed2k"), "{path}: {page}");
        assert!(page.contains("peer-kad"), "{path}: {page}");
        assert!(page.contains("<div class=\"quick-add\">"), "{path}: {page}");
        assert!(
            !page.contains("aria-label=\"Network filter\""),
            "{path}: {page}"
        );
        assert!(!page.contains("Kad network"), "{path}: {page}");
    }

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
    assert!(results.contains("<tr><th>Name</th><th>Network</th><th class=\"num\">Size</th><th class=\"num\">Sources</th><th>Hash</th><th>Action</th></tr>"));
    assert!(results.contains("found&lt;1&gt;"));
    assert!(results.contains("kad-file"));
    assert!(results.contains("<span class=\"badge\">eDonkey</span>"));
    assert!(results.contains("<span class=\"badge\">Kad</span>"));
    assert!(results.contains("<td class=\"num\">4</td>"));
    assert!(results.contains("<td class=\"num\">—</td>"));
    assert!(results.contains("action=\"/search-download\""));
    assert!(results.contains("name=\"engine\" value=\"ed2k\""));
    assert!(results.contains("name=\"engine\" value=\"kad\""));
    assert!(results.contains("name=\"index\" value=\"0\""));
    assert!(results.contains("<div class=\"search-results\">"));
    assert!(results.contains(".search-results{margin-top:24px}"));
    assert!(results.contains("form[action=\"/search-download\"]"));
    assert!(results.contains("form[action=\"/search-download-all\"]"));
    assert!(results.contains(">Download all</button>"));
    assert!(results.contains("endpoint: '/search-download-all'"));
    assert!(results.contains("successUrl: '/search'"));
    assert!(results.contains("window.enhanceForm"));
    assert!(results.contains("endpoint: '/search-download'"));
    assert!(results.contains("saving: window.tr('Downloading…')"));
    assert!(results.contains("successMessage: window.tr('Added')"));
    assert!(results.contains("reenableOnSuccess: true"));
    let response = http_request(
        address,
        "POST",
        "/search-download",
        None,
        "engine=ed2k&index=0",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"));
    assert!(response.contains("Location: /search\r\n"));
    let response = http_request(
        address,
        "POST",
        "/search-download",
        None,
        "engine=kad&index=0",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"));
    assert!(response.contains("Location: /search\r\n"));
    {
        let mut guard = state.write().unwrap();
        assert_eq!(
            guard.pending_commands,
            vec!["download 0".to_string(), "kad download 0".to_string()]
        );
        guard.pending_commands.clear();
    }
    let response = http_request(address, "POST", "/search-download-all", None, "");
    assert!(response.starts_with("HTTP/1.1 302 Found"));
    assert!(response.contains("Location: /search\r\n"));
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
    assert!(asc.contains("class=\"filter active\" aria-label=\"Size ascending\""));
    assert!(!asc.contains(">Size ascending<"));
    assert!(asc.contains("<span>Size</span><svg class=\"sort-icon\""));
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
    assert!(desc.contains("class=\"filter active\" aria-label=\"Size descending\""));
    assert!(!desc.contains(">Size descending<"));
    assert!(desc.contains("<path d=\"M12 5v14\"/>"));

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
fn speeds_are_human_readable_with_exact_title() {
    assert_eq!(speed_label(0), "0 B/s");
    assert_eq!(speed_label(500), "500 B/s");
    assert_eq!(speed_label(1024), "1.00 KB/s");
    assert_eq!(speed_label(3_374_387), "3.22 MB/s");
    assert_eq!(speed_label(2_224_007_168), "2.07 GB/s");

    let state = WebState {
        downloads: vec![DownloadRow {
            name: "fast.bin".into(),
            size: 1_000_000,
            progress: 100_000,
            speed: 1_572_864,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        }],
        ..WebState::default()
    };
    let html = render_home(&state);
    assert!(html.contains(
        "<td class=\"cell-speed num download-speed\" data-label=\"Speed\" title=\"1572864 bytes/s\">1.50 MB/s</td>"
    ));
}

#[test]
fn search_sizes_are_human_readable_with_exact_title() {
    assert_eq!(format_size(0), "0 B");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1024), "1.00 KB");
    assert_eq!(format_size(3_374_387), "3.22 MB");
    assert_eq!(format_size(2_224_007_168), "2.07 GB");

    let state = WebState {
        ed2k_search_results: vec![SearchRow {
            name: "ubuntu.iso".into(),
            size: 2_224_007_168,
            hash: "aa".into(),
            sources: 6,
        }],
        ..WebState::default()
    };
    let html = render_search(&state, SearchOrder::default());
    assert!(html.contains("title=\"2224007168 bytes\">2.07 GB</td>"));
    assert!(html.contains("<td class=\"num\">6</td>"));
}

#[test]
fn search_pagination_keeps_order_and_original_download_index() {
    let mut state = WebState {
        ed2k_search_query: "ubuntu".into(),
        kad_search_query: "ubuntu".into(),
        ..WebState::default()
    };
    state.ed2k_search_results = (0..60)
        .map(|index| SearchRow {
            name: format!("file-{index:02}"),
            size: 100 + index as u64,
            hash: format!("hash-{index:02}"),
            sources: index as u32,
        })
        .collect();
    let order = SearchOrder {
        sort: Some(SearchSort::Size),
        dir: SortDir::Desc,
        page: 2,
        per_page: 25,
    };
    let html = render_search(&state, order);
    assert!(html.contains("Showing 26–50 of 60"));
    assert!(html.contains("file-34"));
    assert!(html.contains("name=\"index\" value=\"34\""));
    assert!(!html.contains(">file-59<"));
    assert!(!html.contains(">file-09<"));
    assert!(html.contains("href=\"/search?sort=size&amp;dir=desc\" rel=\"prev\""));
    assert!(html.contains("href=\"/search?sort=size&amp;dir=desc&amp;page=3\" rel=\"next\""));
    assert!(html.contains("aria-current=\"page\">2</span>"));
    assert!(html.contains("id=\"search-per-page\""));
    assert!(
        html.contains("const perPage = document.getElementById('search-per-page')")
            || html.contains("var perPage = document.getElementById('search-per-page')")
    );
    assert!(html.contains("perPage.form.submit()"));
    assert!(!html.contains(">Apply</button>"));
    assert!(!html.contains("placeholder=\"ubuntu\""));
    assert!(!html.contains("Runs eDonkey local + global server search"));
    assert!(html.contains("<option value=\"25\" selected>25</option>"));
    assert!(html.contains("href=\"/search?sort=size&amp;dir=asc\""));
    assert!(html.contains("href=\"/search?sort=size&amp;dir=desc\""));

    let custom = render_search(
        &state,
        SearchOrder {
            sort: Some(SearchSort::Size),
            dir: SortDir::Asc,
            page: 3,
            per_page: 50,
        },
    );
    assert!(custom.contains("<option value=\"50\" selected>50</option>"));
    assert!(custom.contains("href=\"/search?sort=size&amp;dir=desc&amp;per_page=50\""));
    assert!(!custom.contains("page=3&amp;sort="));

    let clamped = render_search(
        &state,
        SearchOrder {
            page: 999,
            ..SearchOrder::default()
        },
    );
    assert!(clamped.contains("Showing 51–60 of 60"));
    assert!(clamped.contains("aria-current=\"page\">3</span>"));
    assert!(clamped.contains("aria-disabled=\"true\">Next</span>"));
}

#[test]
fn search_page_items_collapse_long_ranges() {
    let items = search_page_items(13, 26)
        .into_iter()
        .map(|item| match item {
            SearchPageItem::Page(page) => page.to_string(),
            SearchPageItem::Ellipsis => "…".to_string(),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        items,
        vec!["1", "2", "…", "12", "13", "14", "…", "25", "26"]
    );
}

#[test]
fn search_order_parses_and_serializes_pagination() {
    let request = Request {
        method: "GET".into(),
        path: "/search".into(),
        query: "page=2&per_page=50&sort=size&dir=desc".into(),
        cookie: String::new(),
        content_type: String::new(),
        range: None,
        body: Vec::new(),
    };
    let order = SearchOrder::from_request(&request);
    assert_eq!(
        order,
        SearchOrder {
            sort: Some(SearchSort::Size),
            dir: SortDir::Desc,
            page: 2,
            per_page: 50,
        }
    );
    assert_eq!(
        order.query_string(),
        "?sort=size&dir=desc&per_page=50&page=2"
    );

    let invalid = Request {
        query: "page=0&per_page=33".into(),
        ..request
    };
    assert_eq!(SearchOrder::from_request(&invalid), SearchOrder::default());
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
    assert!(
        login.contains("button.setAttribute('aria-busy', 'true')"),
        "{login}"
    );
    assert!(!login.contains("button.textContent"), "{login}");
    worker.join().unwrap();

    let page = page_shell_with_logout("Home", "Home", None, true, "<p>content</p>");
    assert!(page.contains("class=\"brand-logo\""), "{page}");
    assert!(page.contains("src=\"/assets/lphant-logo.svg\""), "{page}");
    assert!(page.contains("aria-label=\"lphant home\""), "{page}");
}

#[test]
fn navigation_has_an_icon_for_each_section() {
    let page = page_shell_with_logout("Home", "Home", None, true, "<p>content</p>");
    assert_eq!(page.matches("class=\"nav-icon\"").count(), 7);
    assert_eq!(
        page.matches("aria-hidden=\"true\" focusable=\"false\"")
            .count(),
        8
    );
    assert!(page.contains("<path d=\"M4 7h16M4 12h16M4 17h16\"/>"));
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
    let no_password = page_shell_with_logout("Home", "Home", None, false, "<p>content</p>");
    assert_eq!(no_password.matches("class=\"nav-icon\"").count(), 6);
    assert!(!no_password.contains("href=\"/logout\""));
    assert!(no_password.contains("href=\"/status\""));
}

#[test]
fn control_buttons_use_icons_order_disabled_state_and_confirm_attrs() {
    let active = download_controls(Lang::En, 3, "file.bin", false, false);
    for (action, label, tone) in [
        ("resume", "Resume", "success"),
        ("stop", "Stop", "accent"),
        ("cancel", "Cancel", "danger"),
    ] {
        assert!(active.contains(&format!("name=\"action\" value=\"{action}\"")));
        assert!(active.contains(&format!(
            "class=\"icon-button {tone}\" aria-label=\"{label}\""
        )));
        assert!(active.contains("class=\"control-icon\""));
        assert!(!active.contains(&format!(">{label}</button>")));
    }
    let positions = ["value=\"resume\"", "value=\"stop\"", "value=\"cancel\""]
        .map(|needle| active.find(needle).unwrap());
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(active.contains(
            "class=\"icon-button success\" aria-label=\"Resume\" title=\"Resume — already active\" disabled>"
        ));
    assert!(active
        .contains("class=\"icon-button accent\" aria-label=\"Stop\" title=\"Stop — active\">"));
    assert!(active
        .contains("class=\"icon-button danger\" aria-label=\"Cancel\" title=\"Cancel download\">"));
    assert!(active.contains("data-confirm=\"Cancel download &quot;file.bin&quot;?\""));

    let stopped = download_controls(Lang::En, 4, "paused file.bin", true, false);
    assert!(stopped.contains(
        "class=\"icon-button success\" aria-label=\"Resume\" title=\"Resume — stopped\">"
    ));
    assert!(stopped.contains(
            "class=\"icon-button accent\" aria-label=\"Stop\" title=\"Stop — already stopped\" disabled>"
        ));
    assert!(stopped.contains("data-confirm=\"Cancel download &quot;paused file.bin&quot;?\""));

    let complete = download_controls(Lang::En, 5, "done.bin", false, true);
    assert!(complete.contains(
            "class=\"icon-button success\" aria-label=\"Resume\" title=\"Resume — completed\" disabled>"
        ));
    assert!(complete.contains(
        "class=\"icon-button accent\" aria-label=\"Stop\" title=\"Stop — completed\" disabled>"
    ));
    assert!(complete
        .contains("class=\"icon-button danger\" aria-label=\"Cancel\" title=\"Cancel download\">"));

    let live = bt_controls(Lang::En, 2, "torrent.bin", false);
    for (action, label, tone) in [
        ("bt-resume", "Resume", "success"),
        ("bt-pause", "Pause", "accent"),
        ("bt-remove", "Remove", "danger"),
    ] {
        assert!(live.contains(&format!("name=\"action\" value=\"{action}\"")));
        assert!(live.contains(&format!(
            "class=\"icon-button {tone}\" aria-label=\"{label}\""
        )));
        assert!(live.contains("class=\"control-icon\""));
        assert!(!live.contains(&format!(">{label}</button>")));
    }
    let positions = [
        "value=\"bt-resume\"",
        "value=\"bt-pause\"",
        "value=\"bt-remove\"",
    ]
    .map(|needle| live.find(needle).unwrap());
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(live.contains(
            "class=\"icon-button success\" aria-label=\"Resume\" title=\"Resume — already active\" disabled>"
        ));
    assert!(live
        .contains("class=\"icon-button accent\" aria-label=\"Pause\" title=\"Pause — active\">"));
    assert!(live
        .contains("class=\"icon-button danger\" aria-label=\"Remove\" title=\"Remove torrent\">"));
    assert!(live.contains("data-confirm=\"Remove torrent &quot;torrent.bin&quot;?\""));

    let paused = bt_controls(Lang::En, 3, "torrent.bin", true);
    assert!(paused.contains(
        "class=\"icon-button success\" aria-label=\"Resume\" title=\"Resume — paused\">"
    ));
    assert!(paused.contains(
            "class=\"icon-button accent\" aria-label=\"Pause\" title=\"Pause — already paused\" disabled>"
        ));
    assert!(active.contains("<path d=\"M8 5.5v13l10.5-6.5z\"/>"));
    assert!(active.contains("<path d=\"M6 6l12 12M18 6 6 18\"/>"));
    assert!(live.contains("<rect x=\"6\" y=\"6\" width=\"12\" height=\"12\" rx=\"1.5\"/>"));
    assert!(live.contains("<path d=\"M6 6l12 12M18 6 6 18\"/>"));
    assert_eq!(control_icon("resume"), control_icon("bt-resume"));
    assert_eq!(control_icon("stop"), control_icon("bt-pause"));
    assert_eq!(control_icon("cancel"), control_icon("bt-remove"));
}

#[test]
fn torrent_initializing_shows_checking_in_speed_column() {
    let mut state = WebState::default();
    state.bittorrent.push(BtRow {
        id: 1,
        name: "checking.bin".into(),
        state: "initializing".into(),
        progress_bytes: 50,
        total_bytes: 100,
        uploaded_bytes: 0,
        info_hash: "bb".into(),
        download_bytes_per_sec: 0,
        upload_bytes_per_sec: 0,
        finished: false,

        live_peers: 0,
        seeders: 0,
        connecting_peers: 0,
        queued_peers: 0,
        peers: Vec::new(),
    });
    let html = render_home(&state);
    assert!(html.contains(
        "<td class=\"cell-speed num download-speed\" data-label=\"Speed\" title=\"Verifying existing files\">Checking…</td>"
    ));
    assert!(html.contains("Checking 50.0%"));
    assert!(html.contains("Verifying existing files"));
    assert!(!html.contains("50 B / 100 B"));
    assert!(html.contains("torrent.state === 'initializing'"));
    assert!(html.contains("updateProgress(tmarker, torrent.progress_bytes, torrent.total_bytes, torrent.state === 'initializing')"));
    assert!(render_json(&state).contains("\"state\":\"initializing\""));

    state.bittorrent[0].state = "live".into();
    state.bittorrent[0].download_bytes_per_sec = 2048;
    state.bittorrent[0].live_peers = 2;
    state.bittorrent[0].seeders = 1;
    state.bittorrent[0].connecting_peers = 1;
    state.bittorrent[0].queued_peers = 3;
    state.bittorrent[0].peers = vec![BtPeerRow {
        address: "203.0.113.5:51413".into(),
        state: "live".into(),
        client: "qBittorrent".into(),
        uploaded_bytes: 512,
        fetched_bytes: 4096,
    }];
    let html = render_home(&state);
    assert!(html.contains(
        "<td class=\"cell-speed num download-speed\" data-label=\"Speed\" title=\"2048 bytes/s\">2.00 KB/s</td>"
    ));
    assert!(html.contains("aria-valuetext=\"50.0% (50 B / 100 B)\""));
    assert!(html.contains("50 B / 100 B"));
    assert!(html.contains("title=\"2 live peers (1 seeders, 1 connecting, 3 queued)\">2</span>"));
    assert!(html.contains("<h3>Torrent peers</h3>"));
    assert!(html.contains("<ul class=\"detail-list peer-list\">"));
    assert!(html.contains("<code>203.0.113.5:51413</code>"));
    assert!(html.contains("<span class=\"badge neutral\">live</span>"));
    assert!(html.contains("<dt>Client</dt><dd>qBittorrent</dd>"));
    assert!(html.contains("<dt>Fetched</dt><dd><code title=\"4096 bytes\">4.00 KB</code></dd>"));
    assert!(html.contains("<dt>Uploaded</dt><dd><code title=\"512 bytes\">512 B</code></dd>"));
    assert!(!html.contains("Checking 50.0%"));
    let json = render_json(&state);
    assert!(json.contains(
        "\"finished\":false,\"live_peers\":2,\"seeders\":1,\"connecting_peers\":1,\"queued_peers\":3,\"peers\":[{\"address\":\"203.0.113.5:51413\",\"state\":\"live\",\"client\":\"qBittorrent\",\"uploaded_bytes\":512,\"fetched_bytes\":4096}]"
    ));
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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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
    assert!(downloads.contains("@media(max-width:720px)"));
    assert!(downloads.contains("class=\"nav-toggle\" aria-controls=\"primary-nav\" aria-expanded=\"false\" aria-label=\"Open navigation\""));
    assert!(downloads.contains("<nav id=\"primary-nav\" aria-label=\"Primary\">"));
    assert!(
        downloads.contains(".toolbar nav{display:none;position:absolute;left:0;right:0;top:100%")
    );
    assert!(downloads.contains(
        ".toolbar{position:relative;display:flex;flex-wrap:nowrap;align-items:center;gap:4px;padding-block:12px;padding-inline:max(24px,calc((100% - 1120px) / 2 + 24px));background:var(--surface);border-bottom:1px solid var(--line)}"
    ));
    assert!(downloads
        .contains(".toolbar nav{display:flex;flex:1;flex-wrap:nowrap;align-items:center;gap:4px}"));
    assert!(downloads.contains(".toolbar.nav-open nav{display:flex}"));
    assert!(downloads.contains(".toolbar nav .normal{width:100%;justify-content:flex-start"));
    assert!(downloads.contains("navToggle.setAttribute('aria-expanded'"));
    assert!(downloads.contains("setNavOpen(!toolbar.classList.contains('nav-open'))"));
    assert!(downloads.contains("min-height:44px"));
    assert!(
        downloads.contains(".controls{display:flex;flex-wrap:nowrap;gap:8px;width:max-content}")
    );
    assert!(downloads
        .contains(".data-table tbody tr:nth-child(even){background:var(--surface-subtle)}"));
    assert!(downloads.contains("--row-hover:#eef3f8"));
    assert!(downloads.find("tr:nth-child(even)").unwrap() < downloads.find("tr:hover").unwrap());
    assert!(downloads
        .contains(".downloads-table,.uploads-table{table-layout:fixed;min-width:0;width:100%}"));
    assert!(downloads.contains(".downloads-table .col-speed{width:96px}"));
    assert!(
        downloads.contains(".downloads-table .col-controls{width:176px}")
            && downloads.contains(".downloads-table .col-info{width:68px}")
    );
    assert!(downloads.contains("@media(max-width:1024px){"));
    assert!(downloads.contains(".detail-panel{display:grid;gap:16px;min-width:0;max-width:100%"));
    assert!(!downloads.contains(".bt-trackers-table{min-width:960px}"));
    assert!(downloads.contains(
        ".bt-controls{flex-wrap:nowrap;justify-content:flex-end;align-content:center;width:auto}"
    ));
    assert!(downloads.contains(".search-actions .control+.control{margin-left:8px}"));
    assert!(downloads.contains(".badge.danger{background:var(--danger-soft);color:var(--danger)}"));
    assert!(downloads.contains(
        ".badge.neutral{background:var(--bg);color:var(--muted);border:1px solid var(--line)}"
    ));
    assert!(downloads.contains(
            "<colgroup><col class=\"col-info\"><col class=\"col-name\"><col class=\"col-network\"><col class=\"col-size\"><col class=\"col-progress\"><col class=\"col-speed\"><col class=\"col-peers\"><col class=\"col-controls\"></colgroup>"
        ));
    assert!(downloads.contains(
            ".controls .icon-button:disabled,.controls .icon-button:disabled:hover{opacity:.25;filter:grayscale(1)"
        ));
    assert!(downloads.contains("button.icon-button.success{border-color:var(--ok-line)"));
    assert!(downloads.contains("button.icon-button.accent{border-color:var(--accent)"));
    assert!(downloads.contains("role=\"progressbar\""));
    assert!(downloads.contains(
        "<label class=\"sr-only\" for=\"add-link\">eDonkey link, magnet or .torrent URL</label>"
    ));
    assert!(downloads
        .contains("<label class=\"sr-only\" for=\"torrent-file\">Torrent file (.torrent)</label>"));
    assert!(downloads
        .contains("class=\"icon-button accent\" aria-label=\"Stop\" title=\"Stop — active\""));
    assert!(downloads.contains(
            "class=\"icon-button success\" aria-label=\"Resume\" title=\"Resume — already active\" disabled"
        ));
    assert!(downloads
        .contains("class=\"icon-button danger\" aria-label=\"Cancel\" title=\"Cancel download\""));
    assert!(downloads.contains("class=\"control-icon\""));
    assert!(downloads.contains("data-confirm=\"Cancel download &quot;file.bin&quot;?\""));
    assert!(!downloads.contains("<th>State</th>"));
    assert!(!downloads.contains(">Stop</button>"));
    assert!(!downloads.contains(">Resume</button>"));
    assert!(!downloads.contains(">Cancel</button>"));

    let config = http_request(address, "GET", "/config", None, "");
    assert!(config.contains(">eDonkey / Kad</button>"));
    assert!(config.contains("data-config-control"));

    let bittorrent = http_request(address, "GET", "/bittorrent", None, "");
    assert!(bittorrent.contains(
        "<label class=\"sr-only\" for=\"add-link\">eDonkey link, magnet or .torrent URL</label>"
    ));
    assert!(bittorrent.contains("<div class=\"quick-add\">"));
    assert!(bittorrent
        .contains("<label class=\"sr-only\" for=\"torrent-file\">Torrent file (.torrent)</label>"));
    assert!(bittorrent.contains(">Add</button>"));
    assert!(bittorrent.contains(">Upload</button>"));

    let servers = http_request(address, "GET", "/servers", None, "");
    assert!(servers.contains("No servers loaded yet."));

    worker.join().unwrap();
}

#[cfg(unix)]
#[test]
fn search_handlers_forward_to_daemon_socket() {
    let (socket_path, received, mock) = spawn_mock_control_socket(6);
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    state.write().unwrap().control_socket = Some(socket_path.clone());
    let worker = std::thread::spawn(move || {
        for _ in 0..4 {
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
    assert!(response.contains("Location: /search\r\n"), "{response}");
    let response = http_request(
        address,
        "POST",
        "/search-download",
        cookie,
        "engine=kad&index=0",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /search\r\n"), "{response}");
    {
        let mut guard = state.write().unwrap();
        guard.ed2k_search_results = vec![SearchRow {
            name: "found".into(),
            size: 1,
            hash: "aa".into(),
            sources: 1,
        }];
        guard.kad_search_results = vec![SearchRow {
            name: "kad-found".into(),
            size: 2,
            hash: "bb".into(),
            sources: 1,
        }];
    }
    let response = http_request(address, "POST", "/search-download-all", cookie, "");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /search\r\n"), "{response}");

    worker.join().unwrap();
    mock.join().unwrap();
    assert_eq!(
        received.lock().unwrap().as_slice(),
        [
            "search ubuntu",
            "kad searchkey 2a85d7a56b404d264a2a682dd1b68fa8",
            "download 0",
            "kad download 0",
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
    assert!(html.contains("<td class=\"num\">3</td>"));
    assert!(html.contains("<td class=\"num\">—</td>"));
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
            ..SearchOrder::default()
        },
    );
    assert!(pending.contains("Searching eDonkey + Kad…"));
    assert!(pending.contains("role=\"status\""));
    assert!(pending.contains("content=\"2;URL=/search?sort=size&amp;dir=desc\""));

    state.search_pending = false;
    let empty = render_search(&state, SearchOrder::default());
    assert!(empty.contains("<p class=\"muted\">No results.</p>"));
    assert!(empty.contains("Try a different file name or check that eDonkey/Kad are connected."));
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
    assert!(server.contains("window.enhancePrioritySelect("));
    assert!(server.contains("'server-priority'"));
    assert!(!server.contains("button.textContent"));
    assert!(!server.contains("setActionStatus"));
    assert!(server.contains("loadUrlForm"));
    assert!(server.contains("endpoint: '/servers/load-url'"));
    assert!(server.contains("endpoint: '/servers/load-file'"));
    assert!(server.contains("saving: window.tr('Working…')"));
    assert!(server.contains("successFromResponse: true"));
    assert!(server.contains("reload: true"));
    assert!(server.contains("contentType: 'application/octet-stream'"));

    let files = render_files(&state);
    assert!(files.contains("data-shared-priority"));
    assert!(files.contains("data-current=\"1\""));
    assert!(files.contains("aria-live=\"polite\""));
    assert!(files.contains("window.enhancePrioritySelect("));
    assert!(files.contains("'shared-priority'"));

    let config = render_config(&state);
    assert!(config.contains("data-config-key=\"Language\""));
    assert!(config.contains("fetch('/config'"));
    assert!(!config.contains("config-toast"));
    assert!(config.contains("window.showToast(text"));
    assert!(config.contains("setStatus(window.tr('Saving…'), 'saving')"));
    assert!(config.contains("setStatus(window.tr('Saved'), 'saved')"));
    assert!(config.contains("setStatus(window.tr('Error') + ': ' + error.message, 'error-text')"));
    assert!(config.contains("control.value = lastSaved"));
    assert!(config.contains("setTimeout(save, 500)"));

    let page = page_shell_with_logout("Home", "Home", None, true, "<p>content</p>");
    assert!(page.contains("id=\"app-toast\" class=\"toast\""));
    assert_eq!(page.matches("class=\"toast\" role=\"status\"").count(), 1);
    assert!(page.contains("window.showToast = function"));
    assert!(page.contains("window.flashToast = function"));
    assert!(page.contains("window.enhanceForm = function"));
    assert!(page.contains("window.enhancePrioritySelect = function"));
    assert!(page.contains("fetch(options.endpoint"));
    assert!(page.contains("fetch('/control'"));
    assert!(page.contains("setStatus(window.tr('Saving…'), 'saving')"));
    assert!(page.contains("setStatus(window.tr('Saved'), 'saved')"));
    assert!(page.contains("setStatus(window.tr('Error') + ': ' + error.message, 'error-text')"));
    assert!(page.contains("select.value = last"));
    assert!(page.contains("sessionStorage"));
    assert!(page.contains("button.setAttribute('aria-busy', 'true')"));
    assert!(!page.contains("button.textContent"));
    assert!(page.contains("form[action=\"/control\"]"));
    assert!(page.contains("case 'stop': return [window.tr('Stopping…'), window.tr('Stopped')]"));
    assert!(page.contains("case 'resume': return [window.tr('Resuming…'), window.tr('Resumed')]"));
    assert!(
        page.contains("case 'cancel': return [window.tr('Cancelling…'), window.tr('Cancelled')]")
    );
    assert!(page.contains("window.location.reload()"));
    assert!(page.contains("form.addEventListener('submit'"));
    assert!(page.contains("id=\"confirm-modal\" class=\"modal-backdrop\" hidden"));
    assert!(page.contains("role=\"dialog\" aria-modal=\"true\" aria-labelledby=\"confirm-title\""));
    assert!(page.contains("id=\"confirm-title\""));
    assert!(page.contains("id=\"confirm-keep\""));
    assert!(page.contains("id=\"confirm-ok\""));
    assert!(page.contains("form.getAttribute('data-confirm')"));
    assert!(page.contains("confirmKeep.addEventListener('click', closeConfirm)"));
    assert!(page.contains("confirmOk.addEventListener('click'"));
    assert!(page.contains("event.key === 'Escape'"));
    assert!(page.contains("function performControl(form)"));
}

#[test]
fn home_forms_report_inline_feedback_and_refresh_state() {
    let home = render_home(&WebState::default());
    let page = page_shell_with_logout("Home", "Home", None, true, &home);
    assert!(!home.contains("<details"));
    assert!(home.contains("class=\"quick-add\""));
    assert!(home.contains("window.enhanceForm"));
    assert!(home.contains("endpoint: '/add-link'"));
    assert!(home.contains("endpoint: '/bt-upload'"));
    assert!(home.contains("saving: window.tr('Sending…')"));
    assert!(home.contains("successMessage: window.tr('Added')"));
    assert!(home.contains("successUrl: '/'"));
    assert!(home.contains("contentType: 'application/octet-stream'"));
    assert!(home.contains("Choose a .torrent file"));
    assert!(home.contains("input[type=\"file\"]"));
    assert!(!home.contains("button.textContent"));
    assert!(page.contains("fetch(options.endpoint"));
    assert!(page.contains("window.showToast(options.saving || window.tr('Saving…'), 'saving')"));
    assert!(page.contains("window.flashToast(message, 'saved')"));
    assert!(
        page.contains("window.showToast(window.tr('Error') + ': ' + error.message, 'error-text')")
    );
    assert!(page.contains("input.setAttribute('aria-invalid', 'true')"));
    assert!(page.contains("window.location.href = options.successUrl"));
    assert!(!home.contains("setInterval(refreshStatus, 1000)"));
    assert!(!home.contains("fetch('/api/status'"));
    assert!(home.contains("new EventSource('/api/v1/events')"));
    assert!(home.contains("refreshStatus(JSON.parse(event.data))"));
    assert!(home.contains("querySelectorAll('[data-upload-index]')"));
    assert!(home.contains("querySelectorAll('[data-torrent-upload-id]')"));
    assert!(home.contains("download.peers_downloading"));
    assert!(home.contains("function formatSpeed"));
    assert!(home.contains("document.hidden"));
    assert!(!home.contains("progress-peers"));
    assert!(home.contains("<div class=\"quick-add\">"));
    assert!(!home.contains("<details"));
    assert_eq!(
        home.matches("<button type=\"submit\">Add</button>").count(),
        1
    );
    assert_eq!(
        home.matches("<button type=\"submit\">Upload</button>")
            .count(),
        1
    );
    assert!(!home.contains("aria-label=\"Network filter\""));
    assert!(!home.contains("Kad network"));
}

#[test]
fn empty_tables_use_mobile_friendly_layout_class() {
    let empty_home = render_home(&WebState::default());
    assert!(empty_home.contains("<table class=\"data-table empty-table downloads-table\">"));
    assert!(empty_home.contains(
            "<colgroup><col class=\"col-info\"><col class=\"col-name\"><col class=\"col-network\"><col class=\"col-size\"><col class=\"col-progress\"><col class=\"col-speed\"><col class=\"col-peers\"><col class=\"col-controls\"></colgroup>"
        ));
    assert!(empty_home.contains(
        "<td class=\"empty\" colspan=\"8\">Empty — add an eDonkey link or a torrent above.</td>"
    ));
    assert!(empty_home.contains("<td class=\"empty\" colspan=\"6\">Empty — uploads appear here when peers request shared files.</td>"));
    assert!(empty_home.contains(".empty-table thead{display:none}"));
    let empty_files = render_files(&WebState::default());
    assert!(empty_files.contains("<table class=\"data-table empty-table files-table\">"));
    let empty_servers = render_server(&WebState::default());
    assert!(empty_servers.contains("<table class=\"data-table empty-table servers-table\">"));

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
        speed: 0,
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
    let populated_html = [
        (
            render_home(&populated),
            "<table class=\"data-table downloads-table\">",
        ),
        (
            render_files(&populated),
            "<table class=\"data-table files-table\">",
        ),
        (
            render_server(&populated),
            "<table class=\"data-table servers-table\">",
        ),
    ];
    for (html, expected) in populated_html {
        assert!(html.contains(expected), "{html}");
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
    assert!(html.contains("<span class=\"badge neutral\">Not Connected</span>"));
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

#[test]
fn match_controls_render_candidates_and_find_buttons() {
    let mut state = WebState {
        ed2k_search_results: vec![SearchRow {
            name: "match.bin".into(),
            size: 2048,
            hash: "aa".into(),
            sources: 2,
        }],
        kad_search_results: vec![SearchRow {
            name: "kad-match.bin".into(),
            size: 4096,
            hash: "bb".into(),
            sources: 0,
        }],
        ..WebState::default()
    };
    let search = render_search(&state, SearchOrder::default());
    assert!(search.contains("action=\"/search-match\""));
    assert!(search.contains(">Find torrent</button>"));
    assert!(search.contains("name=\"engine\" value=\"ed2k\""));
    assert!(search.contains("name=\"engine\" value=\"kad\""));
    assert!(search.contains("name=\"index\" value=\"0\""));

    let live = bt_controls(Lang::En, 2, "movie.bin", false);
    assert!(!live.contains("action=\"/bt-match\""));
    assert!(live.contains("value=\"bt-pause\""));

    state.match_query = "Movie 2024".into();
    state.match_candidates = vec![
        MatchRow {
            index: 0,
            source: "eDonkey".into(),
            name: "Movie<2024>.mkv".into(),
            size: 2048,
            confidence: "High".into(),
            hash: "AA".repeat(16),
            torrent_id: Some(2),
            ed2k_link: Some("ed2k://|file|Movie<2024>.mkv|2048|AA|/".into()),
            attachable: true,
            note: None,
        },
        MatchRow {
            index: 1,
            source: "Torrent file".into(),
            name: "Bundle.mkv".into(),
            size: 2048,
            confidence: "Medium".into(),
            hash: "BB".repeat(16),
            torrent_id: None,
            ed2k_link: None,
            attachable: false,
            note: Some("multi-file torrent not supported yet".into()),
        },
    ];
    let search_html = render_search(&state, SearchOrder::default());
    assert!(search_html.contains("Cross-network matches"));
    assert!(search_html.contains("Nothing is attached until you choose Attach."));
    assert!(search_html.contains("<span class=\"badge ok\">High</span>"));
    assert!(search_html.contains("<span class=\"badge neutral\">Medium</span>"));
    assert!(search_html.contains("<span>Last match query</span>: <strong>Movie 2024</strong>"));
    assert!(search_html.contains("Movie&lt;2024&gt;.mkv"));
    assert!(search_html.contains("action=\"/match-attach\""));
    assert!(search_html.contains("name=\"index\" value=\"0\""));
    assert!(search_html.contains(">Attach</button>"));
    assert!(search_html.contains("multi-file torrent not supported yet"));
    assert!(search_html.contains("ed2k://|file|Movie&lt;2024&gt;.mkv|2048|AA|/"));

    let mut home_state = WebState {
        bittorrent: vec![BtRow {
            id: 2,
            name: "Movie 2024".into(),
            state: "live".into(),
            ..BtRow::default()
        }],
        auto_matches: vec![AutoMatchRow {
            torrent_id: 2,
            query: "Movie 2024".into(),
            status: "done".into(),
            error: None,
            candidates: state.match_candidates.clone(),
        }],
        ..WebState::default()
    };
    let home = render_home(&home_state);
    assert!(home.contains("Cross-network matches"));
    assert!(home.contains("Movie&lt;2024&gt;.mkv"));
    assert!(home.contains("action=\"/match-attach\""));
    assert!(home.contains("name=\"torrent_id\" value=\"2\""));
    assert!(home.contains("name=\"index\" value=\"0\""));
    assert!(home.contains(">Attach</button>"));
    assert!(home.contains("multi-file torrent not supported yet"));
    home_state.auto_matches[0].status = "searching".into();
    home_state.auto_matches[0].candidates.clear();
    let searching = render_home(&home_state);
    assert!(searching.contains("Buscando coincidencias automáticamente"));
    assert!(searching.contains("data-auto-match-signature=\"2:searching:0\""));
}

#[test]
fn pages_localize_to_configured_language() {
    let state_for = |code: &str| WebState {
        config: vec![
            ("Language".into(), code.into()),
            ("MaxConnections".into(), "100".into()),
            ("ID".into(), "12345".into()),
        ],
        ..WebState::default()
    };
    let es = localize_html(Lang::Es, &render_home(&state_for("es-ES")));
    assert!(es.contains("<html lang=\"es-ES\">"), "{es}");
    assert!(es.contains("window.LPHANT_I18N"), "{es}");
    assert!(es.contains("Inicio"), "{es}");
    assert!(es.contains(">Añadir</button>"), "{es}");
    assert!(es.contains("Enlace eDonkey, magnet o URL .torrent"), "{es}");
    assert!(es.contains("Archivo torrent (.torrent)"), "{es}");
    assert!(es.contains(">Subir</button>"), "{es}");
    assert!(es.contains("Descargas"), "{es}");
    assert!(es.contains("Subidas"), "{es}");
    assert!(es.contains("Configuración"), "{es}");
    assert!(es.contains("\"Added\":\"Añadido\""), "{es}");
    assert!(!es.contains(">Add</button>"), "{es}");

    let eu = localize_html(Lang::Eu, &render_home(&state_for("eu-ES")));
    assert!(eu.contains("<html lang=\"eu-ES\">"), "{eu}");
    assert!(eu.contains("Hasiera"), "{eu}");
    assert!(eu.contains("Gehitu"), "{eu}");
    assert!(eu.contains(">Gehitu</button>"), "{eu}");
    assert!(eu.contains("Deskargak"), "{eu}");
    assert!(eu.contains("Bilaketa"), "{eu}");

    let fr = localize_html(Lang::Fr, &render_home(&state_for("fr-FR")));
    assert!(fr.contains("<html lang=\"fr-FR\">"), "{fr}");
    assert!(fr.contains("Accueil"), "{fr}");
    assert!(fr.contains("Ajouter"), "{fr}");
    assert!(fr.contains("Téléchargements"), "{fr}");
    assert!(fr.contains("Rechercher"), "{fr}");

    let en = localize_html(Lang::En, &render_home(&state_for("en-US")));
    assert!(en.contains("<html lang=\"en-US\">"), "{en}");
    assert!(en.contains("<div class=\"quick-add\">"), "{en}");
    assert!(en.contains(">Add</button>"), "{en}");
    assert!(en.contains("Downloads"), "{en}");
    assert!(en.contains("window.tr=function(key){return key;}"), "{en}");

    let login = localize_html(Lang::Es, &render_login(true));
    assert!(login.contains("Iniciar sesión"), "{login}");
    assert!(login.contains("Contraseña"), "{login}");
    assert!(
        login.contains("Contraseña incorrecta. Inténtalo de nuevo."),
        "{login}"
    );

    let search = localize_html(
        Lang::Es,
        &render_search(&state_for("es-ES"), SearchOrder::default()),
    );
    assert!(search.contains("Buscar en eDonkey + Kad"), "{search}");
    assert!(
        search.contains("Nombre de archivo o palabra clave"),
        "{search}"
    );
    assert!(search.contains("Resultados por página"), "{search}");
    assert!(search.contains("<span>Tamaño</span>"), "{search}");
    assert!(search.contains("<span>Disponibilidad</span>"), "{search}");
    assert!(
        search.contains("aria-label=\"Tamaño ascendente\""),
        "{search}"
    );
    assert!(!search.contains("Aplicar"), "{search}");
    assert!(!search.contains("Runs eDonkey local"), "{search}");

    let servers = localize_html(Lang::Fr, &render_server(&state_for("fr-FR")));
    assert!(
        servers.contains("Charger la liste de serveurs"),
        "{servers}"
    );
    assert!(servers.contains("Charger depuis une URL"), "{servers}");
    assert!(servers.contains("Charger depuis un fichier"), "{servers}");
    assert!(servers.contains("Serveurs eDonkey"), "{servers}");
    assert!(servers.contains("Exporter server.met"), "{servers}");

    let status = localize_html(Lang::Eu, &render_status(&state_for("eu-ES")));
    assert!(status.contains("Konektatu gabe"), "{status}");
    assert!(status.contains("Exekuzioa"), "{status}");
    assert!(status.contains("eDonkey erabiltzailea"), "{status}");

    let files = localize_html(Lang::Eu, &render_files(&state_for("eu-ES")));
    assert!(files.contains("Fitxategiak"), "{files}");
    assert!(files.contains("Tamaina osoa"), "{files}");
    assert!(files.contains("Partekatutako karpetak"), "{files}");
    assert!(files.contains("Partekatutako fitxategiak"), "{files}");

    let config = localize_html(Lang::Fr, &render_config(&state_for("fr-FR")));
    assert!(config.contains("Configuration"), "{config}");
    assert!(config.contains("Langue"), "{config}");
    assert!(config.contains("Español"), "{config}");
    assert!(config.contains("Euskara"), "{config}");
    assert!(config.contains("Français"), "{config}");
    assert!(config.contains("Enregistrer"), "{config}");
    assert!(config.contains("Lecture seule"), "{config}");
}

#[test]
fn http_pages_apply_configured_language_and_js_catalog() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    state
        .write()
        .unwrap()
        .config
        .push(("Language".into(), "es-ES".into()));
    let worker = std::thread::spawn(move || {
        for _ in 0..2 {
            let _ = server.serve_once();
        }
    });
    let es = http_request(address, "GET", "/", None, "");
    assert!(es.starts_with("HTTP/1.1 200 OK"), "{es}");
    assert!(es.contains("<html lang=\"es-ES\">"), "{es}");
    assert!(es.contains("Inicio"), "{es}");
    assert!(es.contains(">Añadir</button>"), "{es}");
    assert!(es.contains("Descargas"), "{es}");
    assert!(es.contains("window.LPHANT_I18N"), "{es}");
    assert!(es.contains("\"Home\":\"Inicio\""), "{es}");
    assert!(es.contains("\"Added\":\"Añadido\""), "{es}");
    assert!(es.contains("window.tr('Saving…')"), "{es}");

    state.write().unwrap().config = vec![("Language".into(), "eu-ES".into())];
    let eu = http_request(address, "GET", "/", None, "");
    assert!(eu.starts_with("HTTP/1.1 200 OK"), "{eu}");
    assert!(eu.contains("<html lang=\"eu-ES\">"), "{eu}");
    assert!(eu.contains("Hasiera"), "{eu}");
    assert!(eu.contains("Gehitu"), "{eu}");
    assert!(eu.contains(">Gehitu</button>"), "{eu}");
    assert!(eu.contains("\"Home\":\"Hasiera\""), "{eu}");
    worker.join().unwrap();

    let config_state = WebState {
        config: vec![
            ("Language".into(), "eu-ES".into()),
            ("MaxConnections".into(), "100".into()),
        ],
        ..WebState::default()
    };
    let config = localize_html(Lang::Eu, &render_config(&config_state));
    assert!(
        config.contains("<option value=\"eu-ES\" selected>Euskara</option>"),
        "{config}"
    );
    assert!(config.contains("Hizkuntza"), "{config}");
    assert!(config.contains("Konfigurazioa"), "{config}");
}

#[test]
fn home_details_toggle_and_panels_render() {
    let state = WebState {
        downloads: vec![DownloadRow {
            name: "file.bin".into(),
            size: 100,
            progress: 50,
            speed: 10,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 1,
            peers_connected: 2,
            error: Some("boom".into()),
            known_sources: 3,
            retry_pending: true,
        }],
        uploads: vec![UploadRow {
            peer_name: "peer".into(),
            requested: 100,
            granted: 50,
            speed: 700,
            status: "uploading".into(),
            network: Network::Ed2k,
        }],
        bittorrent: vec![BtRow {
            id: 7,
            name: "torrent.bin".into(),
            state: "live".into(),
            progress_bytes: 50,
            total_bytes: 100,
            uploaded_bytes: 10,
            info_hash: "ab".into(),
            download_bytes_per_sec: 20,
            upload_bytes_per_sec: 30,
            finished: false,
            live_peers: 1,
            seeders: 1,
            connecting_peers: 0,
            queued_peers: 0,
            peers: vec![BtPeerRow {
                address: "203.0.113.5:51413".into(),
                state: "live".into(),
                client: "qBittorrent".into(),
                uploaded_bytes: 512,
                fetched_bytes: 4096,
            }],
        }],
        bt_dht: Some(BtDhtRow {
            enabled: true,
            listen_addr: "0.0.0.0:33355".into(),
            id: "00112233445566778899aabbccddeeff".into(),
            ipv4_nodes: 4,
            ipv6_nodes: 0,
            outstanding_requests: 1,
        }),
        bt_trackers: vec![BtTrackerRow {
            torrent_id: 7,
            torrent_name: "torrent.bin".into(),
            url: "http://tracker.example/announce?passkey=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
            status: "ok".into(),
            latency_ms: Some(12),
            ..BtTrackerRow::default()
        }],
        hybrid_listeners: vec![HybridListenerRow {
            name: "torrent.bin".into(),
            address: "0.0.0.0:51414".into(),
            error: None,
        }],
        auto_matches: vec![AutoMatchRow {
            torrent_id: 7,
            query: "torrent.bin".into(),
            status: "done".into(),
            error: None,
            candidates: vec![MatchRow {
                index: 0,
                source: "Kad".into(),
                name: "torrent.bin".into(),
                size: 100,
                confidence: "High".into(),
                hash: "aa".repeat(16),
                torrent_id: Some(7),
                ed2k_link: Some(format!(
                    "ed2k://|file|torrent.bin|100|{}|/",
                    "AA".repeat(16)
                )),
                attachable: true,
                note: None,
            }],
        }],
        ..WebState::default()
    };
    let html = render_home(&state);
    assert!(html.contains("<div class=\"quick-add\">"));
    assert!(!html.contains("<details"));
    assert!(html.contains(
        "<form id=\"add-link-form\" class=\"quick-add-link\" method=\"post\" action=\"/add-link\">"
    ));
    assert!(html.contains(
        "<form id=\"bt-upload-form\" class=\"quick-add-upload\" method=\"post\" action=\"/bt-upload\">"
    ));
    assert!(html.contains("type=\"file\""));
    assert!(html.contains("<h2>Downloads</h2>"));
    assert!(html.contains("<h2>Uploads</h2>"));
    assert!(html.contains(
        "class=\"details-toggle\" aria-expanded=\"false\" aria-controls=\"download-detail-0\""
    ));
    assert!(html.contains("<tr class=\"detail-row\" id=\"download-detail-0\" hidden>"));
    assert!(html.contains("<th class=\"details-cell\">Info</th>"));
    assert!(!html.contains("<th>Details</th>"));
    assert!(html.contains("aria-label=\"View details of file.bin\""));
    assert!(html.contains("title=\"Details\""));
    assert!(html.contains("<circle cx=\"12\" cy=\"12\" r=\"9\"/>"));
    assert!(html.contains("<path d=\"M12 11v5\"/>"));
    assert!(html.contains("<path d=\"M12 7.5h.01\"/>"));
    assert!(!html.contains("details-chevron"));
    assert!(!html.contains("details-label"));
    assert!(
        html.find("<td class=\"details-cell\"><button").unwrap()
            < html
                .find("<td class=\"cell-name\" data-label=\"Name\">file.bin</td>")
                .unwrap()
    );
    assert!(html.contains("target.scrollIntoView({ behavior: behavior, block: 'nearest' })"));
    assert!(html.contains("prefers-reduced-motion: reduce"));
    assert!(html.contains("window.requestAnimationFrame(reveal)"));
    assert!(html.contains("setDetailOpen(button, open, open)"));
    assert!(html.contains("<dt>Error</dt><dd><span class=\"detail-error\">boom</span></dd>"));
    assert!(html.contains("<dt>Known sources</dt><dd>3</dd>"));
    assert!(html.contains("<dt>Retry pending</dt><dd>Yes</dd>"));
    assert!(html.contains(
        "class=\"details-toggle\" aria-expanded=\"false\" aria-controls=\"torrent-detail-7\""
    ));
    assert!(html.contains("<tr class=\"detail-row\" id=\"torrent-detail-7\" hidden>"));
    assert!(html.contains("<h3>Torrent peers</h3>"));
    assert!(html.contains("<ul class=\"detail-list peer-list\">"));
    assert!(html.contains("<ul class=\"detail-list tracker-list\">"));
    assert!(html.contains("<code class=\"detail-link tracker-url\">http://tracker.example/announce?passkey=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef</code>"));
    assert!(html.contains("<ul class=\"detail-list match-list\">"));
    assert!(!html.contains("bt-trackers-table"));
    assert!(html.contains(".detail-panel code,.detail-panel summary,.detail-panel a{overflow-wrap:anywhere;word-break:break-word;white-space:normal}"));
    assert!(html.contains(".detail-item{display:grid;gap:8px;min-width:0;padding:12px;border:1px solid var(--line);border-radius:var(--radius-sm);background:var(--surface-subtle)}"));
    assert!(html.contains("@media(max-width:1024px){"));
    assert!(html.contains(
        ".downloads-table,.uploads-table{display:block;width:100%;min-width:0;table-layout:auto}"
    ));
    assert!(html.contains("<h3>BitTorrent diagnostics</h3>"));
    assert!(html.contains("0.0.0.0:33355"));
    assert!(html.contains("Hybrid seeding listener"));
    assert!(html.contains("0.0.0.0:51414"));
    assert!(html.contains("<h3>Cross-network matches</h3>"));
    assert!(html.contains("name=\"torrent_id\" value=\"7\""));
    assert!(html.contains("name=\"index\" value=\"0\""));
    assert!(html.contains(">Attach</button>"));
    assert!(html.contains("<tr class=\"detail-row\" id=\"upload-detail-0\" hidden>"));
    assert!(
        html.contains("<code class=\"detail-upload-speed\" title=\"700 bytes/s\">700 B/s</code>")
    );
    assert!(html.contains("<code class=\"detail-upload-speed\" title=\"30 bytes/s\">30 B/s</code>"));
    assert!(html.contains("function updateUploadSpeed(row, bytesPerSec)"));
    assert!(html.contains("row.querySelector('[data-details-toggle]')"));
    assert!(html.contains("detailRow.querySelector('.detail-upload-speed')"));
    assert!(html.contains("data-auto-match-signature=\"7:done:1\""));
    assert!(html.contains("function setDetailOpen"));
    assert!(html.contains("event.key !== 'Escape'"));
    assert!(html.contains("sessionStorage.getItem('lphant-open-detail')"));
    assert!(html.contains("data-auto-match-signature"));
    let json = render_json(&state);
    assert!(
        json.contains(
            "\"auto_matches\":[{\"torrent_id\":7,\"query\":\"torrent.bin\",\"status\":\"done\",\"error\":null,\"candidates\":[{\"index\":0,\"source\":\"Kad\",\"name\":\"torrent.bin\",\"size\":100,\"confidence\":\"High\""
        ),
        "{json}"
    );
}

#[test]
fn match_attach_handler_forwards_torrent_scoped_command() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    let worker = std::thread::spawn(move || server.serve_once());
    let response = http_request(
        address,
        "POST",
        "/match-attach",
        None,
        "torrent_id=2&index=0&return_to=%2F",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /\r\n"), "{response}");
    worker.join().unwrap().unwrap();
    let state = state.read().unwrap();
    assert_eq!(state.pending_commands, vec!["match-attach 2 0".to_string()]);
    assert!(state.match_pending);
}

#[test]
fn match_handlers_queue_foreground_commands_and_mark_pending() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    let worker = std::thread::spawn(move || {
        for _ in 0..5 {
            let _ = server.serve_once();
        }
    });

    let response = http_request(
        address,
        "POST",
        "/search-match",
        None,
        "engine=ed2k&index=1",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /search"), "{response}");
    assert!(state.read().unwrap().match_pending);

    let response = http_request(address, "POST", "/search-match", None, "engine=kad&index=2");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /search"), "{response}");

    let response = http_request(address, "POST", "/bt-match", None, "id=5");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /bittorrent"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/match-attach",
        None,
        "index=3&return_to=%2Fbittorrent",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /bittorrent"), "{response}");

    let bad = http_request(address, "POST", "/search-match", None, "index=1");
    assert!(bad.starts_with("HTTP/1.1 400"), "{bad}");

    worker.join().unwrap();
    let state = state.read().unwrap();
    assert_eq!(
        state.pending_commands,
        vec![
            "match-torrent ed2k 1".to_string(),
            "match-torrent kad 2".to_string(),
            "match-torrent 5".to_string(),
            "match-attach 3".to_string(),
        ]
    );
    assert!(state.match_pending);
}

#[cfg(unix)]
#[test]
fn match_handlers_forward_to_daemon_socket() {
    let (socket_path, received, mock) = spawn_mock_control_socket(4);
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    state.write().unwrap().control_socket = Some(socket_path.clone());
    let worker = std::thread::spawn(move || {
        for _ in 0..4 {
            let _ = server.serve_once();
        }
    });

    let response = http_request(
        address,
        "POST",
        "/search-match",
        None,
        "engine=ed2k&index=1",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /search"), "{response}");
    let response = http_request(address, "POST", "/search-match", None, "engine=kad&index=2");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /search"), "{response}");
    let response = http_request(address, "POST", "/bt-match", None, "id=4");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /bittorrent"), "{response}");
    let response = http_request(
        address,
        "POST",
        "/match-attach",
        None,
        "index=3&return_to=%2Fsearch",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /search"), "{response}");

    worker.join().unwrap();
    mock.join().unwrap();
    assert_eq!(
        received.lock().unwrap().as_slice(),
        [
            "match-torrent ed2k 1",
            "match-torrent kad 2",
            "match-torrent 4",
            "match-attach 3",
        ]
    );
    assert!(!state.read().unwrap().match_pending);
    let _ = std::fs::remove_file(&socket_path);
}

#[test]
fn match_post_rejects_invalid_inputs() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let worker = std::thread::spawn(move || {
        for _ in 0..4 {
            let _ = server.serve_once();
        }
    });
    for (path, body) in [
        ("/search-match", "engine=ed2k&index=bad"),
        ("/search-match", "engine=torrent&index=0"),
        ("/bt-match", "id=bad"),
        ("/match-attach", "index=bad"),
    ] {
        let response = http_request(address, "POST", path, None, body);
        assert!(
            response.starts_with("HTTP/1.1 400"),
            "{path} {body}: {response}"
        );
    }
    worker.join().unwrap();
}

#[test]
fn bt_diagnostics_render_and_status_json() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    {
        let state = server.state();
        let mut state = state.write().unwrap();
        state.bt_dht = Some(BtDhtRow {
            enabled: true,
            listen_addr: "0.0.0.0:51500".into(),
            id: "00112233445566778899aabbccddeeff".into(),
            ipv4_nodes: 8,
            ipv6_nodes: 2,
            outstanding_requests: 1,
        });
        state.bt_trackers_enabled = false;
        state.bittorrent.push(BtRow {
            id: 0,
            name: "payload.bin".into(),
            state: "live".into(),
            ..BtRow::default()
        });
        state.bt_trackers = vec![
            BtTrackerRow {
                torrent_id: 0,
                torrent_name: "payload<1>.bin".into(),
                url: "http://tracker.example/announce".into(),
                status: "ok".into(),
                error: None,
                latency_ms: Some(42),
                interval_secs: Some(1800),
                seeders: Some(4),
                leechers: Some(2),
                peers: Some(3),
                checked_secs_ago: Some(5),
            },
            BtTrackerRow {
                torrent_id: 0,
                torrent_name: "payload<1>.bin".into(),
                url: "udp://tracker.example:80/announce".into(),
                status: "error".into(),
                error: Some("tracker timed out <x>".into()),
                latency_ms: Some(3000),
                interval_secs: None,
                seeders: None,
                leechers: None,
                peers: None,
                checked_secs_ago: Some(12),
            },
            BtTrackerRow {
                torrent_id: 0,
                torrent_name: "payload<1>.bin".into(),
                url: "https://tracker.example/announce".into(),
                status: "configured".into(),
                error: None,
                latency_ms: None,
                interval_secs: None,
                seeders: None,
                leechers: None,
                peers: None,
                checked_secs_ago: None,
            },
        ];
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..2 {
            let _ = server.serve_once();
        }
    });
    let home = http_request(address, "GET", "/bittorrent", None, "");
    assert!(home.starts_with("HTTP/1.1 200 OK"), "{home}");
    assert!(home.contains("<h3>BitTorrent diagnostics</h3>"));
    assert!(home.contains("<span class=\"badge ok\">Enabled</span>"));
    assert!(home.contains("0.0.0.0:51500"));
    assert!(home.contains("00112233445566778899aabbccddeeff"));
    assert!(home.contains("Tracker announces are disabled for this session."));
    assert!(home.contains("http://tracker.example/announce"));
    assert!(home.contains("udp://tracker.example:80/announce"));
    assert!(home.contains("https://tracker.example/announce"));
    assert!(home.contains("<span class=\"badge ok\">OK</span>"));
    assert!(home.contains("<span class=\"badge danger\">Error</span>"));
    assert!(home.contains("<span class=\"badge neutral\">Configured</span>"));
    assert!(home.contains("· IPv4 8 · IPv6 2 · <span>outstanding</span> 1"));
    assert!(home.contains("<ul class=\"detail-list tracker-list\">"));
    assert!(home.contains("<li class=\"detail-item tracker-item\">"));
    assert!(home.contains(
        "<code class=\"detail-link tracker-url\">http://tracker.example/announce</code>"
    ));
    assert!(home.contains("42 ms"));
    assert!(home.contains("1800 s"));
    assert!(home.contains("tracker timed out &lt;x&gt;"));
    assert!(home.contains("5s ago"));
    assert!(home.contains("never"));
    assert!(home.contains("action=\"/bt-probe\""));
    assert!(home.contains(">Check trackers</button>"));

    let response = http_request(address, "GET", "/api/status", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains(
        "\"bt_dht\":{\"enabled\":true,\"listen_addr\":\"0.0.0.0:51500\",\"id\":\"00112233445566778899aabbccddeeff\",\"ipv4_nodes\":8,\"ipv6_nodes\":2,\"outstanding_requests\":1}"
    ));
    assert!(response.contains("\"bt_trackers_enabled\":false"));
    assert!(response.contains(
        "\"bt_trackers\":[{\"torrent_id\":0,\"torrent_name\":\"payload<1>.bin\",\"url\":\"http://tracker.example/announce\",\"status\":\"ok\",\"error\":null,\"latency_ms\":42,\"interval_secs\":1800,\"seeders\":4,\"leechers\":2,\"peers\":3,\"checked_secs_ago\":5}"
    ));
    assert!(response.contains(
        "\"url\":\"udp://tracker.example:80/announce\",\"status\":\"error\",\"error\":\"tracker timed out <x>\",\"latency_ms\":3000"
    ));
    worker.join().unwrap();
}

#[test]
fn bt_diagnostics_render_disabled_and_pending_states() {
    let mut state = WebState {
        bt_dht: Some(BtDhtRow::default()),
        ..WebState::default()
    };
    let mut torrent = BtRow {
        id: 4,
        name: "payload.bin".into(),
        state: "live".into(),
        ..BtRow::default()
    };
    state.bittorrent.push(torrent.clone());
    let html = render_home(&state);
    assert!(html.contains("<h3>BitTorrent diagnostics</h3>"));
    assert!(html.contains("DHT <span class=\"badge neutral\">Disabled</span>"));
    assert!(html.contains("No trackers configured."));
    state.bt_probe_pending = true;
    let pending = render_home(&state);
    assert!(pending.contains("Checking trackers…"));
    assert!(pending.contains("window.location.reload()"));
    let default_home = render_home(&WebState::default());
    assert!(!default_home.contains("<h3>BitTorrent diagnostics</h3>"));
    let controls = bt_controls(Lang::En, 4, "payload.bin", false);
    assert!(controls.contains("class=\"controls bt-controls\""));
    assert!(!controls.contains("action=\"/bt-probe\""));
    assert!(!controls.contains("action=\"/bt-match\""));
    assert!(controls.contains("value=\"bt-pause\""));
    state.bt_probe_pending = false;
    state.bt_trackers.push(BtTrackerRow {
        torrent_id: 4,
        torrent_name: "payload.bin".into(),
        url: "http://tracker.example/announce".into(),
        status: "configured".into(),
        ..BtTrackerRow::default()
    });
    let with_tracker = render_home(&state);
    assert!(with_tracker.contains("action=\"/bt-probe\""));
    assert!(with_tracker.contains("name=\"id\" value=\"4\""));
    assert!(with_tracker.contains(">Check trackers</button>"));
    assert!(with_tracker.contains("action=\"/bt-match\""));
    assert!(with_tracker.contains(">Search matches</button>"));

    let mut enabled_empty = WebState {
        bt_dht: Some(BtDhtRow {
            enabled: true,
            ..BtDhtRow::default()
        }),
        ..WebState::default()
    };
    enabled_empty.bittorrent.push({
        torrent.state = "live".into();
        torrent
    });
    let dht_only = render_home(&enabled_empty);
    assert!(dht_only.contains(
        "dht-only"
            .to_string()
            .replace("dht-only", "payload.bin")
            .as_str()
    ));
    assert!(dht_only.contains("No trackers configured; peer discovery uses DHT."));
    assert!(dht_only.contains("action=\"/bt-match\""));
    assert!(!dht_only.contains("action=\"/bt-probe\""));
    assert!(!dht_only.contains(">Check trackers</button>"));
}

#[test]
fn bt_diagnostics_render_hybrid_seeding_listeners_and_json() {
    let state = WebState {
        bittorrent: vec![
            BtRow {
                id: 1,
                name: "hybrid<1>.bin".into(),
                state: "live".into(),
                ..BtRow::default()
            },
            BtRow {
                id: 2,
                name: "blocked.bin".into(),
                state: "live".into(),
                ..BtRow::default()
            },
        ],
        hybrid_listeners: vec![
            HybridListenerRow {
                name: "hybrid<1>.bin".into(),
                address: "0.0.0.0:51414".into(),
                error: None,
            },
            HybridListenerRow {
                name: "hybrid<1>.bin".into(),
                address: "0.0.0.0:51415".into(),
                error: None,
            },
            HybridListenerRow {
                name: "blocked.bin".into(),
                address: String::new(),
                error: Some("bind 0.0.0.0:51414: Address already in use".into()),
            },
        ],
        ..WebState::default()
    };
    let html = render_home(&state);
    assert!(html.contains("<h3>BitTorrent diagnostics</h3>"));
    assert!(html.contains("hybrid&lt;1&gt;.bin"));
    assert!(html.contains("<span class=\"badge ok\">Listening</span>"));
    assert!(html.contains("0.0.0.0:51414"));
    assert!(html.contains("<span class=\"badge danger\">Bind error</span>"));
    assert!(html.contains("blocked.bin"));
    assert!(html.contains("bind 0.0.0.0:51414: Address already in use"));
    let json = render_json(&state);
    assert!(
        json.contains(
            "\"hybrid_listeners\":[{\"name\":\"hybrid<1>.bin\",\"address\":\"0.0.0.0:51414\",\"error\":null},{\"name\":\"hybrid<1>.bin\",\"address\":\"0.0.0.0:51415\",\"error\":null},{\"name\":\"blocked.bin\",\"address\":\"\",\"error\":\"bind 0.0.0.0:51414: Address already in use\"}]"
        ),
        "{json}"
    );
}

#[test]
fn bt_probe_handler_queues_foreground_and_reports_bad_input() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    let worker = std::thread::spawn(move || {
        for _ in 0..2 {
            let _ = server.serve_once();
        }
    });
    let response = http_request(address, "POST", "/bt-probe", None, "id=4");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /bittorrent"), "{response}");
    let bad = http_request(address, "POST", "/bt-probe", None, "id=bad");
    assert!(bad.starts_with("HTTP/1.1 400"), "{bad}");
    worker.join().unwrap();
    let state = state.read().unwrap();
    assert_eq!(state.pending_commands, vec!["bt probe 4".to_string()]);
    assert!(state.bt_probe_pending);
}

#[cfg(unix)]
#[test]
fn bt_probe_handler_forwards_to_daemon_socket() {
    let (socket_path, received, mock) = spawn_mock_control_socket(1);
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    state.write().unwrap().control_socket = Some(socket_path.clone());
    let worker = std::thread::spawn(move || server.serve_once());
    let response = http_request(address, "POST", "/bt-probe", None, "id=7&return_to=%2F");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /\r\n"), "{response}");
    worker.join().unwrap().unwrap();
    mock.join().unwrap();
    assert_eq!(received.lock().unwrap().as_slice(), ["bt probe 7"]);
    assert!(!state.read().unwrap().bt_probe_pending);
    let _ = std::fs::remove_file(&socket_path);
}

#[test]
fn status_page_renders_port_forwarding_summary() {
    let state = WebState {
        port_forward: Some(PortForwardRow {
            backend: Some("NAT-PMP".into()),
            gateway: Some("192.168.1.1".into()),
            local_ip: Some("192.168.1.10".into()),
            external_ip: Some("203.0.113.5".into()),
            mappings: vec!["TCP 4662".into(), "UDP 4672".into()],
            error: None,
        }),
        ..WebState::default()
    };
    let html = render_status(&state);
    assert!(html.contains("<th>Port mapping</th>"), "{html}");
    assert!(
        html.contains(
            "NAT-PMP · gateway 192.168.1.1 · local 192.168.1.10 · external 203.0.113.5 · TCP 4662, UDP 4672"
        ),
        "{html}"
    );

    let unavailable = render_status(&WebState {
        port_forward: Some(PortForwardRow {
            error: Some("no gateway".into()),
            ..PortForwardRow::default()
        }),
        ..WebState::default()
    });
    assert!(
        unavailable.contains("Unavailable: no gateway"),
        "{unavailable}"
    );
}

#[test]
fn status_page_renders_ip_filter_summary() {
    let filtered = render_status(&WebState {
        ip_filter: Some("12 entries from 2 file(s), 3 blocked ranges".into()),
        ..WebState::default()
    });
    assert!(
        filtered.contains("<th>IP filter</th><td>12 entries from 2 file(s), 3 blocked ranges</td>"),
        "{filtered}"
    );
}

#[test]
fn metrics_endpoint_renders_prometheus_gauges_behind_login() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    {
        let state = server.state();
        let mut state = state.write().unwrap();
        state.password = Some(lphant_core::md5::md5_hex(b"secret"));
        state.downloads.push(DownloadRow {
            name: "file.bin".into(),
            size: 1_000,
            progress: 250,
            speed: 42,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 1,
            peers_connected: 1,
            error: None,
            known_sources: 2,
            retry_pending: false,
        });
        state.disk_free_bytes = Some(9_000);
        state.write_limit_bps = Some(128 * 1024);
        state.write_bytes = 4_096;
        state.reputation = Some(ReputationRow {
            corrupt_bytes: 300,
            banned_peers: 1,
            tracked_peers: 3,
        });
        state.port_forward = Some(PortForwardRow {
            backend: Some("natpmp".into()),
            ..Default::default()
        });
        state.startup_diag = StartupDiagRow {
            shared_cache_exact: 3,
            shared_cache_grace: 2,
            shared_cache_miss: 1,
            shared_cache_deferred: 4,
            shared_hash_bytes: 8_192,
            shared_hash_nanos: 2_500_000_000,
            bt_restore_nanos: 500_000_000,
            bt_restore_torrents: 1,
            bt_restore_state: "live=1".into(),
            bt_restore_settled_nanos: 3_000_000_000,
        };
    }

    let worker = std::thread::spawn(move || {
        for _ in 0..3 {
            server.serve_once().unwrap();
        }
    });
    let response = http_request(address, "GET", "/metrics", None, "");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    let login = http_request(address, "POST", "/login", None, "password=secret");
    let cookie = session_cookie(&login);
    let response = http_request(address, "GET", "/metrics", Some(&cookie), "");
    worker.join().unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains("text/plain; version=0.0.4"), "{response}");
    assert!(response.contains("lphant_download_speed_bytes_per_second 42"));
    assert!(response.contains("lphant_downloads{state=\"active\"} 1"));
    assert!(response.contains("lphant_disk_free_bytes 9000"));
    assert!(response.contains("lphant_write_limit_bytes_per_second 131072"));
    assert!(response.contains("lphant_write_bytes_total 4096"));
    assert!(response.contains("lphant_reputation_corrupt_bytes 300"));
    assert!(response.contains("lphant_reputation_banned_peers 1"));
    assert!(response.contains("lphant_port_forward_active 1"));
    assert!(response.contains("lphant_shared_hash_cache_hits_total{kind=\"exact\"} 3"));
    assert!(response.contains("lphant_shared_hash_cache_hits_total{kind=\"grace\"} 2"));
    assert!(response.contains("lphant_shared_hash_misses_total 1"));
    assert!(response.contains("lphant_shared_hash_deferred_total 4"));
    assert!(response.contains("lphant_shared_hash_bytes_total 8192"));
    assert!(response.contains("lphant_shared_hash_duration_seconds_total 2.500000000"));
    assert!(response.contains("lphant_bittorrent_restore_duration_seconds 0.500000000"));
    assert!(response.contains("lphant_bittorrent_restore_settled_seconds 3.000000000"));
    assert!(response.contains("lphant_bittorrent_restored_torrents 1"));
    assert!(response.contains("lphant_bittorrent_restore_state_info{state=\"live=1\"} 1"));
}

#[test]
fn api_v1_status_alias_and_sse_events_stream_json() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    {
        let state = server.state();
        let mut state = state.write().unwrap();
        state.downloads.push(DownloadRow {
            name: "stream.bin".into(),
            size: 100,
            progress: 50,
            speed: 5,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 1,
            peers_connected: 1,
            error: None,
            known_sources: 2,
            retry_pending: false,
        });
    }
    let worker = std::thread::spawn(move || {
        server.serve_once().unwrap();
        server.serve_once().unwrap();
    });
    let alias = http_request(address, "GET", "/api/v1/status", None, "");
    assert!(alias.starts_with("HTTP/1.1 200 OK"), "{alias}");
    assert!(alias.contains("\"downloads\":[{\"name\":\"stream.bin\""));
    assert!(alias.contains("\"disk_free_bytes\":null"));
    assert!(alias.contains("\"reputation\":null"));

    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .write_all(b"GET /api/v1/events HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                response.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&response);
                if text.contains("event: status\ndata: ") {
                    break;
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(error) => panic!("sse read failed: {error}"),
        }
    }
    let response = String::from_utf8_lossy(&response);
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(
        response.contains("Content-Type: text/event-stream"),
        "{response}"
    );
    assert!(response.contains("retry: 5000"), "{response}");
    assert!(
        response.contains("id: 1\nevent: status\ndata: {"),
        "{response}"
    );
    assert!(response.contains("\"name\":\"stream.bin\""), "{response}");
    drop(stream);
    worker.join().unwrap();
}

#[test]
fn sse_events_push_incremental_home_and_files_updates() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    {
        let mut guard = state.write().unwrap();
        guard.downloads.push(DownloadRow {
            name: "live.bin".into(),
            size: 100,
            progress: 10,
            speed: 1,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        });
        guard.shared_files.push(SharedRow {
            name: "shared.bin".into(),
            size: 200,
            hash: "4252056eb61a3333d54aeb51bc442b8d".into(),
            priority: 1,
            path: "/tmp/shared.bin".into(),
            uploading: 0,
            waiting: 0,
            uploaded: 512,
            edk_uploaded: 512,
            bt_uploaded: 0,
        });
    }
    let worker = std::thread::spawn(move || {
        server.serve_once().unwrap();
    });
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .write_all(b"GET /api/v1/events HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = stream.read(&mut chunk).unwrap_or(0);
        if read == 0 {
            break;
        }
        response.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&response);
        if text.matches("event: status\ndata: ").count() >= 1 {
            break;
        }
    }
    let first = String::from_utf8_lossy(&response);
    assert!(first.contains("\"progress\":10"), "{first}");
    assert!(first.contains("\"uploaded\":512"), "{first}");
    {
        let mut guard = state.write().unwrap();
        guard.downloads[0].progress = 75;
        guard.downloads[0].speed = 9;
        guard.shared_files[0].uploaded = 2048;
        guard.shared_files[0].edk_uploaded = 1024;
        guard.shared_files[0].bt_uploaded = 1024;
        guard.shared_files[0].priority = 3;
    }
    loop {
        let read = stream.read(&mut chunk).unwrap_or(0);
        if read == 0 {
            break;
        }
        response.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&response);
        if text.matches("event: status\ndata: ").count() >= 2 && text.contains("\"progress\":75") {
            break;
        }
    }
    let updated = String::from_utf8_lossy(&response);
    assert!(
        updated.contains("id: 2\nevent: status\ndata: {"),
        "{updated}"
    );
    assert!(updated.contains("\"progress\":75"), "{updated}");
    assert!(updated.contains("\"speed\":9"), "{updated}");
    assert!(
        updated.contains("\"uploaded\":2048,\"edk_uploaded\":1024,\"bt_uploaded\":1024"),
        "{updated}"
    );
    assert!(updated.contains("\"priority\":3"), "{updated}");
    drop(stream);
    worker.join().unwrap();
}

fn http_request_with_range(address: SocketAddr, path: &str, range: &str) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).unwrap();
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nRange: {range}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    response
}

#[test]
fn shared_content_endpoint_serves_full_and_range_requests() {
    let dir = std::env::temp_dir().join(format!(
        "lphant-web-range-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file_path = dir.join("range.bin");
    std::fs::write(&file_path, b"0123456789").unwrap();
    let hash = "41414141414141414141414141414141";
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    {
        let state = server.state();
        let mut state = state.write().unwrap();
        state.shared_files.push(SharedRow {
            name: "range.bin".into(),
            size: 10,
            hash: hash.into(),
            priority: 2,
            path: file_path.display().to_string(),
            uploading: 0,
            waiting: 0,
            uploaded: 0,
            edk_uploaded: 0,
            bt_uploaded: 0,
        });
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..5 {
            server.serve_once().unwrap();
        }
    });
    let path = format!("/api/v1/shared/{hash}/content");

    let full = http_request(address, "GET", &path, None, "");
    assert!(full.starts_with("HTTP/1.1 200 OK"), "{full}");
    assert!(full.contains("Accept-Ranges: bytes"), "{full}");
    assert!(full.contains("Content-Length: 10"), "{full}");
    assert!(full.ends_with("\r\n\r\n0123456789"), "{full}");

    let partial = String::from_utf8(http_request_with_range(address, &path, "bytes=2-5")).unwrap();
    assert!(
        partial.starts_with("HTTP/1.1 206 Partial Content"),
        "{partial}"
    );
    assert!(partial.contains("Content-Range: bytes 2-5/10"), "{partial}");
    assert!(partial.contains("Content-Length: 4"), "{partial}");
    assert!(partial.ends_with("\r\n\r\n2345"), "{partial}");

    let open = String::from_utf8(http_request_with_range(address, &path, "bytes=7-")).unwrap();
    assert!(open.starts_with("HTTP/1.1 206 Partial Content"), "{open}");
    assert!(open.contains("Content-Range: bytes 7-9/10"), "{open}");
    assert!(open.ends_with("\r\n\r\n789"), "{open}");

    let suffix = String::from_utf8(http_request_with_range(address, &path, "bytes=-3")).unwrap();
    assert!(
        suffix.starts_with("HTTP/1.1 206 Partial Content"),
        "{suffix}"
    );
    assert!(suffix.contains("Content-Range: bytes 7-9/10"), "{suffix}");
    assert!(suffix.ends_with("\r\n\r\n789"), "{suffix}");

    let bad = String::from_utf8(http_request_with_range(address, &path, "bytes=99-")).unwrap();
    assert!(
        bad.starts_with("HTTP/1.1 416 Range Not Satisfiable"),
        "{bad}"
    );
    assert!(bad.contains("Content-Range: bytes */10"), "{bad}");

    worker.join().unwrap();
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn api_v1_control_auth_validation_and_errors() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    {
        let state = server.state();
        let mut state = state.write().unwrap();
        state.password = Some(lphant_core::md5::md5_hex(b"secret"));
        state.sessions.push("test-token".into());
        state.downloads.push(DownloadRow {
            name: "file.bin".into(),
            size: 100,
            progress: 10,
            speed: 0,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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
            live_peers: 0,
            seeders: 0,
            connecting_peers: 0,
            queued_peers: 0,
            peers: Vec::new(),
        });
        state.servers.push(ServerRow {
            name: "Server".into(),
            address: "127.0.0.1:4661".into(),
            users: 0,
            files: 0,
            priority: 1,
            connected: false,
            ping: None,
            description: String::new(),
        });
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..11 {
            let _ = server.serve_once();
        }
    });
    let cookie = Some("lphant_session=test-token");

    let response = http_request(address, "POST", "/api/v1/downloads/0/stop", None, "");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /login"), "{response}");

    let response = http_request(address, "GET", "/api/v1/downloads/0/stop", cookie, "");
    assert!(response.starts_with("HTTP/1.1 405"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");

    let response = http_request(address, "POST", "/api/v1/downloads/0/explode", cookie, "");
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");
    assert!(response.contains("\"command\":null"), "{response}");

    let response = http_request(address, "POST", "/api/v1/downloads/abc/stop", cookie, "");
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");

    let response = http_request(address, "POST", "/api/v1/downloads/9/stop", cookie, "");
    assert!(response.starts_with("HTTP/1.1 404"), "{response}");

    let response = http_request(address, "POST", "/api/v1/bittorrent/9/pause", cookie, "");
    assert!(response.starts_with("HTTP/1.1 404"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/bittorrent/3/remove",
        cookie,
        "{bad",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(response.contains("invalid JSON body"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/bittorrent/3/remove",
        cookie,
        "{\"delete_files\":\"yes\"}",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(
        response.contains("delete_files must be a boolean"),
        "{response}"
    );

    let response = http_request(address, "POST", "/api/v1/connect/2", cookie, "");
    assert!(response.starts_with("HTTP/1.1 404"), "{response}");

    let response = http_request(address, "POST", "/api/v1/disconnect/x", cookie, "");
    assert!(response.starts_with("HTTP/1.1 404"), "{response}");

    let response = http_request(address, "GET", "/api/v1/bittorrent/3/pause", cookie, "");
    assert!(response.starts_with("HTTP/1.1 405"), "{response}");

    worker.join().unwrap();
}

#[test]
fn api_v1_callback_validates_and_queues_command() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let shared = server.state();
    {
        let mut state = shared.write().unwrap();
        state.password = Some(lphant_core::md5::md5_hex(b"secret"));
        state.sessions.push("test-token".into());
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..6 {
            let _ = server.serve_once();
        }
    });
    let cookie = Some("lphant_session=test-token");

    let response = http_request(address, "POST", "/api/v1/callback/42", None, "");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /login"), "{response}");

    let response = http_request(address, "GET", "/api/v1/callback/42", cookie, "");
    assert!(response.starts_with("HTTP/1.1 405"), "{response}");

    let response = http_request(address, "POST", "/api/v1/callback/nope", cookie, "");
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(response.contains("invalid client id"), "{response}");

    let response = http_request(address, "POST", "/api/v1/callback/1/2", cookie, "");
    assert!(response.starts_with("HTTP/1.1 404"), "{response}");

    let response = http_request(address, "POST", "/api/v1/callback/42", cookie, "");
    assert!(response.starts_with("HTTP/1.1 202"), "{response}");
    assert!(
        response.contains("\"command\":\"callback 42\""),
        "{response}"
    );

    let response = http_request(address, "POST", "/api/v1/callback/0x00ABCDEF", cookie, "");
    assert!(response.starts_with("HTTP/1.1 202"), "{response}");
    assert!(
        response.contains("\"command\":\"callback 11259375\""),
        "{response}"
    );

    worker.join().unwrap();
    assert_eq!(
        shared.write().unwrap().take_commands(),
        vec!["callback 42", "callback 11259375"]
    );
}

#[test]
fn api_v1_control_foreground_queues_valid_actions() {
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
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
        });
        state.bittorrent.push(BtRow {
            id: 0,
            name: "payload.bin".into(),
            state: "live".into(),
            progress_bytes: 6,
            total_bytes: 12,
            uploaded_bytes: 0,
            info_hash: String::new(),
            download_bytes_per_sec: 0,
            upload_bytes_per_sec: 0,
            finished: false,
            live_peers: 0,
            seeders: 0,
            connecting_peers: 0,
            queued_peers: 0,
            peers: Vec::new(),
        });
        state.servers.push(ServerRow {
            name: "Server".into(),
            address: "127.0.0.1:4661".into(),
            users: 0,
            files: 0,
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

    let cases = [
        ("/api/v1/downloads/0/stop", "", "stop 0"),
        ("/api/v1/downloads/0/resume", "", "resume 0"),
        ("/api/v1/downloads/0/cancel", "", "cancel 0"),
        ("/api/v1/bittorrent/0/pause", "", "bt pause 0"),
        ("/api/v1/bittorrent/0/resume", "", "bt resume 0"),
        ("/api/v1/bittorrent/0/remove", "", "bt remove 0"),
        (
            "/api/v1/bittorrent/0/remove",
            "{\"delete_files\":true}",
            "bt remove 0 /delete",
        ),
        ("/api/v1/connect/0", "", "connect 0"),
        ("/api/v1/disconnect", "", "disconnect"),
    ];
    for (path, body, expected) in cases {
        let response = http_request(address, "POST", path, None, body);
        assert!(response.starts_with("HTTP/1.1 202"), "{path}: {response}");
        assert!(response.contains("\"ok\":true"), "{path}: {response}");
        assert!(
            response.contains(&format!("\"command\":\"{expected}\"")),
            "{path}: {response}"
        );
        assert!(
            response.contains("\"result\":\"queued"),
            "{path}: {response}"
        );
    }

    worker.join().unwrap();
    assert_eq!(
        shared.write().unwrap().take_commands(),
        vec![
            "stop 0",
            "resume 0",
            "cancel 0",
            "bt pause 0",
            "bt resume 0",
            "bt remove 0",
            "bt remove 0 /delete",
            "connect 0",
            "disconnect",
        ]
    );
}

#[cfg(unix)]
#[test]
fn api_v1_control_forwards_to_daemon_socket_and_reports_conflicts() {
    use std::os::unix::net::UnixListener;
    let socket_path = std::env::temp_dir().join(format!(
        "lphant-web-api-v1-control-{}.sock",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&socket_path);
    let listener = UnixListener::bind(&socket_path).unwrap();
    let received = Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = Arc::clone(&received);
    let mock = std::thread::spawn(move || {
        let replies = [
            "stopped 1 file(s)\n",
            "bt: paused 3\n",
            "bt pause: conflict\n",
        ];
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            recorded.lock().unwrap().push(line.trim().to_string());
            stream.write_all(reply.as_bytes()).unwrap();
            stream.flush().unwrap();
        }
    });

    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    {
        let state = server.state();
        let mut state = state.write().unwrap();
        state.control_socket = Some(socket_path.clone());
        state.downloads.push(DownloadRow {
            name: "file.bin".into(),
            size: 100,
            progress: 10,
            speed: 0,
            network: Network::Ed2k,
            stopped: false,
            peers_downloading: 0,
            peers_connected: 0,
            error: None,
            known_sources: 0,
            retry_pending: false,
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
            live_peers: 0,
            seeders: 0,
            connecting_peers: 0,
            queued_peers: 0,
            peers: Vec::new(),
        });
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..3 {
            let _ = server.serve_once();
        }
    });

    let response = http_request(address, "POST", "/api/v1/downloads/0/stop", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains("\"ok\":true"), "{response}");
    assert!(response.contains("\"command\":\"stop 0\""), "{response}");
    assert!(
        response.contains("\"result\":\"stopped 1 file(s)\""),
        "{response}"
    );

    let response = http_request(address, "POST", "/api/v1/bittorrent/3/pause", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(
        response.contains("\"result\":\"bt: paused 3\""),
        "{response}"
    );

    let response = http_request(address, "POST", "/api/v1/bittorrent/3/pause", None, "");
    assert!(response.starts_with("HTTP/1.1 409 Conflict"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");
    assert!(
        response.contains("\"result\":\"bt pause: conflict\""),
        "{response}"
    );

    worker.join().unwrap();
    mock.join().unwrap();
    assert_eq!(
        received.lock().unwrap().as_slice(),
        ["stop 0", "bt pause 3", "bt pause 3"]
    );
    let _ = std::fs::remove_file(&socket_path);
}

#[test]
fn api_v1_shared_servers_config_auth_and_validation() {
    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let shared = server.state();
    {
        let mut state = shared.write().unwrap();
        state.password = Some(lphant_core::md5::md5_hex(b"secret"));
        state.sessions.push("test-token".into());
        state.config = vec![
            ("MaxConnections".into(), "140".into()),
            ("ID".into(), "0".into()),
            ("KadID".into(), String::new()),
            ("RemotePassword".into(), "hash".into()),
        ];
        state.config_types = vec![
            ("MaxConnections".into(), "int".into()),
            ("ID".into(), "uint".into()),
            ("KadID".into(), "string".into()),
            ("RemotePassword".into(), "string".into()),
        ];
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..17 {
            let _ = server.serve_once();
        }
    });
    let cookie = Some("lphant_session=test-token");
    let hash = "4152056EB61A3333D54AEB51BC442B8D";

    let response = http_request(
        address,
        "POST",
        &format!("/api/v1/shared/{hash}/priority"),
        None,
        "{\"priority\":2}",
    );
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    assert!(response.contains("Location: /login"), "{response}");

    let priority_path = format!("/api/v1/shared/{hash}/priority");
    let response = http_request(address, "GET", &priority_path, cookie, "");
    assert!(response.starts_with("HTTP/1.1 405"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/shared/not-a-hash/priority",
        cookie,
        "{\"priority\":2}",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");

    let response = http_request(address, "POST", &priority_path, cookie, "{\"priority\":4}");
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(response.contains("invalid priority"), "{response}");

    let response = http_request(address, "POST", &priority_path, cookie, "{\"priority\":2}");
    assert!(response.starts_with("HTTP/1.1 202"), "{response}");
    assert!(response.contains("\"ok\":true"), "{response}");
    assert!(
        response.contains("\"command\":\"sharedpriority 4152056eb61a3333d54aeb51bc442b8d 2\""),
        "{response}"
    );

    let response = http_request(address, "POST", "/api/v1/servers/refresh", cookie, "");
    assert!(response.starts_with("HTTP/1.1 202"), "{response}");
    assert!(
        response.contains("\"command\":\"servers refresh\""),
        "{response}"
    );

    let response = http_request(
        address,
        "POST",
        "/api/v1/servers/load",
        cookie,
        "{\"url\":\"file:///etc/passwd\"}",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");

    let response = http_raw_request(
        address,
        "POST",
        "/api/v1/servers/load",
        cookie,
        "application/octet-stream",
        b"not a server.met",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");

    let met = sample_server_met("MultipartServer", 4661);
    let boundary = "----lphant-api-boundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"server.met\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&met);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let response = http_raw_request(
        address,
        "POST",
        "/api/v1/servers/load",
        cookie,
        &format!("multipart/form-data; boundary={boundary}"),
        &body,
    );
    assert!(response.starts_with("HTTP/1.1 202"), "{response}");
    assert!(response.contains("\"ok\":true"), "{response}");
    assert!(
        response.contains("\"command\":\"servers import "),
        "{response}"
    );

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/UnknownKey",
        cookie,
        "{\"value\":\"1\"}",
    );
    assert!(response.starts_with("HTTP/1.1 404"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/ID",
        cookie,
        "{\"value\":\"1\"}",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/RemotePassword",
        cookie,
        "{\"value\":\"newpass\"}",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(
        response.contains("not writable through the API"),
        "{response}"
    );

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/MaxConnections",
        cookie,
        "{broken",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/MaxConnections",
        cookie,
        "{\"value\":200}",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(response.contains("value must be a string"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/MaxConnections",
        cookie,
        "{\"value\":\"\"}",
    );
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");

    let response = http_request(address, "GET", "/api/v1/config/MaxConnections", cookie, "");
    assert!(response.starts_with("HTTP/1.1 405"), "{response}");

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/MaxConnections",
        cookie,
        "{\"value\":\"200\"}",
    );
    assert!(response.starts_with("HTTP/1.1 202"), "{response}");
    assert!(response.contains("\"ok\":true"), "{response}");
    assert!(
        response.contains("\"command\":\"setconfig MaxConnections 200\""),
        "{response}"
    );

    worker.join().unwrap();
    let commands = shared.write().unwrap().take_commands();
    assert_eq!(
        commands[0],
        "sharedpriority 4152056eb61a3333d54aeb51bc442b8d 2"
    );
    assert_eq!(commands[1], "servers refresh");
    assert_eq!(commands[3], "setconfig MaxConnections 200");
    let import_path = commands[2]
        .strip_prefix("servers import ")
        .expect("servers import command");
    assert_eq!(std::fs::read(import_path).unwrap(), met);
    let _ = std::fs::remove_file(import_path);
}

#[test]
fn api_v1_servers_load_url_fetches_and_reuses_import_handler() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let met_url_addr = listener.local_addr().unwrap();
    let met = sample_server_met("ApiUrlServer", 4661);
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
        let _ = server.serve_once();
    });

    let url = format!("http://{met_url_addr}/server.met");
    let response = http_request(
        address,
        "POST",
        "/api/v1/servers/load",
        None,
        &format!("{{\"url\":\"{url}\"}}"),
    );
    assert!(response.starts_with("HTTP/1.1 202"), "{response}");
    assert!(response.contains("\"ok\":true"), "{response}");
    assert!(
        response.contains("\"command\":\"servers import "),
        "{response}"
    );

    worker.join().unwrap();
    met_server.join().unwrap();
    let commands = state.write().unwrap().take_commands();
    assert_eq!(commands.len(), 2, "{commands:?}");
    assert_eq!(commands[0], format!("setconfig ServerMetUri {url}"));
    let import_path = commands[1]
        .strip_prefix("servers import ")
        .expect("servers import command");
    assert_eq!(std::fs::read(import_path).unwrap(), met);
    let _ = std::fs::remove_file(import_path);
}

#[cfg(unix)]
#[test]
fn api_v1_shared_servers_config_forwards_to_daemon_socket() {
    use std::os::unix::net::UnixListener;
    let socket_path = std::env::temp_dir().join(format!(
        "lphant-web-api-v1-shared-servers-config-{}.sock",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&socket_path);
    let listener = UnixListener::bind(&socket_path).unwrap();
    let received = Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = Arc::clone(&received);
    let mock = std::thread::spawn(move || {
        let replies = [
            "SomeFile: upload priority = Normal\n",
            "priority shared: file is not shared\n",
            "server list refreshed: 2 new server(s)\n",
            "MaxConnections = 200\n",
            "setconfig: invalid int\n",
        ];
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            recorded.lock().unwrap().push(line.trim().to_string());
            stream.write_all(reply.as_bytes()).unwrap();
            stream.flush().unwrap();
        }
    });

    let server = WebServer::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state();
    {
        let mut state = state.write().unwrap();
        state.control_socket = Some(socket_path.clone());
        state.config = vec![("MaxConnections".into(), "140".into())];
        state.config_types = vec![("MaxConnections".into(), "int".into())];
    }
    let worker = std::thread::spawn(move || {
        for _ in 0..5 {
            let _ = server.serve_once();
        }
    });
    let hash = "4152056EB61A3333D54AEB51BC442B8D";

    let response = http_request(
        address,
        "POST",
        &format!("/api/v1/shared/{hash}/priority"),
        None,
        "{\"priority\":3}",
    );
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains("\"ok\":true"), "{response}");
    assert!(
        response.contains("\"result\":\"SomeFile: upload priority = Normal\""),
        "{response}"
    );

    let response = http_request(
        address,
        "POST",
        &format!("/api/v1/shared/{hash}/priority"),
        None,
        "{\"priority\":3}",
    );
    assert!(response.starts_with("HTTP/1.1 409 Conflict"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");

    let response = http_request(address, "POST", "/api/v1/servers/refresh", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(
        response.contains("\"result\":\"server list refreshed: 2 new server(s)\""),
        "{response}"
    );

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/MaxConnections",
        None,
        "{\"value\":\"200\"}",
    );
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains("\"ok\":true"), "{response}");
    assert!(
        response.contains("\"command\":\"setconfig MaxConnections 200\""),
        "{response}"
    );

    let response = http_request(
        address,
        "POST",
        "/api/v1/config/MaxConnections",
        None,
        "{\"value\":\"abc\"}",
    );
    assert!(response.starts_with("HTTP/1.1 409 Conflict"), "{response}");
    assert!(response.contains("\"ok\":false"), "{response}");

    worker.join().unwrap();
    mock.join().unwrap();
    assert_eq!(
        received.lock().unwrap().as_slice(),
        [
            format!("sharedpriority {} 3", hash.to_ascii_lowercase()),
            format!("sharedpriority {} 3", hash.to_ascii_lowercase()),
            "servers refresh".to_string(),
            "setconfig MaxConnections 200".to_string(),
            "setconfig MaxConnections abc".to_string(),
        ]
    );
    let _ = std::fs::remove_file(&socket_path);
}

#[test]
fn dual_stack_binds_and_serves_ipv4_and_ipv6_when_available() {
    let server = WebServer::bind_dual_stack(0).unwrap();
    let address = server.local_addr().unwrap();
    let port = address.port();
    assert_ne!(port, 0);
    let worker = std::thread::spawn(move || {
        server.serve_once().unwrap();
        server.serve_once().unwrap();
    });

    let v4 = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let response = http_request(v4, "GET", "/api/status", None, "");
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");

    if address.is_ipv6() {
        let v6 = SocketAddr::from((Ipv6Addr::LOCALHOST, port));
        let response = http_request(v6, "GET", "/api/status", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    } else {
        // The host fell back to IPv4-only; serve a second IPv4 request so the
        // worker thread's two accept calls complete.
        let response = http_request(v4, "GET", "/api/status", None, "");
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    }
    worker.join().unwrap();
}
