#![allow(clippy::while_let_loop)]

use super::*;
use lphant_core::md4::md4;
use lphant_ed2k::{
    AcceptUploadRequest, BlockRequest, ClientCommand, ClientCommandExt, ClientHello, FileStatus,
    FileTag, Packet, ProtocolType, SendingPart, Tag, TagId, TagValue, UploadPeer,
};
use lphant_kad::KadKeyword;
use std::net::TcpListener;
use std::thread;

/// Schedules one SharedFolders scan (elapsed interval forced) and waits until
/// its background result has been applied by `Session::tick`.
fn run_shared_folder_scan(session: &mut Session) {
    // Hashing runs in the background in debug builds; leave generous headroom
    // when the host is busy so this helper does not flake on CPU contention.
    let deadline = Instant::now() + Duration::from_secs(30);
    session.shared_folders_checked_at = Instant::now() - Duration::from_secs(60);
    session.tick();
    while session.shared_folders_scan.is_some() {
        assert!(
            Instant::now() < deadline,
            "shared folder background scan did not finish"
        );
        thread::sleep(Duration::from_millis(5));
        session.tick();
    }
}

/// Waits for any large-file SharedFolders hash jobs to finish, then forces a
/// scan so the freshly cached hash is synced into the shared list.
fn wait_for_shared_hash_jobs(session: &mut Session) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !session.shared_folder_hash_jobs.is_empty() {
        assert!(
            Instant::now() < deadline,
            "shared folder hash job did not finish"
        );
        thread::sleep(Duration::from_millis(5));
        session.tick();
    }
    run_shared_folder_scan(session);
}

#[test]
fn renders_config_and_status() {
    let mut config = Config::new("0.02");
    config.set("Language", "string", Value::String("en-US".into()));
    config.set("MaxConnections", "int", Value::Int(140));

    let session = Session::new(config, Vec::new());
    let config_text = session.render_config();
    assert!(config_text.contains("Language = en-US"));
    assert!(config_text.contains("MaxConnections = 140"));

    let status = session.render_status();
    assert!(status.contains("Connected to: Not Connected (Files: 0"));
    assert!(status.contains("HighID: False"));
}

#[test]
fn kad_source_lookup_is_repeated_after_ttl() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let hash = [0xAB; 16];
    let now = Instant::now();
    assert!(session.kad_lookup_due(&hash, now));
    session.kad_lookup_done.insert(hash, now);
    assert!(!session.kad_lookup_due(&hash, now + KAD_SOURCE_LOOKUP_TTL - Duration::from_secs(1)));
    assert!(session.kad_lookup_due(&hash, now + KAD_SOURCE_LOOKUP_TTL));
}

#[test]
fn global_source_lookup_is_repeated_after_ttl() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let hash = [0xCD; 16];
    let now = Instant::now();
    assert!(session.global_lookup_due(&hash, now));
    session.global_lookup_done.insert(hash, now);
    assert!(!session.global_lookup_due(
        &hash,
        now + GLOBAL_SOURCE_LOOKUP_TTL - Duration::from_secs(1)
    ));
    assert!(session.global_lookup_due(&hash, now + GLOBAL_SOURCE_LOOKUP_TTL));
}

#[test]
fn web_snapshot_maps_the_session_state() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session
        .downloads
        .add(Download::new([0xAB; 16], 100, vec![]));
    session
        .uploads
        .enqueue(UploadPeer::new([1; 16], "peer-1", 1_000));
    session
        .config
        .set("Language", "string", Value::String("en-US".into()));

    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.downloads.len(), 1);
    assert_eq!(snapshot.downloads[0].size, 100);
    assert_eq!(snapshot.downloads[0].network, Network::Ed2k);
    assert_eq!(snapshot.downloads[0].error, None);
    assert_eq!(snapshot.downloads[0].known_sources, 0);
    assert!(!snapshot.downloads[0].retry_pending);
    session
        .transfer_errors
        .insert([0xAB; 16], "no sources yet".to_string());
    session.pending_transfers.insert([0xAB; 16], Instant::now());
    let snapshot = session.web_snapshot();
    assert_eq!(
        snapshot.downloads[0].error.as_deref(),
        Some("no sources yet")
    );
    assert!(snapshot.downloads[0].retry_pending);
    assert_eq!(snapshot.uploads[0].status, "waiting");
    assert_eq!(snapshot.uploads[0].network, Network::Ed2k);
    assert!(snapshot
        .config
        .iter()
        .any(|(key, value)| key == "Language" && value == "en-US"));
    assert!(snapshot.kad.is_none());
    assert!(snapshot.bittorrent.is_empty());
}

fn sample_bt_torrent() -> BtTorrent {
    BtTorrent {
        id: 0,
        info_hash: "e1b035c2ff5eebf01e4e55b8c4b9cd7f8f48fb5e".into(),
        name: Some("public.epub".into()),
        state: "live".into(),
        progress_bytes: 231169,
        total_bytes: 231169,
        uploaded_bytes: 4096,
        downloaded_and_checked_bytes: 231169,
        download_bytes_per_sec: 0,
        upload_bytes_per_sec: 128,
        finished: true,
        error: None,
        live_peers: 0,
        seeders: 0,
        connecting_peers: 0,
        queued_peers: 0,
    }
}

#[test]
fn bt_metrics_and_cli_rendering_include_uploaded_bytes() {
    let torrent = sample_bt_torrent();
    assert_eq!(
        bt_metrics(std::slice::from_ref(&torrent)),
        BtMetrics {
            downloaded: 231169,
            uploaded: 4096,
            down_rate: 0,
            up_rate: 128,
        }
    );
    let rendered = format_bt_torrents(std::slice::from_ref(&torrent));
    assert!(rendered.contains("bt: 1 torrents"), "{rendered}");
    assert!(
        rendered.contains("231169/231169 uploaded=4096 public.epub"),
        "{rendered}"
    );
    assert_eq!(format_bt_torrents(&[]), "bt: 0 torrents\n");

    let row = bt_row(torrent, Vec::new());
    assert_eq!(row.uploaded_bytes, 4096);
    assert_eq!(row.upload_bytes_per_sec, 128);
}

#[test]
fn status_transfer_lines_break_down_edk_and_bt() {
    let lines = format_transfer_status(100, 200, 300, 400, 1000, 2000, 3000, 4000);
    assert!(
        lines.contains("Downloaded:300 (EDK: 100)(BT: 200)(Webcache: 0)"),
        "{lines}"
    );
    assert!(
        lines.contains("Uploaded:700 (EDK: 300)(BT: 400)"),
        "{lines}"
    );
    assert!(
        lines.contains("Download Speed:3000 (EDK: 1000)(BT: 2000)"),
        "{lines}"
    );
    assert!(
        lines.contains("Upload Speed:7000 (EDK: 3000)(BT: 4000)"),
        "{lines}"
    );
    assert!(lines.contains("Avg. Down speed:1000"), "{lines}");
}

#[test]
fn web_ui_serves_kad_and_json() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session
        .config
        .set("Language", "string", Value::String("en-US".into()));
    session
        .downloads
        .add(Download::new([0xAB; 16], 100, vec![]));
    session.start_services(&ServiceConfig {
        kad_port: Some(0),
        ..ServiceConfig::default()
    });
    session.start_web(0, None).unwrap();
    let addr = session.web_addr.unwrap();

    let mut stream = std::net::TcpStream::connect(addr).unwrap();
    use std::io::{Read, Write};
    stream
        .write_all(b"GET /api/status HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(
        response.contains("\"downloads\":[{\"name\":\"\""),
        "{response}"
    );
    assert!(
            response.contains(
                "\"progress\":0,\"speed\":0,\"network\":\"ed2k\",\"stopped\":false,\"peers_downloading\":0,\"peers_connected\":0,\"peers\":0,\"known_sources\":0,\"retry_pending\":false,\"error\":null}"
            ),
            "{response}"
        );
    assert!(
        response.contains("\"config\":{\"Language\":\"en-US\"}"),
        "{response}"
    );
    assert!(
        response.contains("\"ed2k_search\":{\"query\":\"\",\"results\":[],\"error\":null}"),
        "{response}"
    );
    assert!(
        response.contains("\"kad_search\":{\"query\":\"\",\"results\":[],\"error\":null}"),
        "{response}"
    );
    assert!(
        response.contains("\"kad\":{\"addr\":\"[::]:")
            || response.contains("\"kad\":{\"addr\":\"0.0.0.0:"),
        "{response}"
    );
    assert!(response.contains("\"bittorrent\":[]"), "{response}");
}

fn spawn_mock_ed2k_server() -> (SocketAddr, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);

        let mut ident = vec![0u8; 30];
        ident.extend_from_slice(&10u16.to_le_bytes());
        ident.extend_from_slice(b"MockServer");
        ident.extend_from_slice(&0u32.to_le_bytes());
        ident.extend_from_slice(&0u16.to_le_bytes());
        Packet::new(ServerCommand::ServerIdent as u8, ident)
            .write(&mut stream)
            .unwrap();

        let mut id = 0x7F00_0001u32.to_le_bytes().to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, id)
            .write(&mut stream)
            .unwrap();

        let search = Packet::read(&mut stream).unwrap();
        assert_eq!(search.command, ServerCommand::SearchRequest as u8);
        let mut result = 1u32.to_le_bytes().to_vec();
        result.extend_from_slice(&[0xAB; 16]);
        result.extend_from_slice(&0u32.to_le_bytes());
        result.extend_from_slice(&5000u16.to_le_bytes());
        result.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(TagId::Id(1), TagValue::String("mock.bin".into()))
            .write(&mut result)
            .unwrap();
        Tag::new(TagId::Id(2), TagValue::Uint32(1234))
            .write(&mut result)
            .unwrap();
        Packet::new(ServerCommand::SearchResult as u8, result)
            .write(&mut stream)
            .unwrap();
        Packet::new(
            ServerCommand::SearchResult as u8,
            0u32.to_le_bytes().to_vec(),
        )
        .write(&mut stream)
        .unwrap();

        loop {
            let sources = match Packet::read(&mut stream) {
                Ok(packet) => packet,
                Err(_) => break,
            };
            if sources.command != ServerCommand::GetSourcesObfu as u8 {
                continue;
            }
            let mut payload = sources.payload.clone();
            payload.push(1);
            payload.extend_from_slice(&u32::from_le_bytes([10, 0, 0, 1]).to_le_bytes());
            payload.extend_from_slice(&5000u16.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, payload)
                .write(&mut stream)
                .unwrap();
        }
    });
    (addr, handle)
}

#[test]
fn background_ed2k_service_connects_searches_and_reports_status() {
    let (addr, server) = spawn_mock_ed2k_server();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.config.set("TCPPort", "ushort", Value::UShort(0));
    session.start_services(&ServiceConfig {
        ed2k_server: Some(addr),
        ..ServiceConfig::default()
    });
    let service = session.ed2k.as_ref().expect("ed2k service");
    for _ in 0..250 {
        if service.status().client_id.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(service.status().connected, "{:?}", service.status());

    let status = session.handle(Command::Status);
    assert!(status.contains("MockServer"), "{status}");
    assert!(status.contains("HighID: True"), "{status}");

    let results = session.search("mock").unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].name(), Some("mock.bin"));
    assert_eq!(session.last_search_results().len(), 1);

    let mut download = Download::new([0xAB; 16], 1234, vec![[0xAB; 16]]);
    download.name = "mock.bin".to_string();
    session.downloads.add(download);
    let sources = session.render_sources(0, false);
    assert!(sources.contains("10.0.0.1:5000"), "{sources}");

    drop(session);
    server.join().unwrap();
}

#[test]
fn status_reports_not_connected_after_service_disconnect() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);
        let mut ident = vec![0u8; 30];
        ident.extend_from_slice(&10u16.to_le_bytes());
        ident.extend_from_slice(b"MockServer");
        ident.extend_from_slice(&0u32.to_le_bytes());
        ident.extend_from_slice(&0u16.to_le_bytes());
        Packet::new(ServerCommand::ServerIdent as u8, ident)
            .write(&mut stream)
            .unwrap();
        let mut id = 0x7F00_0001u32.to_le_bytes().to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, id)
            .write(&mut stream)
            .unwrap();
        thread::sleep(Duration::from_millis(100));
    });

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.config.set("TCPPort", "ushort", Value::UShort(0));
    session.start_services(&ServiceConfig {
        ed2k_server: Some(addr),
        ..ServiceConfig::default()
    });

    let connected = session.ed2k.as_ref().expect("ed2k service").status();
    let _ = connected;
    for _ in 0..250 {
        let status = session.ed2k.as_ref().unwrap().status();
        if status.connected && status.client_id.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let status = session.handle(Command::Status);
    assert!(status.contains("MockServer"), "{status}");
    assert!(status.contains("HighID: True"), "{status}");

    for _ in 0..250 {
        if !session.ed2k.as_ref().unwrap().status().connected {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let status = session.handle(Command::Status);
    assert!(
        status.starts_with("Connected to: Not Connected (Files: 0"),
        "{status}"
    );
    assert!(status.contains("HighID: False"), "{status}");
    assert!(!status.contains("MockServer"), "{status}");

    drop(session);
    server.join().unwrap();
}

fn peer_hello_and_file_status(stream: &mut std::net::TcpStream, hash: [u8; 16]) {
    assert_eq!(
        Packet::read(stream).unwrap().command,
        ClientCommand::Hello as u8
    );
    ClientHello {
        user_hash: [0x55; 16],
        user_id: 0,
        tcp_port: 4662,
        user_name: "peer".to_string(),
        udp_port: 0,
        server_ip: 0,
        server_port: 0,
        response: true,
    }
    .to_packet()
    .write(stream)
    .unwrap();
    let source_request = Packet::read(stream).unwrap();
    assert_eq!(source_request.protocol, ProtocolType::EMule);
    assert_eq!(
        source_request.command,
        ClientCommandExt::SourcesRequest as u8
    );
    assert_eq!(source_request.payload, hash);
    assert_eq!(
        Packet::read(stream).unwrap().command,
        ClientCommand::SetRequestFileID as u8
    );
    FileStatus {
        file_hash: Some(hash),
        chunks: vec![true],
    }
    .to_packet(ClientCommand::FileState as u8)
    .write(stream)
    .unwrap();
}

fn accept_download_peer(stream: &mut std::net::TcpStream, hash: [u8; 16]) {
    peer_hello_and_file_status(stream, hash);
    assert_eq!(
        Packet::read(stream).unwrap().command,
        ClientCommand::StartUploadRequest as u8
    );
    AcceptUploadRequest.to_packet().write(stream).unwrap();
}

fn spawn_queued_peer(hash: [u8; 16], rank: u16) -> (SocketAddr, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        peer_hello_and_file_status(&mut stream, hash);
        assert_eq!(
            Packet::read(&mut stream).unwrap().command,
            ClientCommand::StartUploadRequest as u8
        );
        let mut payload = rank.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0u8; 10]);
        Packet::with_protocol(
            ClientCommandExt::QueueRanking as u8,
            ProtocolType::EMule,
            payload,
        )
        .write(&mut stream)
        .unwrap();
        thread::sleep(Duration::from_millis(20));
    });
    (addr, handle)
}

fn spawn_mock_peer(data: Vec<u8>, hash: [u8; 16]) -> (SocketAddr, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        accept_download_peer(&mut stream, hash);
        loop {
            let request = match Packet::read(&mut stream) {
                Ok(packet) => packet,
                Err(_) => break,
            };
            if request.command != ClientCommand::RequestParts as u8 {
                continue;
            }
            let request = BlockRequest::parse(&request.payload).unwrap();
            for (start, end) in request.blocks {
                let mut cursor = start;
                while cursor < end {
                    let next = (cursor + 10_000).min(end);
                    SendingPart {
                        file_hash: hash,
                        start: cursor,
                        end: next,
                        data: data[cursor as usize..next as usize].to_vec(),
                    }
                    .to_packet()
                    .write(&mut stream)
                    .unwrap();
                    cursor = next;
                }
            }
        }
    });
    (addr, handle)
}

fn spawn_source_server(
    peer: SocketAddr,
    hash: [u8; 16],
    keepalive: Duration,
) -> (SocketAddr, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);
        let mut id = 0x7F00_0001u32.to_le_bytes().to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, id)
            .write(&mut stream)
            .unwrap();

        let request = Packet::read(&mut stream).unwrap();
        assert_eq!(request.command, ServerCommand::GetSourcesObfu as u8);
        let mut payload = hash.to_vec();
        payload.push(1);
        let peer_ip = match peer {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        payload.extend_from_slice(&peer_ip.to_le_bytes());
        payload.extend_from_slice(&peer.port().to_le_bytes());
        Packet::new(ServerCommand::FoundSources as u8, payload)
            .write(&mut stream)
            .unwrap();
        thread::sleep(keepalive);
    });
    (addr, handle)
}

#[test]
fn addlink_downloads_in_background_and_updates_the_queue() {
    let data: Vec<u8> = (0..20_000).map(|i| (i * 31 + 7) as u8).collect();
    let hash = md4(&data);
    let (peer_addr, peer) = spawn_mock_peer(data.clone(), hash);
    let (server_addr, server) = spawn_source_server(peer_addr, hash, Duration::from_secs(3));

    let dir = unique_path("transfer");
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.config.set("TCPPort", "ushort", Value::UShort(0));
    session.start_services(&ServiceConfig {
        ed2k_server: Some(server_addr),
        ..ServiceConfig::default()
    });
    let service = session.ed2k.as_ref().expect("ed2k service");
    for _ in 0..250 {
        if service.status().client_id.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    let link = format!(
        "ed2k://|file|demo.bin|{}|{}|/",
        data.len(),
        hex(&hash).to_uppercase()
    );
    let added = session.add_link(&link);
    assert!(
        added.contains("downloading from 1 source") || added.contains("no sources"),
        "{added}"
    );

    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        session.handle(Command::Files(FilesFilter::default()));
        if session
            .downloads
            .get(0)
            .map(|download| download.is_complete())
            .unwrap_or(false)
        {
            break;
        }
        if std::time::Instant::now() >= deadline {
            panic!(
                "transfer did not complete: {}",
                session.render_files(FilesFilter::default())
            );
        }
        thread::sleep(Duration::from_millis(20));
    }

    let final_path = dir.join("demo.bin");
    assert_eq!(std::fs::read(&final_path).unwrap(), data);
    assert!(!dir.join(".tmp").join("001.part").exists());
    assert!(!dir.join(".tmp").join("001.part.met").exists());
    assert_eq!(
        session.ed2k.as_ref().unwrap().shared_files()[0].path,
        final_path
    );
    assert!(session.transfer_errors.is_empty());
    assert!(session
        .render_files(FilesFilter::default())
        .contains("| 0 E! demo.bin"));

    drop(session);
    peer.join().unwrap();
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn completed_downloads_are_registered_as_shared() {
    let dir = unique_path("shared");
    let temp_dir = dir.join(".tmp");
    std::fs::create_dir_all(&temp_dir).unwrap();

    let mut queue = DownloadQueue::new();
    let mut download = Download::new([0x77; 16], 100, vec![[0x77; 16]]);
    download.name = "shared.bin".to_string();
    download.receive(0, 100);
    queue.add(download);
    queue.save_to_dir(&temp_dir, now_secs()).unwrap();
    assert!(temp_dir.join("001.part").exists());

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.config.set("TCPPort", "ushort", Value::UShort(0));
    session.download_dir = Some(dir.clone());
    session.load_persisted_downloads();

    assert_eq!(
        session.completed_paths.get(&[0x77; 16]),
        Some(&dir.join("shared.bin"))
    );
    assert!(dir.join("shared.bin").exists());
    assert!(!temp_dir.join("001.part").exists());
    assert!(!temp_dir.join("001.part.met").exists());

    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });
    let service = session.ed2k.as_ref().expect("ed2k service");
    assert!(service.listen_addr().is_some());
    assert_eq!(service.shared_files().len(), 1);
    assert_eq!(service.shared_files()[0].path, dir.join("shared.bin"));

    let shared = session.render_shared();
    assert!(shared.contains("shared.bin"), "{shared}");
    assert_eq!(session.render_uploads(), "No uploads right now.\n");
    let status = session.render_status();
    assert!(status.contains("Uploaded:0 (EDK: 0)(BT: 0)"), "{status}");

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn migrates_legacy_parts_and_restores_temp_downloads() {
    let dir = unique_path("migrate");
    let legacy = dir.join("legacy");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&legacy).unwrap();

    let done_data = b"completed legacy download".to_vec();
    let done_hash = md4(&done_data);
    let mut complete = Download::new(done_hash, done_data.len() as u64, vec![done_hash]);
    complete.name = "done.bin".into();
    complete.receive(0, done_data.len() as u64);

    let pending_hash = [0xE2; 16];
    let mut pending = Download::new(pending_hash, 100, vec![[0xE3; 16]]);
    pending.name = "pending.bin".into();
    pending.receive(0, 25);

    let mut queue = DownloadQueue::new();
    queue.add(complete);
    queue.add(pending);
    queue.save_to_dir(&legacy, now_secs()).unwrap();
    std::fs::write(legacy.join("001.part"), &done_data).unwrap();

    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.write_file(&config_path).unwrap();

    let session = Session::load_with_services(
        Some(&config_path),
        None,
        Some(&legacy),
        &ServiceConfig::default(),
    );
    assert_eq!(session.downloads.len(), 2);
    assert_eq!(std::fs::read(legacy.join("done.bin")).unwrap(), done_data);
    assert!(!legacy.join("001.part").exists());
    assert!(!legacy.join("001.part.met").exists());
    assert!(!legacy.join("002.part").exists());
    assert!(!legacy.join("002.part.met").exists());
    assert_eq!(
        session.completed_paths.get(&done_hash),
        Some(&legacy.join("done.bin"))
    );

    assert!(temp.join("001.part").exists());
    assert!(temp.join("001.part.met").exists());
    let restored_pending = session
        .downloads
        .iter()
        .find(|download| download.file_hash == pending_hash)
        .unwrap();
    assert_eq!(restored_pending.gaps.ranges(), &[(25, 100)]);
    assert!(session.pending_transfers.contains_key(&pending_hash));
    assert!(!session.pending_transfers.contains_key(&done_hash));

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn startup_prunes_orphan_and_corrupt_temp_parts() {
    let dir = unique_path("prune-orphans");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&temp).unwrap();

    let mut queue = DownloadQueue::new();
    let mut pending = Download::new([0xAA; 16], 100, vec![[0xAA; 16]]);
    pending.name = "keep.bin".into();
    pending.receive(0, 50);
    queue.add(pending);
    queue.save_to_dir(&temp, now_secs()).unwrap();

    std::fs::write(temp.join("002.part"), b"orphan without metadata").unwrap();
    std::fs::write(temp.join("003.part"), b"corrupt metadata").unwrap();
    std::fs::write(temp.join("003.part.met"), b"not a part.met").unwrap();

    let mut backup = Download::new([0xBB; 16], 40, vec![[0xBB; 16]]);
    backup.receive(0, 20);
    let mut backup_met = Vec::new();
    backup
        .to_part_file(now_secs(), Vec::new())
        .write(&mut backup_met)
        .unwrap();
    std::fs::write(temp.join("004.part"), vec![0u8; 40]).unwrap();
    std::fs::write(temp.join("004.part.met.backup"), backup_met).unwrap();

    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.write_file(&config_path).unwrap();

    let session =
        Session::load_with_services(Some(&config_path), None, None, &ServiceConfig::default());
    assert_eq!(session.downloads.len(), 2);
    assert!(temp.join("001.part").exists());
    assert!(temp.join("001.part.met").exists());
    assert!(temp.join("004.part").exists());
    assert!(temp.join("004.part.met.backup").exists());
    assert!(!temp.join("002.part").exists());
    assert!(!temp.join("002.part.met").exists());
    assert!(!temp.join("003.part").exists());
    assert!(!temp.join("003.part.met").exists());

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn complete_part_in_temp_is_finalized_into_shared_folder_on_restart() {
    let dir = unique_path("temp-complete");
    let temp = dir.join("temp");
    let shared = dir.join("shared");
    std::fs::create_dir_all(&temp).unwrap();

    let data = b"complete temp download".to_vec();
    let hash = md4(&data);
    let mut download = Download::new(hash, data.len() as u64, vec![hash]);
    download.name = "from-temp.bin".into();
    download.receive(0, data.len() as u64);
    let mut queue = DownloadQueue::new();
    queue.add(download);
    queue.save_to_dir(&temp, now_secs()).unwrap();
    std::fs::write(temp.join("001.part"), &data).unwrap();

    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    config.write_file(&config_path).unwrap();

    let session =
        Session::load_with_services(Some(&config_path), None, None, &ServiceConfig::default());
    assert_eq!(std::fs::read(shared.join("from-temp.bin")).unwrap(), data);
    assert!(!temp.join("001.part").exists());
    assert!(!temp.join("001.part.met").exists());
    assert_eq!(
        session.completed_paths.get(&hash),
        Some(&shared.join("from-temp.bin"))
    );
    assert_eq!(session.downloads.len(), 1);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shared_folders_are_registered_as_shared_on_startup() {
    let dir = unique_path("shared-folders");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();

    let data = b"a shared folder file".to_vec();
    std::fs::write(shared.join("folder.bin"), &data).unwrap();
    std::fs::write(shared.join("empty.bin"), b"").unwrap();
    std::fs::write(shared.join(".hidden.bin"), b"hidden").unwrap();
    std::fs::write(shared.join("ignored.part"), b"part").unwrap();
    std::fs::write(shared.join("ignored.part.met"), b"met").unwrap();

    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    config.write_file(&config_path).unwrap();

    let mut session = Session::load_with_services(
        Some(&config_path),
        None,
        None,
        &ServiceConfig {
            ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
            ..ServiceConfig::default()
        },
    );
    run_shared_folder_scan(&mut session);
    let files = session.ed2k.as_ref().unwrap().shared_files();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "folder.bin");
    assert_eq!(files[0].file_hash, md4(&data));
    assert_eq!(files[0].size, data.len() as u64);
    assert_eq!(files[0].path, shared.join("folder.bin"));

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shared_folders_refresh_without_restart_on_config_change() {
    let dir = unique_path("shared-refresh");
    let first = dir.join("first");
    let second = dir.join("second");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();

    let data_a = b"first shared file".to_vec();
    let data_b = b"second shared file".to_vec();
    let data_done = b"completed download outside folders".to_vec();
    std::fs::write(first.join("a.bin"), &data_a).unwrap();
    let completed = dir.join("completed.bin");
    std::fs::write(&completed, &data_done).unwrap();

    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![first.display().to_string()]),
    );
    let mut session = Session::new(config, Vec::new());
    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });
    run_shared_folder_scan(&mut session);
    let hash_a = md4(&data_a);
    let hash_done = md4(&data_done);
    {
        let service = session.ed2k.as_ref().unwrap();
        assert_eq!(service.shared_files().len(), 1);
        assert_eq!(service.shared_files()[0].path, first.join("a.bin"));
        assert!(service.set_shared_priority(&hash_a, 2));
        service
            .share_file_with_priority(
                hash_done,
                "completed.bin",
                data_done.len() as u64,
                completed.clone(),
                3,
            )
            .unwrap();
    }
    session.completed_paths.insert(hash_done, completed.clone());

    // A file moved to the newly configured folder follows its new path and
    // keeps its priority; a newly added file is registered too, and the
    // completed download outside SharedFolders remains shared.
    std::fs::rename(first.join("a.bin"), second.join("a.bin")).unwrap();
    std::fs::write(second.join("b.bin"), &data_b).unwrap();
    let output = session.set_config_value("SharedFolders", &second.display().to_string());
    assert!(output.starts_with("SharedFolders = "), "{output}");
    run_shared_folder_scan(&mut session);
    let files = session.ed2k.as_ref().unwrap().shared_files();
    let by_name = |name: &str| {
        files
            .iter()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("missing shared file {name}: {files:?}"))
    };
    assert_eq!(files.len(), 3, "{files:?}");
    assert_eq!(by_name("a.bin").path, second.join("a.bin"));
    assert_eq!(by_name("a.bin").file_hash, hash_a);
    assert_eq!(by_name("a.bin").priority, 2);
    assert_eq!(by_name("b.bin").path, second.join("b.bin"));
    assert_eq!(by_name("b.bin").file_hash, md4(&data_b));
    assert_eq!(by_name("completed.bin").path, completed);
    assert_eq!(by_name("completed.bin").priority, 3);

    // Clearing SharedFolders drops folder files but keeps completed downloads.
    let output = session.set_config_value("SharedFolders", ",");
    assert!(output.starts_with("SharedFolders = "), "{output}");
    run_shared_folder_scan(&mut session);
    let files = session.ed2k.as_ref().unwrap().shared_files();
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(files[0].name, "completed.bin");

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn own_file_in_shared_folder_appears_in_web_files_snapshot() {
    let dir = unique_path("shared-web");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(shared.join("mine.bin"), b"my own shared file").unwrap();

    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let mut session = Session::new(config, Vec::new());
    session.start_web(0, None).unwrap();
    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });
    run_shared_folder_scan(&mut session);
    session.tick();
    {
        let state = session.web_state.as_ref().unwrap().read().unwrap();
        assert_eq!(state.shared_files.len(), 1, "{:?}", state.shared_files);
        assert_eq!(state.shared_files[0].name, "mine.bin");
        assert_eq!(state.shared_files[0].path, shared.join("mine.bin"));
    }

    std::fs::write(shared.join("later.bin"), b"added later").unwrap();
    run_shared_folder_scan(&mut session);
    session.tick();
    let state = session.web_state.as_ref().unwrap().read().unwrap();
    assert_eq!(state.shared_files.len(), 2, "{:?}", state.shared_files);
    assert!(state.shared_files.iter().any(|row| row.name == "later.bin"));

    drop(state);
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shared_folders_refresh_automatically_when_entries_move() {
    let dir = unique_path("shared-watch");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();

    let data_a = b"watched shared file".to_vec();
    let data_b = b"added shared file".to_vec();
    std::fs::write(shared.join("a.bin"), &data_a).unwrap();
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let mut session = Session::new(config, Vec::new());
    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });
    run_shared_folder_scan(&mut session);
    let hash_a = md4(&data_a);
    {
        let service = session.ed2k.as_ref().unwrap();
        assert_eq!(service.shared_files().len(), 1);
        assert!(service.set_shared_priority(&hash_a, 2));
    }

    std::thread::sleep(Duration::from_millis(20));
    std::fs::rename(shared.join("a.bin"), shared.join("renamed.bin")).unwrap();
    std::fs::write(shared.join("b.bin"), &data_b).unwrap();
    run_shared_folder_scan(&mut session);

    let files = session.ed2k.as_ref().unwrap().shared_files();
    let by_name = |name: &str| {
        files
            .iter()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("missing shared file {name}: {files:?}"))
    };
    assert_eq!(files.len(), 2, "{files:?}");
    assert_eq!(by_name("renamed.bin").path, shared.join("renamed.bin"));
    assert_eq!(by_name("renamed.bin").file_hash, hash_a);
    assert_eq!(by_name("renamed.bin").priority, 2);
    assert_eq!(by_name("b.bin").file_hash, md4(&data_b));

    std::thread::sleep(Duration::from_millis(20));
    std::fs::remove_file(shared.join("b.bin")).unwrap();
    run_shared_folder_scan(&mut session);
    let files = session.ed2k.as_ref().unwrap().shared_files();
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(files[0].name, "renamed.bin");

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn growing_large_shared_file_is_deferred_until_stable() {
    let dir = unique_path("shared-growing");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();
    let path = shared.join("big.iso");
    let len = SHARED_HASH_IMMEDIATE_MAX_BYTES + 1;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .unwrap();
    file.set_len(len).unwrap();
    drop(file);

    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let mut session = Session::new(config, Vec::new());
    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });

    // New large files are deferred on the first scan instead of being hashed.
    run_shared_folder_scan(&mut session);
    assert!(session.ed2k.as_ref().unwrap().shared_files().is_empty());
    assert!(session.shared_folders_hashes.is_empty());
    assert!(session.shared_folders_deferred);

    // While the file grows it keeps changing metadata and stays deferred.
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(len + 4096).unwrap();
    drop(file);
    run_shared_folder_scan(&mut session);
    assert!(session.ed2k.as_ref().unwrap().shared_files().is_empty());
    assert!(session.shared_folders_hashes.is_empty());
    assert!(session.shared_folders_deferred);

    // A stable sparse/incomplete file is still deferred (no 206 GB hole hash).
    run_shared_folder_scan(&mut session);
    assert!(session.ed2k.as_ref().unwrap().shared_files().is_empty());
    assert!(session.shared_folders_hashes.is_empty());
    assert!(session.shared_folders_deferred);

    // Once the file is actually allocated and stable it is hashed in a
    // background job and then shared.
    let full = vec![0u8; len as usize];
    std::fs::write(&path, &full).unwrap();
    run_shared_folder_scan(&mut session);
    run_shared_folder_scan(&mut session);
    assert!(session.shared_folders_scan.is_none());
    assert!(!session.shared_folder_hash_jobs.is_empty());
    // A small file added while the large hash job is running is shared
    // without waiting for the huge file to finish hashing.
    std::fs::write(shared.join("small-while-hash.bin"), b"small new file").unwrap();
    run_shared_folder_scan(&mut session);
    let files = session.ed2k.as_ref().unwrap().shared_files();
    assert!(files.iter().any(|file| file.name == "small-while-hash.bin"));
    wait_for_shared_hash_jobs(&mut session);
    let files = session.ed2k.as_ref().unwrap().shared_files();
    assert_eq!(files.len(), 2, "{files:?}");
    let big = files
        .iter()
        .find(|file| file.name == "big.iso")
        .unwrap_or_else(|| panic!("missing big.iso: {files:?}"));
    assert_eq!(big.path, path);
    assert_eq!(big.file_hash, lphant_core::ed2k::hash_file(&path).unwrap());
    assert!(session.shared_folders_hashes.contains_key(&path));
    assert!(!session.shared_folders_deferred);

    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(shared.join("small-while-hash.bin")).unwrap();
    run_shared_folder_scan(&mut session);
    assert!(session.ed2k.as_ref().unwrap().shared_files().is_empty());

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shared_hash_cache_persists_across_sessions() {
    let dir = unique_path("shared-hash-cache");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();
    let file_path = shared.join("cached.bin");
    let data = b"cached shared file".to_vec();
    std::fs::write(&file_path, &data).unwrap();
    let big_path = shared.join("large.bin");
    let big_len = (SHARED_HASH_IMMEDIATE_MAX_BYTES + 1024) as usize;
    let big_data = vec![0x5Au8; big_len];
    std::fs::write(&big_path, &big_data).unwrap();
    let big_hash = lphant_core::ed2k::hash_file(&big_path).unwrap();
    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let make_session = |config: Config, config_path: &Path| {
        let mut session = Session::new(config, Vec::new());
        session.config_path = Some(config_path.to_path_buf());
        session.start_services(&ServiceConfig {
            ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
            ..ServiceConfig::default()
        });
        session
    };

    let mut first = make_session(config.clone(), &config_path);
    run_shared_folder_scan(&mut first);
    run_shared_folder_scan(&mut first);
    wait_for_shared_hash_jobs(&mut first);
    let hash = md4(&data);
    assert_eq!(
        first
            .shared_folders_hashes
            .get(&file_path)
            .map(|entry| entry.hash),
        Some(hash)
    );
    assert_eq!(
        first
            .shared_folders_hashes
            .get(&big_path)
            .map(|entry| entry.hash),
        Some(big_hash)
    );
    let big_entry = first.shared_folders_hashes.get(&big_path).unwrap();
    let expected_parts = lphant_core::ed2k::hash_file_parts(&big_path)
        .unwrap()
        .part_hashes;
    assert_eq!(big_entry.part_hashes, expected_parts);
    assert_eq!(big_entry.part_hashes.len(), 2);
    let state_path = config_path.with_file_name("shared_hashes.state");
    let encoded = std::fs::read(&state_path).unwrap();
    assert_eq!(
        decode_shared_hash_cache(&encoded),
        Some(first.shared_folders_hashes.clone())
    );
    assert!(decode_shared_hash_cache(b"not a shared hash state").is_none());
    drop(first);

    let mut second = make_session(config, &config_path);
    assert_eq!(
        second
            .shared_folders_hashes
            .get(&file_path)
            .map(|entry| entry.hash),
        Some(hash)
    );
    // Simulate a BitTorrent restart touching the completed file's mtime
    // without changing its size: the cached hash must still be reused.
    std::thread::sleep(Duration::from_millis(10));
    std::fs::write(&big_path, &big_data).unwrap();
    // Cached large files are shared on the very first scan after restart
    // (no two-scan stability wait) and keep their persisted hashes.
    run_shared_folder_scan(&mut second);
    assert!(second.shared_folder_hash_jobs.is_empty());
    assert_eq!(
        second
            .shared_folders_hashes
            .get(&big_path)
            .map(|entry| entry.hash),
        Some(big_hash)
    );
    assert_eq!(
        decode_shared_hash_cache(&std::fs::read(&state_path).unwrap()),
        Some(second.shared_folders_hashes.clone())
    );
    let files = second.ed2k.as_ref().unwrap().shared_files();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files.iter().any(|file| file.file_hash == hash));
    assert!(files.iter().any(|file| file.file_hash == big_hash));
    assert!(!second.shared_folders_deferred);

    drop(second);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn legacy_shared_hash_cache_v1_decodes_without_part_hashes() {
    let path = "/tmp/lphant-legacy-shared.bin";
    let hash = [0x7Au8; 16];
    let mut bytes = b"LPHFSH1\n".to_vec();
    bytes.extend_from_slice(&(path.len() as u64).to_be_bytes());
    bytes.extend_from_slice(path.as_bytes());
    bytes.push(1);
    bytes.extend_from_slice(&100u64.to_be_bytes());
    bytes.extend_from_slice(&5u32.to_be_bytes());
    bytes.extend_from_slice(&1234u64.to_be_bytes());
    bytes.extend_from_slice(&hash);
    let cache = decode_shared_hash_cache(&bytes).unwrap();
    let entry = cache.get(Path::new(path)).unwrap();
    assert_eq!(entry.modified, Some(UNIX_EPOCH + Duration::new(100, 5)));
    assert_eq!(entry.len, 1234);
    assert_eq!(entry.hash, hash);
    assert!(entry.part_hashes.is_empty());
}

#[test]
fn startup_diag_tracks_shared_hash_cache_decisions_and_bytes() {
    let dir = unique_path("shared-hash-diag");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();
    let first_path = shared.join("first.bin");
    let first_data = b"first cached file".to_vec();
    std::fs::write(&first_path, &first_data).unwrap();
    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let make_session = |config: Config, config_path: &Path| {
        let mut session = Session::new(config, Vec::new());
        session.config_path = Some(config_path.to_path_buf());
        session.start_services(&ServiceConfig {
            ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
            ..ServiceConfig::default()
        });
        session
    };

    let mut first = make_session(config.clone(), &config_path);
    run_shared_folder_scan(&mut first);
    assert_eq!(first.startup_diag.shared_cache_exact, 0);
    assert_eq!(first.startup_diag.shared_cache_grace, 0);
    assert_eq!(first.startup_diag.shared_cache_miss, 1);
    assert_eq!(
        first.startup_diag.shared_hash_bytes,
        first_data.len() as u64
    );
    assert!(first.startup_diag.shared_hash_nanos > 0);
    let status = first.render_status();
    assert!(status.contains("Startup diag:"), "{status}");
    assert!(status.contains("miss=1"), "{status}");
    let startup_snapshot = first.startup_diag.clone();
    let logs_after_startup = first.shared_cache_log.emitted;
    let runtime_after_startup = first.shared_cache_runtime;
    assert_eq!(logs_after_startup, 1);

    let second_path = shared.join("second.bin");
    let second_data = b"second cached file".to_vec();
    std::fs::write(&second_path, &second_data).unwrap();
    run_shared_folder_scan(&mut first);
    // Live rescans after the first pass keep the startup diagnostic frozen
    // while runtime counters still track real cache activity.
    assert_eq!(first.startup_diag, startup_snapshot);
    assert_eq!(first.startup_diag.shared_cache_exact, 0);
    assert_eq!(first.startup_diag.shared_cache_miss, 1);
    assert_eq!(
        first.startup_diag.shared_hash_bytes,
        first_data.len() as u64
    );
    assert_eq!(first.shared_cache_runtime.exact, 1);
    assert_eq!(first.shared_cache_runtime.miss, 2);
    assert_eq!(
        first.shared_cache_runtime.hashed_bytes,
        (first_data.len() + second_data.len()) as u64
    );
    assert_eq!(
        first.shared_cache_log.emitted,
        logs_after_startup.saturating_add(1)
    );
    assert_ne!(first.shared_cache_runtime, runtime_after_startup);
    drop(first);

    let mut second = make_session(config, &config_path);
    // Simulate a BitTorrent restart bumping the mtime without changing size:
    // the persisted hash is reused through the startup mtime grace.
    std::thread::sleep(Duration::from_millis(10));
    std::fs::write(&first_path, &first_data).unwrap();
    run_shared_folder_scan(&mut second);
    assert_eq!(second.startup_diag.shared_cache_grace, 1);
    assert_eq!(second.startup_diag.shared_cache_exact, 1);
    assert_eq!(second.startup_diag.shared_cache_miss, 0);
    assert_eq!(second.startup_diag.shared_hash_bytes, 0);
    assert_eq!(second.startup_diag.shared_hash_nanos, 0);
    assert!(second.shared_folder_hash_jobs.is_empty());
    assert_eq!(second.ed2k.as_ref().unwrap().shared_files().len(), 2);
    let status = second.render_status();
    assert!(status.contains("grace=1"), "{status}");
    assert!(status.contains("hashed 0 in"), "{status}");
    drop(second);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shared_mtime_grace_window_covers_active_restore_and_settled_deadline() {
    let now = SystemTime::now();
    let started = now - Duration::from_secs(600);
    assert!(shared_mtime_within_startup_grace(now, started, true, None));
    assert!(!shared_mtime_within_startup_grace(
        now, started, false, None
    ));
    assert!(shared_mtime_within_startup_grace(
        now,
        started,
        false,
        Some(now + Duration::from_secs(1))
    ));
    assert!(!shared_mtime_within_startup_grace(
        now,
        started,
        false,
        Some(now - Duration::from_secs(1))
    ));
    // Touches before startup are accepted only inside the short grace.
    let early = started - Duration::from_secs(10);
    assert!(shared_mtime_within_startup_grace(
        early, started, false, None
    ));
    let too_old = started - Duration::from_secs(60);
    assert!(!shared_mtime_within_startup_grace(
        too_old, started, false, None
    ));
}

#[test]
fn shared_hash_cache_grace_covers_slow_bittorrent_restore_touches() {
    let dir = unique_path("shared-slow-restore");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();
    let path = shared.join("slow.iso");
    let data = b"completed iso content".to_vec();
    std::fs::write(&path, &data).unwrap();
    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let make_session = |config: Config, config_path: &Path| {
        let mut session = Session::new(config, Vec::new());
        session.config_path = Some(config_path.to_path_buf());
        session.start_services(&ServiceConfig {
            ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
            ..ServiceConfig::default()
        });
        session
    };

    let mut first = make_session(config.clone(), &config_path);
    run_shared_folder_scan(&mut first);
    let hash = md4(&data);
    assert_eq!(
        first
            .shared_folders_hashes
            .get(&path)
            .map(|entry| entry.hash),
        Some(hash)
    );
    drop(first);

    let mut second = make_session(config.clone(), &config_path);
    // Simulate a long BitTorrent restore: the session started 10 minutes ago
    // and the torrent library touches the completed ISO mtime only when the
    // restore settles (outside the old 120 s startup window).
    second.shared_folders_started_at = SystemTime::now() - Duration::from_secs(600);
    second.bt_restore_started_at = None;
    second.shared_folders_restore_grace_until =
        Some(SystemTime::now() + SHARED_RESTORE_TOUCH_AFTER);
    std::thread::sleep(Duration::from_millis(10));
    std::fs::write(&path, &data).unwrap();
    run_shared_folder_scan(&mut second);
    assert_eq!(second.startup_diag.shared_cache_grace, 1);
    assert_eq!(second.startup_diag.shared_cache_miss, 0);
    assert_eq!(second.startup_diag.shared_hash_bytes, 0);
    assert!(second.shared_folder_hash_jobs.is_empty());
    assert!(second
        .ed2k
        .as_ref()
        .unwrap()
        .shared_files()
        .iter()
        .any(|file| file.file_hash == hash));
    // The cached mtime is refreshed to the touched value and persisted.
    assert_eq!(
        second
            .shared_folders_hashes
            .get(&path)
            .map(|entry| entry.modified),
        Some(
            std::fs::metadata(&path)
                .ok()
                .and_then(|meta| meta.modified().ok())
        )
    );

    // Once restore is no longer active and the grace deadline is over, a
    // same-size edit outside the window is a real miss and is rehashed.
    second.bt_restore_started_at = None;
    second.shared_folders_restore_grace_until = None;
    let changed = b"completed ISO CONTENT".to_vec();
    assert_eq!(changed.len(), data.len());
    std::thread::sleep(Duration::from_millis(10));
    std::fs::write(&path, &changed).unwrap();
    run_shared_folder_scan(&mut second);
    // The startup diagnostic stays frozen at the first pass; the post-startup
    // rehash is still tracked in the runtime counters and shared hashes.
    assert_eq!(second.startup_diag.shared_cache_grace, 1);
    assert_eq!(second.startup_diag.shared_cache_miss, 0);
    assert_eq!(second.startup_diag.shared_hash_bytes, 0);
    assert_eq!(second.startup_diag.shared_hash_nanos, 0);
    assert_eq!(second.shared_cache_runtime.miss, 1);
    assert!(second.shared_cache_runtime.hashed_bytes >= changed.len() as u64);
    assert_eq!(
        second
            .shared_folders_hashes
            .get(&path)
            .map(|entry| entry.hash),
        Some(md4(&changed))
    );

    drop(second);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shared_cache_log_state_suppresses_unchanged_scans() {
    let decisions = SharedCacheDecisions {
        exact: 2,
        grace: 1,
        miss: 1,
        deferred: 3,
    };
    let mut log = SharedCacheLogState::default();
    assert_eq!(
        log.observe(decisions).as_deref(),
        Some("shared cache: exact=2 grace=1 miss=1 deferred=3")
    );
    assert_eq!(log.emitted, 1);
    for _ in 0..10 {
        assert_eq!(log.observe(decisions), None);
    }
    assert_eq!(log.emitted, 1);
    let changed = SharedCacheDecisions {
        miss: 2,
        ..decisions
    };
    assert_eq!(
        log.observe(changed).as_deref(),
        Some("shared cache: exact=2 grace=1 miss=2 deferred=3")
    );
    assert_eq!(log.emitted, 2);
    assert_eq!(log.observe(SharedCacheDecisions::default()), None);
    assert_eq!(log.emitted, 2);
}

#[test]
fn later_shared_folder_ticks_do_not_grow_startup_diag_or_repeat_logs() {
    let dir = unique_path("shared-diag-frozen-ticks");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(shared.join("first.bin"), b"first startup file").unwrap();
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let mut session = Session::new(config, Vec::new());
    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });
    run_shared_folder_scan(&mut session);
    let startup_snapshot = session.startup_diag.clone();
    let startup_logs = session.shared_cache_log.emitted;
    let startup_runtime = session.shared_cache_runtime;
    assert_eq!(startup_snapshot.shared_cache_miss, 1);
    assert_eq!(startup_logs, 1);

    // Unchanged periodic ticks neither rescan nor log nor touch diagnostics.
    for _ in 0..8 {
        session.shared_folders_checked_at = Instant::now() - Duration::from_secs(60);
        session.tick();
        assert_eq!(session.startup_diag, startup_snapshot);
        assert_eq!(session.shared_cache_log.emitted, startup_logs);
        assert_eq!(session.shared_cache_runtime, startup_runtime);
    }

    // A real file addition logs once, updates runtime counters, and still
    // leaves the startup diagnostic snapshot frozen.
    std::fs::write(shared.join("second.bin"), b"second live file").unwrap();
    run_shared_folder_scan(&mut session);
    session.tick();
    let after_add_logs = session.shared_cache_log.emitted;
    assert_eq!(after_add_logs, startup_logs + 1);
    assert_eq!(session.startup_diag, startup_snapshot);
    assert_eq!(
        session.shared_cache_runtime.scans,
        startup_runtime.scans + 1
    );
    assert_eq!(session.shared_cache_runtime.miss, startup_runtime.miss + 1);
    for _ in 0..8 {
        session.shared_folders_checked_at = Instant::now() - Duration::from_secs(60);
        session.tick();
        assert_eq!(session.startup_diag, startup_snapshot);
        assert_eq!(session.shared_cache_log.emitted, after_add_logs);
    }

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn startup_diag_records_bittorrent_restore_time_and_state() {
    let dir = unique_path("bt-restore-diag");
    let download_dir = dir.join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();
    let data = b"persisted torrent payload for startup diagnostics".to_vec();
    let mut info = BTreeMap::new();
    info.insert(
        "length".to_string(),
        lphant_bittorrent::Value::int(data.len() as i64),
    );
    info.insert(
        "name".to_string(),
        lphant_bittorrent::Value::text("diag.bin"),
    );
    info.insert(
        "piece length".to_string(),
        lphant_bittorrent::Value::int(16_384),
    );
    info.insert(
        "pieces".to_string(),
        lphant_bittorrent::Value::bytes(lphant_bittorrent::sha1(&data).to_vec()),
    );
    let mut root = BTreeMap::new();
    root.insert("announce".to_string(), lphant_bittorrent::Value::text(""));
    root.insert("info".to_string(), lphant_bittorrent::Value::dict(info));
    let torrent = lphant_bittorrent::bencode::encode(&lphant_bittorrent::Value::dict(root));
    let torrent_path = dir.join("diag.torrent");
    std::fs::write(&torrent_path, &torrent).unwrap();
    std::fs::write(download_dir.join("diag.bin"), &data).unwrap();
    let config_path = dir.join("config.xml");
    let make_session = || {
        let mut session = Session::new(Config::new("0.02"), Vec::new());
        session.config_path = Some(config_path.clone());
        session.download_dir = Some(download_dir.clone());
        session.start_services(&ServiceConfig {
            bt_port: Some(0),
            bt_dir: Some(download_dir.clone()),
            ..ServiceConfig::default()
        });
        assert!(session.bittorrent.is_some(), "bt: {:?}", session.bt_error);
        session
    };

    let mut first = make_session();
    let added = first.handle(Command::BitTorrent(BtAction::Add(
        torrent_path.to_string_lossy().into_owned(),
    )));
    assert!(added.contains("added torrent"), "{added}");
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if first
            .bittorrent
            .as_ref()
            .unwrap()
            .list()
            .first()
            .is_some_and(|torrent| torrent.finished)
        {
            break;
        }
        first.tick();
        thread::sleep(Duration::from_millis(20));
    }
    drop(first);

    let mut second = make_session();
    assert!(second.startup_diag.bt_restore_nanos > 0);
    assert_eq!(second.startup_diag.bt_restore_torrents, 1);
    assert!(
        !second.startup_diag.bt_restore_state.is_empty()
            && second.startup_diag.bt_restore_state != "none",
        "unexpected state: {}",
        second.startup_diag.bt_restore_state
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while second.bt_restore_started_at.is_some() && Instant::now() < deadline {
        second.tick();
        thread::sleep(Duration::from_millis(20));
    }
    assert!(second.startup_diag.bt_restore_settled_nanos > 0);
    let status = second.render_status();
    assert!(status.contains("bt restore"), "{status}");
    assert!(status.contains("1 torrent(s)"), "{status}");
    drop(second);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn finalize_avoids_collisions_and_removes_temp_metadata() {
    let dir = unique_path("finalize-collision");
    let temp = dir.join(".tmp");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("collide.bin"), b"existing").unwrap();

    let data: Vec<u8> = (0..5_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let hash = md4(&data);
    let mut download = Download::new(hash, data.len() as u64, vec![hash]);
    download.name = "collide.bin".into();

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.downloads.add(download);
    session.persist_downloads().unwrap();
    assert!(temp.join("001.part").exists());
    assert!(temp.join("001.part.met").exists());
    std::fs::write(temp.join("001.part"), &data).unwrap();
    session
        .downloads
        .get_mut(0)
        .unwrap()
        .receive(0, data.len() as u64);

    session.finalize_completed_hash(&hash);
    assert_eq!(std::fs::read(dir.join("collide.bin")).unwrap(), b"existing");
    assert_eq!(std::fs::read(dir.join("collide (1).bin")).unwrap(), data);
    assert!(!temp.join("001.part").exists());
    assert!(!temp.join("001.part.met").exists());
    assert_eq!(
        session.completed_paths.get(&hash),
        Some(&dir.join("collide (1).bin"))
    );

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sanitize_download_name_blocks_path_traversal() {
    let hash = [0x11; 16];
    assert_eq!(
        sanitize_download_name("../evil/name.bin", &hash),
        ".._evil_name.bin"
    );
    assert_eq!(
        sanitize_download_name("..", &hash),
        format!("lphant-{}", hex(&hash))
    );
    assert_eq!(
        sanitize_download_name("  ", &hash),
        format!("lphant-{}", hex(&hash))
    );
    assert_eq!(sanitize_download_name("a\\b\0c.txt", &hash), "a_b_c.txt");
    let long = "x".repeat(300);
    let sanitized = sanitize_download_name(&long, &hash);
    assert!(sanitized.len() <= 200);
    assert!(sanitized.ends_with(&format!("-{}", &hex(&hash)[..8])));
}

#[test]
fn tick_refreshes_the_web_snapshot_without_a_command() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.start_web(0, None).unwrap();
    let mut download = Download::new([0x42; 16], 100, vec![[0x42; 16]]);
    download.name = "queued.bin".into();
    session.downloads.add(download);
    session.tick();
    {
        let state = session.web_state.as_ref().unwrap().read().unwrap();
        assert_eq!(state.downloads.len(), 1);
        assert_eq!(state.downloads[0].name, "queued.bin");
        assert_eq!(state.downloads[0].progress, 0);
    }
    session.downloads.get_mut(0).unwrap().receive(0, 100);
    session.tick();
    let state = session.web_state.as_ref().unwrap().read().unwrap();
    assert_eq!(state.downloads[0].progress, 100);
}

#[test]
fn global_udp_source_lookup_caches_sources_and_rearms_pending_transfer() {
    use std::net::UdpSocket;

    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let udp_addr = socket.local_addr().unwrap();
    let hash = [0x6B; 16];
    let mock = thread::spawn(move || {
        let mut buffer = [0u8; 128];
        let (length, sender) = socket.recv_from(&mut buffer).unwrap();
        let mut expected = vec![0xE3, 0x9A];
        expected.extend_from_slice(&hash);
        assert_eq!(&buffer[..length], expected.as_slice());
        let mut reply = vec![0xE3, 0x9B];
        reply.extend_from_slice(&hash);
        reply.push(1);
        reply.extend_from_slice(&u32::from_le_bytes([127, 0, 0, 1]).to_le_bytes());
        reply.extend_from_slice(&4000u16.to_le_bytes());
        socket.send_to(&reply, sender).unwrap();
    });
    let entry = ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: udp_addr.port() - 4,
        tags: Vec::new(),
    };
    let mut session = Session::new(Config::new("0.02"), vec![entry]);
    let mut download = Download::new(hash, 100, Vec::new());
    download.name = "udp-source.bin".into();
    session.downloads.add(download);
    assert!(session.start_global_source_lookup(hash));
    let deadline = Instant::now() + Duration::from_secs(3);
    while session.global_lookup_inflight.contains(&hash) {
        assert!(Instant::now() < deadline, "UDP source lookup timed out");
        session.tick();
        thread::sleep(Duration::from_millis(10));
    }
    let sources = session
        .global_source_cache
        .get(&hash)
        .cloned()
        .unwrap_or_default();
    assert_eq!(sources.len(), 1, "{sources:?}");
    assert_eq!(sources[0].port, 4000);
    assert!(session.pending_transfers.contains_key(&hash));
    mock.join().unwrap();
}

#[test]
fn tick_samples_per_peer_upload_speed_into_web_uploads() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.start_web(0, None).unwrap();
    let user_hash = [0x11; 16];
    session
        .uploads
        .enqueue(UploadPeer::new(user_hash, "uploader", 4096));
    session.uploads.grant_next();
    session.upload_speeds.insert(
        user_hash,
        SpeedSample {
            bytes: 0,
            at: Instant::now() - Duration::from_secs(1),
            per_sec: 0,
        },
    );
    session.uploads.record_granted(&user_hash, 768);
    session.tick();
    let state = session.web_state.as_ref().unwrap().read().unwrap();
    assert_eq!(state.uploads.len(), 1);
    assert_eq!(state.uploads[0].peer_name, "uploader");
    assert_eq!(state.uploads[0].speed, 768);
}

#[test]
fn takes_foreground_web_commands() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.start_web(0, None).unwrap();
    session
        .web_state
        .as_ref()
        .unwrap()
        .write()
        .unwrap()
        .pending_commands
        .push("status".to_string());
    assert_eq!(session.take_web_commands(), vec!["status".to_string()]);
    assert!(session.take_web_commands().is_empty());
    {
        let mut state = session.web_state.as_ref().unwrap().write().unwrap();
        state.search_pending = true;
        state.match_pending = true;
        state.bt_probe_pending = true;
    }
    session.finish_web_commands();
    let state = session.web_state.as_ref().unwrap().read().unwrap();
    assert!(!state.search_pending);
    assert!(!state.match_pending);
    assert!(!state.bt_probe_pending);
}

#[cfg(unix)]
#[test]
fn web_serves_concurrent_requests_while_control_blocks() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::UnixListener;

    let socket_path = unique_path("web-concurrency.sock");
    let _ = std::fs::remove_file(&socket_path);
    let listener = UnixListener::bind(&socket_path).unwrap();
    let (accepted_tx, accepted_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let mock = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        accepted_tx.send(()).unwrap();
        let _ = release_rx.recv_timeout(Duration::from_secs(3));
        stream.write_all(b"ok\n").unwrap();
        stream.flush().unwrap();
    });

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.start_web(0, None).unwrap();
    let address = session.web_addr.unwrap();
    session
        .web_state
        .as_ref()
        .unwrap()
        .write()
        .unwrap()
        .control_socket = Some(socket_path.clone());

    fn raw_http(address: std::net::SocketAddr, request: &str) -> String {
        let mut stream = std::net::TcpStream::connect(address).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    let body = "action=stop&index=0";
    let slow_request = format!(
        "POST /control HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
             Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let slow = thread::spawn(move || raw_http(address, &slow_request));
    accepted_rx.recv_timeout(Duration::from_secs(2)).unwrap();

    // While /control waits on the daemon socket, /status must still answer.
    let started = Instant::now();
    let fast = raw_http(
        address,
        "GET /status HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    let elapsed = started.elapsed();
    assert!(fast.starts_with("HTTP/1.1 200 OK"), "{fast}");
    let _ = release_tx.send(());
    slow.join().unwrap();
    mock.join().unwrap();
    let _ = std::fs::remove_file(&socket_path);
    assert!(
        elapsed < Duration::from_secs(1),
        "concurrent request was blocked for {elapsed:?}"
    );
}

#[test]
fn web_config_and_addlink_apply_through_session_commands() {
    use std::io::{Read, Write};

    let dir = unique_path("web-commands");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("MaxConnections", "int", Value::Int(140));
    config.write_file(&path).unwrap();

    let mut session = Session::load(Some(&path), None);
    session.start_web(0, None).unwrap();
    let address = session.web_addr.unwrap();

    let post = |path: &str, body: &str| -> String {
        let mut stream = std::net::TcpStream::connect(address).unwrap();
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
                 Content-Type: application/x-www-form-urlencoded\r\n\
                 Content-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    };
    let get = |path: &str| -> String {
        let mut stream = std::net::TcpStream::connect(address).unwrap();
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    };

    let response = post("/config", "key=MaxConnections&value=200");
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
    let hash = "C".repeat(32);
    let body = format!("elink=ed2k%3A%2F%2F%7Cfile%7Cweb.bin%7C5%7C{}%7C%2F", hash);
    let response = post("/addlink", &body);
    assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");

    let commands = session.take_web_commands();
    assert_eq!(
        commands,
        vec![
            "setconfig MaxConnections 200".to_string(),
            format!("ed2k://|file|web.bin|5|{hash}|/"),
        ]
    );
    for command in commands {
        let parsed = crate::command::parse(&command).unwrap();
        session.handle(parsed);
    }

    assert_eq!(session.config.get_int("MaxConnections"), Some(200));
    let reloaded = Config::parse_file(&path).unwrap();
    assert_eq!(reloaded.get_int("MaxConnections"), Some(200));
    assert_eq!(session.downloads.len(), 1);
    assert_eq!(session.downloads.get(0).unwrap().name, "web.bin");

    let config_page = get("/config");
    assert!(
        config_page.contains("title=\"MaxConnections\""),
        "{config_page}"
    );
    assert!(
        config_page
            .contains("type=\"number\" step=\"1\" min=\"0\" data-config-control value=\"200\""),
        "{config_page}"
    );
    let home = get("/");
    assert!(home.contains("web.bin"), "{home}");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn status_files_and_web_report_real_transfer_speeds() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let link = sample_link("speed.bin", 0x66, 100);
    session.add_link(&link);
    let hash = session.downloads.get(0).unwrap().file_hash;
    session.download_speeds.insert(
        hash,
        SpeedSample {
            bytes: 0,
            at: Instant::now(),
            per_sec: 2048,
        },
    );

    let status = session.render_status();
    assert!(
        status.contains("Download Speed:2048 (EDK: 2048)(BT: 0)"),
        "{status}"
    );
    let files = session.render_files(FilesFilter::default());
    assert!(files.contains("2KB/s"), "{files}");
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.downloads[0].speed, 2048);
}

#[test]
fn bt_add_accepts_http_torrent_url() {
    use std::collections::BTreeMap;
    use std::io::{Read, Write};

    let mut info = BTreeMap::new();
    info.insert("length".to_string(), lphant_bittorrent::Value::int(12));
    info.insert(
        "name".to_string(),
        lphant_bittorrent::Value::text("url.bin"),
    );
    info.insert(
        "piece length".to_string(),
        lphant_bittorrent::Value::int(16_384),
    );
    info.insert(
        "pieces".to_string(),
        lphant_bittorrent::Value::bytes(lphant_bittorrent::sha1(b"hello lphant!").to_vec()),
    );
    let mut root = BTreeMap::new();
    root.insert("announce".to_string(), lphant_bittorrent::Value::text(""));
    root.insert("info".to_string(), lphant_bittorrent::Value::dict(info));
    let body = lphant_bittorrent::bencode::encode(&lphant_bittorrent::Value::dict(root));

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 2048];
        let _ = stream.read(&mut request);
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-bittorrent\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(header.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
        stream.flush().unwrap();
    });

    let dir = unique_path("bt-url");
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: dir.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));
    let output = session.handle(Command::BitTorrent(BtAction::Add(format!(
        "http://{address}/url.torrent"
    ))));
    assert!(output.contains("bt: added torrent"), "{output}");
    server.join().unwrap();

    let listing = session.render_bt();
    assert!(listing.contains("url.bin"), "{listing}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn removing_deleted_torrent_prunes_missing_shared_ed2k_entry() {
    use std::collections::BTreeMap;

    let dir = unique_path("bt-shared-prune");
    std::fs::create_dir_all(&dir).unwrap();
    let data = b"completed torrent in shared folder".to_vec();
    let file_path = dir.join("existing.bin");
    std::fs::write(&file_path, &data).unwrap();

    let mut info = BTreeMap::new();
    info.insert(
        "length".to_string(),
        lphant_bittorrent::Value::int(data.len() as i64),
    );
    info.insert(
        "name".to_string(),
        lphant_bittorrent::Value::text("existing.bin"),
    );
    info.insert(
        "piece length".to_string(),
        lphant_bittorrent::Value::int(16_384),
    );
    info.insert(
        "pieces".to_string(),
        lphant_bittorrent::Value::bytes(lphant_bittorrent::sha1(&data).to_vec()),
    );
    let mut root = BTreeMap::new();
    root.insert("announce".to_string(), lphant_bittorrent::Value::text(""));
    root.insert("info".to_string(), lphant_bittorrent::Value::dict(info));
    let torrent = lphant_bittorrent::bencode::encode(&lphant_bittorrent::Value::dict(root));

    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![dir.display().to_string()]),
    );
    let mut session = Session::new(config, Vec::new());
    session.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: dir.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));
    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });
    run_shared_folder_scan(&mut session);
    assert_eq!(
        session.ed2k.as_ref().unwrap().shared_files().len(),
        1,
        "shared folder file should be registered"
    );

    let id = session
        .bittorrent
        .as_ref()
        .unwrap()
        .add_torrent_file(torrent)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(torrent) = session.bittorrent.as_ref().unwrap().get(id) {
            if torrent.finished && torrent.progress_bytes == data.len() as u64 {
                break;
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        session
            .bittorrent
            .as_ref()
            .unwrap()
            .get(id)
            .is_some_and(|torrent| torrent.finished),
        "existing torrent file was not verified"
    );

    let output = session.handle(Command::BitTorrent(BtAction::Remove {
        id,
        delete_files: true,
    }));
    assert!(output.starts_with("bt: removed"), "{output}");
    assert!(!file_path.exists());
    assert!(
        session.ed2k.as_ref().unwrap().shared_files().is_empty(),
        "removed torrent left a ghost shared entry"
    );
    assert!(session
        .render_shared()
        .contains("There is no shared files yet."));

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bittorrent_torrents_persist_across_restart_and_removal() {
    use std::collections::BTreeMap;

    let dir = unique_path("bt-persist");
    std::fs::create_dir_all(&dir).unwrap();
    let data = b"persisted torrent payload".to_vec();
    let mut info = BTreeMap::new();
    info.insert(
        "length".to_string(),
        lphant_bittorrent::Value::int(data.len() as i64),
    );
    info.insert(
        "name".to_string(),
        lphant_bittorrent::Value::text("persisted.bin"),
    );
    info.insert(
        "piece length".to_string(),
        lphant_bittorrent::Value::int(16_384),
    );
    info.insert(
        "pieces".to_string(),
        lphant_bittorrent::Value::bytes(lphant_bittorrent::sha1(&data).to_vec()),
    );
    let mut root = BTreeMap::new();
    root.insert("announce".to_string(), lphant_bittorrent::Value::text(""));
    root.insert("info".to_string(), lphant_bittorrent::Value::dict(info));
    let torrent = lphant_bittorrent::bencode::encode(&lphant_bittorrent::Value::dict(root));
    let torrent_path = dir.join("payload.torrent");
    std::fs::write(&torrent_path, &torrent).unwrap();
    let config_path = dir.join("config.xml");
    let download_dir = dir.join("downloads");
    let persistence_dir = dir.join("bittorrent");
    std::fs::create_dir_all(&download_dir).unwrap();
    std::fs::write(download_dir.join("persisted.bin"), &data).unwrap();

    let make_session = |config_path: &std::path::Path, download_dir: &std::path::Path| {
        let mut session = Session::new(Config::new("0.02"), Vec::new());
        session.config_path = Some(config_path.to_path_buf());
        session.download_dir = Some(download_dir.to_path_buf());
        let bt = BtSession::new(BtConfig {
            download_dir: download_dir.to_path_buf(),
            disable_trackers: true,
            persistence_dir: Some(persistence_dir.clone()),
            fastresume: true,
            ..BtConfig::default()
        })
        .unwrap();
        session.bittorrent = Some(Arc::new(bt));
        session
    };
    let wait_for = |session: &Session, present: bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let has = session
                .bittorrent
                .as_ref()
                .is_some_and(|bt| !bt.list().is_empty());
            if has == present {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("timed out waiting for torrent present={present}");
    };

    let mut first = make_session(&config_path, &download_dir);
    let output = first.handle(Command::BitTorrent(BtAction::Add(
        torrent_path.display().to_string(),
    )));
    assert!(output.contains("bt: added torrent"), "{output}");
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if first
            .bittorrent
            .as_ref()
            .unwrap()
            .list()
            .first()
            .is_some_and(|torrent| torrent.finished)
        {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(persistence_dir.join("session.json").exists());
    assert!(std::fs::read_dir(&persistence_dir).unwrap().any(|entry| {
        entry
            .ok()
            .is_some_and(|entry| entry.path().extension().is_some_and(|ext| ext == "bitv"))
    }));
    assert!(decode_bittorrent_sources(b"not a state file").is_none());
    drop(first);

    // librqbit session persistence restores the torrent without our old helper.
    let mut second = make_session(&config_path, &download_dir);
    wait_for(&second, true);
    let restored = second.render_bt();
    assert!(restored.contains("persisted.bin"), "{restored}");
    let id = second.bittorrent.as_ref().unwrap().list()[0].id;
    let output = second.handle(Command::BitTorrent(BtAction::Remove {
        id,
        delete_files: false,
    }));
    assert!(output.starts_with("bt: removed"), "{output}");
    drop(second);

    let third = make_session(&config_path, &download_dir);
    wait_for(&third, false);
    assert!(third.bittorrent.as_ref().unwrap().list().is_empty());
    drop(third);

    // Legacy bittorrent.state is migrated once into librqbit persistence.
    let mut legacy = b"LPHBT1\n".to_vec();
    legacy.push(1);
    legacy.extend_from_slice(&(torrent.len() as u64).to_be_bytes());
    legacy.extend_from_slice(&torrent);
    let legacy_path = config_path.with_file_name("bittorrent.state");
    std::fs::write(&legacy_path, &legacy).unwrap();
    assert_eq!(
        decode_bittorrent_sources(&legacy).unwrap(),
        vec![BtSource::File(torrent.clone())]
    );
    let mut fourth = Session::new(Config::new("0.02"), Vec::new());
    fourth.config_path = Some(config_path.clone());
    fourth.download_dir = Some(download_dir.clone());
    let bt = Arc::new(
        BtSession::new(BtConfig {
            download_dir: download_dir.clone(),
            disable_trackers: true,
            persistence_dir: Some(persistence_dir.clone()),
            fastresume: true,
            ..BtConfig::default()
        })
        .unwrap(),
    );
    fourth.bittorrent = Some(Arc::clone(&bt));
    fourth.migrate_legacy_bittorrent_state(&bt);
    assert!(!legacy_path.exists());
    assert!(!bt.list().is_empty());
    drop(fourth);

    let _ = std::fs::remove_dir_all(dir);
}

fn hybrid_torrent_bytes(
    name: &str,
    data: &[u8],
    piece_length: u64,
    announce: Option<&str>,
) -> Vec<u8> {
    use lphant_bittorrent::bencode::{self, Value};
    use std::collections::BTreeMap;

    let pieces: Vec<u8> = data
        .chunks(piece_length as usize)
        .flat_map(lphant_bittorrent::sha1::sha1)
        .collect();
    let mut info = BTreeMap::new();
    info.insert("length".into(), Value::int(data.len() as i64));
    info.insert("name".into(), Value::text(name));
    info.insert("piece length".into(), Value::int(piece_length as i64));
    info.insert("pieces".into(), Value::bytes(pieces));
    let mut root = BTreeMap::new();
    if let Some(announce) = announce {
        root.insert("announce".into(), Value::text(announce));
    }
    root.insert("info".into(), Value::dict(info));
    bencode::encode(&Value::dict(root))
}

fn spawn_hybrid_bt_tracker(
    peer: SocketAddr,
    info_hash: [u8; 20],
) -> (String, thread::JoinHandle<()>) {
    use lphant_bittorrent::bencode::{self, Value};
    use std::collections::BTreeMap;
    use std::io::{Read, Write};

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while stream.read(&mut byte).unwrap_or(0) == 1 {
            request.push(byte[0]);
            if request.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let request_text = String::from_utf8_lossy(&request);
        let encoded: String = info_hash
            .iter()
            .map(|byte| format!("%{byte:02X}"))
            .collect();
        assert!(
            request_text.contains(&format!("info_hash={encoded}"))
                || request_text.contains("info_hash="),
            "bad tracker request: {request_text}"
        );
        let SocketAddr::V4(peer_v4) = peer else {
            panic!("IPv4 peer required");
        };
        let mut compact = peer_v4.ip().octets().to_vec();
        compact.extend_from_slice(&peer_v4.port().to_be_bytes());
        let mut root = BTreeMap::new();
        root.insert("interval".into(), Value::int(5));
        root.insert("peers".into(), Value::bytes(compact));
        let body = bencode::encode(&Value::dict(root));
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(response.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
    });
    (format!("http://{addr}/announce"), handle)
}

fn spawn_hybrid_bt_seeder(
    data: Vec<u8>,
    piece_length: u64,
    info_hash: [u8; 20],
) -> (SocketAddr, thread::JoinHandle<()>) {
    use lphant_bittorrent::peer::{
        read_handshake, read_message, write_handshake, write_message, Handshake, Message,
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let client = read_handshake(&mut stream).unwrap();
        assert_eq!(client.info_hash, info_hash);
        write_handshake(&mut stream, &Handshake::new(info_hash, [0x88; 20])).unwrap();
        let piece_count = data.len().div_ceil(piece_length as usize);
        let mut bitfield = vec![0u8; piece_count.div_ceil(8)];
        for index in 0..piece_count {
            bitfield[index / 8] |= 0x80 >> (index % 8);
        }
        let mut sent_bitfield = false;
        loop {
            let message = match read_message(&mut stream) {
                Ok(message) => message,
                Err(_) => break,
            };
            match message {
                Message::Interested if !sent_bitfield => {
                    write_message(&mut stream, &Message::Bitfield(bitfield.clone())).unwrap();
                    write_message(&mut stream, &Message::Unchoke).unwrap();
                    sent_bitfield = true;
                }
                Message::Request {
                    index,
                    begin,
                    length,
                } => {
                    let start = index as usize * piece_length as usize + begin as usize;
                    let end = start + length as usize;
                    if end <= data.len() {
                        write_message(
                            &mut stream,
                            &Message::Piece {
                                index,
                                begin,
                                data: data[start..end].to_vec(),
                            },
                        )
                        .unwrap();
                    }
                }
                _ => {}
            }
        }
    });
    (addr, handle)
}

#[test]
fn attach_hybrid_downloads_via_bittorrent_and_finalizes() {
    let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 23 + 5) as u8).collect();
    let name = "hybrid.bin";
    let hash = md4(&data);
    let piece_length = 16 * 1024;
    let placeholder = hybrid_torrent_bytes(name, &data, piece_length, None);
    let info_hash = lphant_bittorrent::TorrentInfo::parse(&placeholder)
        .unwrap()
        .info_hash;
    let (peer_addr, peer) = spawn_hybrid_bt_seeder(data.clone(), piece_length, info_hash);
    let (announce, tracker) = spawn_hybrid_bt_tracker(peer_addr, info_hash);
    let bytes = hybrid_torrent_bytes(name, &data, piece_length, Some(&announce));
    assert_eq!(
        lphant_bittorrent::TorrentInfo::parse(&bytes)
            .unwrap()
            .info_hash,
        info_hash
    );

    let dir = unique_path("hybrid-attach");
    std::fs::create_dir_all(&dir).unwrap();
    let torrent_path = dir.join("hybrid.torrent");
    std::fs::write(&torrent_path, &bytes).unwrap();

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.config.set("TCPPort", "ushort", Value::UShort(0));
    session.start_services(&ServiceConfig {
        bt_port: Some(0),
        bt_dir: Some(dir.clone()),
        ..ServiceConfig::default()
    });
    assert!(
        session.bittorrent.is_some(),
        "bt: {}",
        session.bt_error.clone().unwrap_or_default()
    );
    let added = session.handle(Command::BitTorrent(BtAction::Add(
        torrent_path.to_string_lossy().into_owned(),
    )));
    assert!(added.contains("added torrent"), "{added}");
    let torrent_id = session.bittorrent.as_ref().unwrap().list()[0].id;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline
        && session
            .bittorrent
            .as_ref()
            .and_then(|bt| bt.torrent_bytes(torrent_id))
            .is_none()
    {
        thread::sleep(Duration::from_millis(10));
    }
    let link = format!(
        "ed2k://|file|{name}|{}|{}|/",
        data.len(),
        hex(&hash).to_uppercase()
    );
    let output = session.handle(Command::Attach {
        index: torrent_id,
        link,
    });
    assert!(output.contains("attached"), "{output}");
    assert!(session.hybrids.contains_key(&hash));
    assert!(session.bt_hybrids.contains_key(&torrent_id));
    assert!(session
        .bittorrent
        .as_ref()
        .is_none_or(|bt| bt.get(torrent_id).is_none()));

    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline && !session.completed_paths.contains_key(&hash) {
        session.tick();
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        session.completed_paths.contains_key(&hash),
        "hybrid did not finalize: {} errors={:?}",
        session.render_files(FilesFilter::default()),
        session.transfer_errors
    );
    let final_path = session.completed_paths.get(&hash).unwrap().clone();
    assert_eq!(std::fs::read(&final_path).unwrap(), data);
    assert!(session
        .downloads
        .get(0)
        .is_some_and(|download| download.is_complete()));
    assert!(session.transfer_errors.is_empty());
    let entry = session.hybrids.get(&hash).expect("seeding entry");
    assert!(entry.finalized);
    assert!(entry.worker.is_some());
    drop(session);
    peer.join().unwrap();
    tracker.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(final_path);
}

#[test]
fn attach_hybrid_downloads_via_ed2k_and_shares() {
    let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 31 + 3) as u8).collect();
    let name = "hybrid-edk.bin";
    let hash = md4(&data);
    let (peer_addr, peer) = spawn_mock_peer(data.clone(), hash);
    let (server_addr, server) = spawn_source_server(peer_addr, hash, Duration::from_millis(500));
    let bytes = hybrid_torrent_bytes(name, &data, 16 * 1024, None);

    let dir = unique_path("hybrid-edk");
    std::fs::create_dir_all(&dir).unwrap();
    let torrent_path = dir.join("hybrid-edk.torrent");
    std::fs::write(&torrent_path, &bytes).unwrap();

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.config.set("TCPPort", "ushort", Value::UShort(0));
    session.start_services(&ServiceConfig {
        bt_port: Some(0),
        bt_dir: Some(dir.clone()),
        ed2k_server: Some(server_addr),
        ..ServiceConfig::default()
    });
    assert!(session.bittorrent.is_some());
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline
        && !session
            .ed2k
            .as_ref()
            .is_some_and(|service| service.status().connected)
    {
        thread::sleep(Duration::from_millis(20));
    }
    let added = session.handle(Command::BitTorrent(BtAction::Add(
        torrent_path.to_string_lossy().into_owned(),
    )));
    assert!(added.contains("added torrent"), "{added}");
    let torrent_id = session.bittorrent.as_ref().unwrap().list()[0].id;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline
        && session
            .bittorrent
            .as_ref()
            .and_then(|bt| bt.torrent_bytes(torrent_id))
            .is_none()
    {
        thread::sleep(Duration::from_millis(10));
    }
    let link = format!(
        "ed2k://|file|{name}|{}|{}|/",
        data.len(),
        hex(&hash).to_uppercase()
    );
    let output = session.handle(Command::Attach {
        index: torrent_id,
        link,
    });
    assert!(output.contains("attached"), "{output}");

    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline && !session.completed_paths.contains_key(&hash) {
        session.tick();
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        session.completed_paths.contains_key(&hash),
        "hybrid edk did not finalize: {} errors={:?}",
        session.render_files(FilesFilter::default()),
        session.transfer_errors
    );
    let final_path = session.completed_paths.get(&hash).unwrap().clone();
    assert_eq!(std::fs::read(&final_path).unwrap(), data);
    assert!(session
        .ed2k
        .as_ref()
        .unwrap()
        .shared_files()
        .iter()
        .any(|shared| shared.name == name));
    drop(session);
    peer.join().unwrap();
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(final_path);
}

#[test]
fn detach_hybrid_stops_only_bittorrent_side() {
    let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 7 + 1) as u8).collect();
    let name = "detach.bin";
    let hash = md4(&data);
    let bytes = hybrid_torrent_bytes(name, &data, 16 * 1024, None);
    let dir = unique_path("hybrid-detach");
    std::fs::create_dir_all(&dir).unwrap();
    let torrent_path = dir.join("detach.torrent");
    std::fs::write(&torrent_path, &bytes).unwrap();

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.start_services(&ServiceConfig {
        bt_port: Some(0),
        bt_dir: Some(dir.clone()),
        ..ServiceConfig::default()
    });
    let added = session.handle(Command::BitTorrent(BtAction::Add(
        torrent_path.to_string_lossy().into_owned(),
    )));
    assert!(added.contains("added torrent"), "{added}");
    let torrent_id = session.bittorrent.as_ref().unwrap().list()[0].id;
    let link = format!(
        "ed2k://|file|{name}|{}|{}|/",
        data.len(),
        hex(&hash).to_uppercase()
    );
    let output = session.handle(Command::Attach {
        index: torrent_id,
        link,
    });
    assert!(output.contains("attached"), "{output}");
    assert!(session.hybrids.get(&hash).unwrap().worker.is_some());
    let detached = session.handle(Command::DetachLink { index: torrent_id });
    assert!(detached.contains("detached links"), "{detached}");
    let entry = session.hybrids.get(&hash).unwrap();
    assert!(entry.worker.is_none());
    assert!(session.downloads.find_by_hash(&hash).is_some());
    assert!(!session.downloads.get(0).unwrap().is_stopped());
    assert!(session.bt_hybrids.is_empty());
    drop(session);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hybrid_state_restores_after_session_restart() {
    let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 11 + 9) as u8).collect();
    let name = "restored-hybrid.bin";
    let hash = md4(&data);
    let bytes = hybrid_torrent_bytes(name, &data, 16 * 1024, None);
    let dir = unique_path("hybrid-restart");
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.write_file(&config_path).unwrap();
    let torrent_path = dir.join("restored-hybrid.torrent");
    std::fs::write(&torrent_path, &bytes).unwrap();

    let mut first = Session::new(Config::new("0.02"), Vec::new());
    first.download_dir = Some(dir.clone());
    first.start_services(&ServiceConfig {
        bt_port: Some(0),
        bt_dir: Some(dir.clone()),
        ..ServiceConfig::default()
    });
    let added = first.handle(Command::BitTorrent(BtAction::Add(
        torrent_path.to_string_lossy().into_owned(),
    )));
    assert!(added.contains("added torrent"), "{added}");
    let torrent_id = first.bittorrent.as_ref().unwrap().list()[0].id;
    let link = format!(
        "ed2k://|file|{name}|{}|{}|/",
        data.len(),
        hex(&hash).to_uppercase()
    );
    let output = first.handle(Command::Attach {
        index: torrent_id,
        link,
    });
    assert!(output.contains("attached"), "{output}");
    drop(first);

    let restored = Session::load_with_services(
        Some(&config_path),
        None,
        Some(&dir),
        &ServiceConfig {
            bt_port: Some(0),
            bt_dir: Some(dir.clone()),
            ..ServiceConfig::default()
        },
    );
    assert!(
        restored.hybrids.contains_key(&hash),
        "hybrid metadata was not restored; downloads={:?}",
        restored.downloads.len()
    );
    assert!(restored.hybrids.get(&hash).unwrap().worker.is_some());
    assert!(restored.downloads.find_by_hash(&hash).is_some());
    assert!(!restored.pending_transfers.contains_key(&hash));
    assert_eq!(restored.hybrids.get(&hash).unwrap().spec.name, name);
    drop(restored);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn detach_clears_pending_hybrid_attachment() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let link = sample_link("magnet.bin", 0x66, 10);
    session.pending_hybrid_attachments.push((7, link));
    let detached = session.handle(Command::DetachLink { index: 7 });
    assert!(detached.contains("detached pending"), "{detached}");
    assert!(session.pending_hybrid_attachments.is_empty());
}

#[test]
fn pending_hybrid_attach_starts_when_torrent_metadata_is_ready() {
    let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 19 + 7) as u8).collect();
    let name = "pending.bin";
    let hash = md4(&data);
    let bytes = hybrid_torrent_bytes(name, &data, 16 * 1024, None);
    let dir = unique_path("hybrid-pending");
    std::fs::create_dir_all(&dir).unwrap();
    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        ..BtConfig::default()
    })
    .unwrap();
    let torrent_id = bt.add_torrent_file(bytes).unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.bittorrent = Some(Arc::new(bt));
    let link = format!(
        "ed2k://|file|{name}|{}|{}|/",
        data.len(),
        hex(&hash).to_uppercase()
    );
    session.pending_hybrid_attachments.push((torrent_id, link));
    session.tick();
    assert!(session.pending_hybrid_attachments.is_empty());
    assert!(session.hybrids.contains_key(&hash));
    assert!(session.bt_hybrids.contains_key(&torrent_id));
    assert!(session.downloads.find_by_hash(&hash).is_some());
    drop(session);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn attach_requires_bittorrent_and_a_link() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let link = sample_link("attached.bin", 0x44, 10);
    let output = session.handle(Command::Attach {
        index: 0,
        link: link.clone(),
    });
    assert!(output.contains("BitTorrent is disabled"), "{output}");
    let output = session.handle(Command::DetachLink { index: 0 });
    assert!(output.contains("no links attached"), "{output}");
}

#[test]
fn renders_kad_and_bittorrent_disabled() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    assert_eq!(
        session.handle(Command::Kad(KadAction::Status)),
        "kad: disabled\n"
    );
    assert_eq!(
        session.handle(Command::BitTorrent(BtAction::List)),
        "bt: disabled\n"
    );
}

#[test]
fn starts_kad_on_an_ephemeral_port() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.start_services(&ServiceConfig {
        kad_port: Some(0),
        ..ServiceConfig::default()
    });
    let text = session.handle(Command::Kad(KadAction::Status));
    assert!(
        text.starts_with("kad: listening on [::]:")
            || text.starts_with("kad: listening on 0.0.0.0:"),
        "{text}"
    );
    assert!(text.contains("kad id: "), "{text}");
    assert!(text.contains("nodes: 0"), "{text}");

    let bootstrap = session.handle(Command::Kad(KadAction::Bootstrap(
        "127.0.0.1:1".to_string(),
    )));
    assert!(
        bootstrap.starts_with("kad: bootstrap sent to 127.0.0.1:1"),
        "{bootstrap}"
    );
    assert_eq!(
        session.handle(Command::Kad(KadAction::Refresh)),
        "kad: refreshed 0 node(s)\n"
    );
    assert_eq!(
        session.handle(Command::Kad(KadAction::Firewall)),
        "kad firewall: no known nodes\n"
    );
    assert_eq!(
        session.handle(Command::Kad(KadAction::SearchKeyword("bad".to_string()))),
        "kad searchkey: key must be 32 hex characters\n"
    );
}

#[test]
fn kad_searchkey_renders_keyword_results() {
    let mut a = Session::new(Config::new("0.02"), Vec::new());
    let mut b = Session::new(Config::new("0.02"), Vec::new());
    a.kad = Some(Arc::new(
        KadService::start(NodeId([0x71; 16]), "127.0.0.1:0").unwrap(),
    ));
    b.kad = Some(Arc::new(
        KadService::start(NodeId([0x72; 16]), "127.0.0.1:0").unwrap(),
    ));
    let b_addr = b.kad.as_ref().unwrap().local_addr();
    let bootstrap = a.handle(Command::Kad(KadAction::Bootstrap(b_addr.to_string())));
    assert!(bootstrap.contains("bootstrap sent"), "{bootstrap}");
    for _ in 0..100 {
        if a.kad.as_ref().unwrap().status().nodes >= 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(a.kad.as_ref().unwrap().status().nodes >= 1);

    let key = NodeId([0xBB; 16]);
    let keyword = KadKeyword::new([0x42; 16], "keyword.bin", 4096);
    assert!(
        a.kad
            .as_ref()
            .unwrap()
            .publish(key, KadValue::Keyword(keyword))
            .unwrap()
            >= 1
    );
    for _ in 0..100 {
        if b.kad.as_ref().unwrap().status().value_keys >= 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = a.handle(Command::Kad(KadAction::SearchKeyword(key.hex())));
    assert_eq!(
            out,
            "kad: 1 keyword result(s) for bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  keyword.bin size=4096 hash=42424242424242424242424242424242\n"
        );
}

#[test]
fn web_snapshot_marks_network_origin_and_uploads() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let mut download = Download::new([0xAB; 16], 100, vec![]);
    download.name = "kad.bin".into();
    session.downloads.add(download);
    session.download_origins.insert([0xAB; 16], Network::Kad);
    session
        .uploads
        .enqueue(UploadPeer::new([1; 16], "kad-peer", 100).with_file_hash([0xAB; 16]));
    session
        .uploads
        .enqueue(UploadPeer::new([2; 16], "ed2k-peer", 100).with_file_hash([0xCD; 16]));
    session.uploads.grant_next();
    session
        .kad_search_results
        .push(KadKeyword::new([0x42; 16], "keyword.bin", 4096));

    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.downloads[0].network, Network::Kad);
    let kad_upload = snapshot
        .uploads
        .iter()
        .find(|upload| upload.peer_name == "kad-peer")
        .unwrap();
    assert_eq!(kad_upload.network, Network::Kad);
    let ed2k_upload = snapshot
        .uploads
        .iter()
        .find(|upload| upload.peer_name == "ed2k-peer")
        .unwrap();
    assert_eq!(ed2k_upload.network, Network::Ed2k);
    assert_eq!(snapshot.kad_search_results.len(), 1);
    assert_eq!(snapshot.kad_search_results[0].name, "keyword.bin");
    assert_eq!(snapshot.kad_search_results[0].size, 4096);
}

#[test]
fn download_from_kad_result_marks_origin_and_resolves_sources() {
    let a = KadService::start(NodeId([0x71; 16]), "127.0.0.1:0").unwrap();
    let b = KadService::start(NodeId([0x72; 16]), "127.0.0.1:0").unwrap();
    a.bootstrap(b.local_addr()).unwrap();
    for _ in 0..100 {
        if a.status().nodes >= 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let file_hash = [0x42; 16];
    let source = KadSource::new(u32::from_le_bytes([127, 0, 0, 1]), 4672, 4662);
    a.publish(NodeId(file_hash), KadValue::Source(source))
        .unwrap();
    for _ in 0..100 {
        if b.status().value_keys >= 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.kad = Some(Arc::new(a));
    session
        .kad_search_results
        .push(KadKeyword::new(file_hash, "kad.bin", 1000));
    let out = session.handle(Command::Kad(KadAction::Download(0)));
    assert!(out.contains("Added kad.bin"), "{out}");
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.downloads.len(), 1);
    assert_eq!(snapshot.downloads[0].name, "kad.bin");
    assert_eq!(snapshot.downloads[0].network, Network::Kad);
}

#[test]
fn search_errors_are_exposed_in_web_snapshot() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let out = session.handle(Command::Search {
        query: "ubuntu".into(),
    });
    assert!(out.starts_with("search:"), "{out}");
    let snapshot = session.web_snapshot();
    assert!(snapshot.ed2k_search_error.is_some());
    assert!(snapshot.ed2k_search_results.is_empty());

    let out = session.handle(Command::Kad(KadAction::SearchKeyword("bad".into())));
    assert!(out.contains("32 hex"), "{out}");
    let snapshot = session.web_snapshot();
    assert!(snapshot.kad_search_error.is_some());
}

#[test]
fn decodes_base64_kad_ids() {
    let decoded = decode_base64("l2A0/L7jAkaTO4PJ61YZ7g==").unwrap();
    assert_eq!(decoded.len(), 16);
    assert_eq!(decoded[0], 0x97);
    assert!(decode_base64("bad!").is_none());
}

#[test]
fn renders_uploads_queue() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    assert_eq!(session.handle(Command::Uploads), "No uploads right now.\n");
    assert_eq!(session.render_uploads(), "No uploads right now.\n");

    session
        .uploads
        .enqueue(UploadPeer::new([1; 16], "peer-1", 1_000));
    session
        .uploads
        .enqueue(UploadPeer::new([2; 16], "peer-2", 5_000));
    session.uploads.grant_next();
    session.uploads.record_granted(&[1; 16], 250);
    session.credits.record_upload(250);

    let rendered = session.render_uploads();
    assert!(
        rendered.contains(
            "|peer-1            |                                 |      250 B |      0KB/s|"
        ),
        "{rendered}"
    );
    assert!(
        rendered.contains(
            "|peer-2            |                                 |          0 |      0KB/s|"
        ),
        "{rendered}"
    );
    assert_eq!(session.handle(Command::Uploads), rendered);
    assert!(session.render_status().contains("Uploaded:250"));
}

#[test]
fn formats_ip_little_endian() {
    assert_eq!(format_ip(0xC3F5_F4F3_u32.swap_bytes()), "195.245.244.243");
}

#[test]
fn size_to_string_matches_the_oracle() {
    assert_eq!(size_to_string(0), "0");
    assert_eq!(size_to_string(999), "999 B");
    assert_eq!(size_to_string(1024), "1 KB");
    assert_eq!(size_to_string(2047), "1 KB");
    assert_eq!(size_to_string(1024 * 1024), "1 MB");
    assert_eq!(size_to_string(10 * 1024 * 1024), "10 MB");
    assert_eq!(size_to_string(3 * 1024 * 1024 / 2), "1.5 MB");
    assert_eq!(size_to_string(1024 * 1024 * 1024), "1 GB");
}

#[test]
fn files_table_matches_3_51_oracle() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    assert_eq!(
        session.render_files(FilesFilter::default()),
        "No files to download yet.\n"
    );

    let mut download = Download::new([0xAB; 16], 10 * 1024 * 1024, vec![]);
    download.name = "movie.bin".to_string();
    download.receive(0, 5 * 1024 * 1024);
    session.downloads.add(download);

    let rendered = session.render_files(FilesFilter::default());
    assert_eq!(
        rendered,
        concat!(
            "+----------------------------------+----------+------+------------+-----------+\n",
            "| n - File Name                    |      size|    % |    Sources |     Speed |\n",
            "+----------------------------------+----------+------+------------+-----------+\n",
            "| 0 E! movie.bin                   |     10 MB|  50% |      0/0/0 |      0KB/s|\n",
        )
    );
    assert!(
        rendered.lines().all(|line| line.chars().count() == 79),
        "{rendered}"
    );
}

#[test]
fn files_table_truncates_long_names_to_28_chars() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let mut download = Download::new([0xAB; 16], 0, vec![]);
    download.name = "a-very-long-file-name-exceeding.bin".to_string();
    download.receive(0, 0);
    session.downloads.add(download);

    let rendered = session.render_files(FilesFilter::default());
    assert!(
        rendered.contains("| 0 E! a-very-long-file-name-exceed|         0| 100% |"),
        "{rendered}"
    );
    assert!(
        !rendered.contains("a-very-long-file-name-exceeding"),
        "{rendered}"
    );
}

#[test]
fn servers_table_matches_3_51_oracle() {
    let named = ServerMetEntry {
        ip: u32::from_le_bytes([195, 245, 244, 243]),
        port: 4661,
        tags: vec![
            Tag::new(TagId::Id(1), TagValue::String("Razorback 2.0".to_string())),
            Tag::new(TagId::Name("users".to_string()), TagValue::Uint32(1234)),
            Tag::new(TagId::Name("files".to_string()), TagValue::Uint32(5678)),
        ],
    };
    let unnamed = ServerMetEntry {
        ip: u32::from_le_bytes([10, 0, 0, 2]),
        port: 4662,
        tags: Vec::new(),
    };
    let session = Session::new(Config::new("0.02"), vec![named, unnamed]);
    let rendered = session.render_servers(None);
    assert_eq!(
        rendered,
        concat!(
            "+------------------------------------+------------+----------------+----------+\n",
            "| n - Server Name                    | Users      | Files          | Priority |\n",
            "+------------------------------------+------------+----------------+----------+\n",
            "| 0 Razorback 2.0:4661               |       1234 |           5678 | Normal   |\n",
            "| 1 (unnamed):4662                   |          0 |              0 | Normal   |\n",
        )
    );
    assert!(
        rendered.lines().all(|line| line.chars().count() == 79),
        "{rendered}"
    );

    // The limit still applies, and the empty message is unchanged.
    assert_eq!(session.render_servers(Some(1)).lines().count(), 4);
    let empty = Session::new(Config::new("0.02"), Vec::new());
    assert_eq!(
        empty.render_servers(None),
        "No servers loaded (pass --server-met PATH)\n"
    );
}

#[test]
fn uploads_table_matches_3_51_oracle() {
    let rendered = {
        let mut session = Session::new(Config::new("0.02"), Vec::new());
        session
            .uploads
            .enqueue(UploadPeer::new([1; 16], "peer-1", 1_000));
        session
            .uploads
            .enqueue(UploadPeer::new([2; 16], "peer-2", 5_000));
        session.uploads.grant_next();
        session.uploads.record_granted(&[1; 16], 250);
        session.render_uploads()
    };
    assert_eq!(
        rendered,
        concat!(
            "+------------------+---------------------------------+------------+-----------+\n",
            "| User name        | File Name                       |   uploaded |     Speed |\n",
            "+------------------+---------------------------------+------------+-----------+\n",
            "|peer-1            |                                 |      250 B |      0KB/s|\n",
            "|peer-2            |                                 |          0 |      0KB/s|\n",
        )
    );
    assert!(
        rendered.lines().all(|line| line.chars().count() == 79),
        "{rendered}"
    );
}

#[test]
fn connect_and_search_against_mock_server() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();

        let _login = Packet::read(&mut stream).unwrap();
        let payload = 0x1122_3344u32.to_le_bytes().to_vec();
        Packet::new(ServerCommand::IDChange as u8, payload)
            .write(&mut stream)
            .unwrap();

        let search = Packet::read(&mut stream).unwrap();
        assert_eq!(search.command, ServerCommand::SearchRequest as u8);

        let mut payload = 1u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0xEE; 16]);
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&0u16.to_le_bytes());
        payload.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(TagId::Id(1), TagValue::String("found.bin".into()))
            .write(&mut payload)
            .unwrap();
        Tag::new(TagId::Id(2), TagValue::Uint32(500))
            .write(&mut payload)
            .unwrap();
        Packet::new(ServerCommand::SearchResult as u8, payload)
            .write(&mut stream)
            .unwrap();
        // Dropping the stream closes it; the client stops on EOF.
    });

    let entry = ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: address.port(),
        tags: Vec::new(),
    };
    let mut session = Session::new(Config::new("0.02"), vec![entry]);

    let message = session.connect_to(0).unwrap();
    assert!(message.contains("Connected"));

    let results = session.search("found").unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].name(), Some("found.bin"));
    assert_eq!(results[0].size(), Some(500));
    assert_eq!(session.last_search_results().len(), 1);

    server.join().unwrap();
}

#[test]
fn search_falls_back_to_global_udp_when_local_is_unavailable() {
    let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let udp_addr = server.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let mut buffer = [0u8; 2048];
        let (length, sender) = server.recv_from(&mut buffer).unwrap();
        assert_eq!(
            &buffer[..length],
            lphant_ed2k::GlobalSearchRequest::new("zital")
                .to_udp_bytes()
                .as_slice()
        );
        let mut datagram = vec![0xE3, 0x99];
        datagram.extend_from_slice(&[0x55; 16]);
        datagram.extend_from_slice(&0u32.to_le_bytes());
        datagram.extend_from_slice(&0u16.to_le_bytes());
        datagram.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(TagId::Id(1), TagValue::String("zital-global.bin".into()))
            .write(&mut datagram)
            .unwrap();
        Tag::new(TagId::Id(2), TagValue::Uint32(1_234))
            .write(&mut datagram)
            .unwrap();
        server.send_to(&datagram, sender).unwrap();
    });
    let entry = ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: udp_addr.port() - 4,
        tags: Vec::new(),
    };
    let mut session = Session::new(Config::new("0.02"), vec![entry]);
    let results = session.search("zital").unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].hash, [0x55; 16]);
    assert_eq!(results[0].name(), Some("zital-global.bin"));
    assert_eq!(results[0].size(), Some(1_234));
    assert_eq!(session.last_search_results().len(), 1);
    handle.join().unwrap();
}

#[test]
fn server_list_merges_deduplicates_and_persists() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mock_ip = u32::from_le_bytes([127, 0, 0, 1]);

    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _login = Packet::read(&mut stream).unwrap();
        let payload = 0x1122_3344u32.to_le_bytes().to_vec();
        Packet::new(ServerCommand::IDChange as u8, payload)
            .write(&mut stream)
            .unwrap();

        let request = Packet::read(&mut stream).unwrap();
        assert_eq!(request.command, ServerCommand::GetServerList as u8);
        assert_eq!(request.command, 0x14);
        assert!(request.payload.is_empty());

        // Existing server, a new one, a duplicate of it and another.
        let mut payload = vec![4u8];
        for (ip, port) in [
            (mock_ip, address.port()),
            (u32::from_le_bytes([10, 0, 0, 2]), 4661),
            (u32::from_le_bytes([10, 0, 0, 2]), 4661),
            (u32::from_le_bytes([10, 0, 0, 3]), 4662),
        ] {
            payload.extend_from_slice(&ip.to_le_bytes());
            payload.extend_from_slice(&port.to_le_bytes());
        }
        Packet::new(ServerCommand::ServerList as u8, payload)
            .write(&mut stream)
            .unwrap();
    });

    let dir = unique_path("server-list");
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.xml");
    Config::new("0.02").write_file(&config_path).unwrap();
    let path = dir.join("server.met");
    let existing = ServerMetEntry {
        ip: mock_ip,
        port: address.port(),
        tags: vec![Tag::new(
            TagId::Id(1),
            TagValue::String("MockServer".to_string()),
        )],
    };
    std::fs::write(&path, serialize_server_met(std::slice::from_ref(&existing))).unwrap();

    let mut session = Session::load(Some(&config_path), Some(&path));
    assert_eq!(session.servers, vec![existing]);
    session.connect_to(0).unwrap();

    assert_eq!(session.refresh_server_list().unwrap(), 2);
    assert_eq!(session.servers.len(), 3);
    assert_eq!(session.servers[0].name(), Some("MockServer"));
    assert!(session
        .servers
        .iter()
        .any(|server| { server.ip == u32::from_le_bytes([10, 0, 0, 2]) && server.port == 4661 }));
    assert!(session
        .servers
        .iter()
        .any(|server| { server.ip == u32::from_le_bytes([10, 0, 0, 3]) && server.port == 4662 }));
    assert_eq!(session.server_priorities.len(), 3);

    // Persisted to server.met and readable back.
    let persisted = parse_server_met(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(persisted, session.servers);

    // Merging the same list again adds nothing.
    let again = vec![
        ServerListEntry {
            ip: u32::from_le_bytes([10, 0, 0, 2]),
            port: 4661,
        },
        ServerListEntry {
            ip: mock_ip,
            port: address.port(),
        },
    ];
    assert_eq!(session.merge_server_list(&again), 0);
    assert_eq!(session.servers.len(), 3);

    server.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);

    // Without a connection the refresh fails cleanly.
    let mut offline = Session::new(Config::new("0.02"), Vec::new());
    assert!(offline
        .refresh_server_list()
        .unwrap_err()
        .contains("not connected"));
}

#[test]
fn callback_against_mock_direct_server_reports_address() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);
        let mut id = 0x7F00_0001u32.to_le_bytes().to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, id)
            .write(&mut stream)
            .unwrap();

        let request = Packet::read(&mut stream).unwrap();
        assert_eq!(request.command, ServerCommand::CallBackRequest as u8);
        assert_eq!(request.payload, 0x00AB_CDEFu32.to_le_bytes());
        let response = CallbackResponse {
            ip: u32::from_le_bytes([127, 0, 0, 9]),
            port: 5000,
        };
        response.to_packet().write(&mut stream).unwrap();
        thread::sleep(Duration::from_millis(100));
    });
    let entry = ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: address.port(),
        tags: Vec::new(),
    };
    let mut session = Session::new(Config::new("0.02"), vec![entry]);
    session.connect_to(0).unwrap();

    let output = session.handle(Command::Callback {
        client_id: 0x00AB_CDEF,
    });
    assert!(output.contains("127.0.0.9:5000"), "{output}");
    assert!(output.contains("0x00abcdef"), "{output}");
    assert_eq!(session.callback_error, None);
    server.join().unwrap();
}

#[test]
fn callback_rejects_malformed_response_and_missing_server() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);
        let mut id = 0x7F00_0001u32.to_le_bytes().to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, id)
            .write(&mut stream)
            .unwrap();
        let request = Packet::read(&mut stream).unwrap();
        assert_eq!(request.command, ServerCommand::CallBackRequest as u8);
        Packet::new(
            ServerCommand::CallBackRequested as u8,
            vec![127, 0, 0, 9, 0],
        )
        .write(&mut stream)
        .unwrap();
        thread::sleep(Duration::from_millis(100));
    });
    let entry = ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: address.port(),
        tags: Vec::new(),
    };
    let mut session = Session::new(Config::new("0.02"), vec![entry]);
    session.connect_to(0).unwrap();
    let output = session.handle(Command::Callback { client_id: 42 });
    assert!(output.starts_with("callback:"), "{output}");
    assert!(output.contains("6 bytes"), "{output}");
    assert!(session.callback_error.is_some());
    server.join().unwrap();

    let mut offline = Session::new(Config::new("0.02"), Vec::new());
    let output = offline.handle(Command::Callback { client_id: 42 });
    assert_eq!(output, "callback: not connected\n");
    assert_eq!(offline.callback_error.as_deref(), Some("not connected"));
}

#[test]
fn callback_via_background_ed2k_service() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);
        let mut id = 0x7F00_0001u32.to_le_bytes().to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, id)
            .write(&mut stream)
            .unwrap();
        let request = Packet::read(&mut stream).unwrap();
        assert_eq!(request.command, ServerCommand::CallBackRequest as u8);
        assert_eq!(request.payload, 0x0000_002Au32.to_le_bytes());
        CallbackResponse {
            ip: u32::from_le_bytes([127, 0, 0, 10]),
            port: 4662,
        }
        .to_packet()
        .write(&mut stream)
        .unwrap();
        thread::sleep(Duration::from_millis(150));
    });
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.config.set("TCPPort", "ushort", Value::UShort(0));
    session.start_services(&ServiceConfig {
        ed2k_server: Some(address),
        ..ServiceConfig::default()
    });
    let service = session.ed2k.as_ref().expect("ed2k service");
    for _ in 0..250 {
        if service.status().client_id.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(service.status().connected);
    let output = session.handle(Command::Callback { client_id: 42 });
    assert!(output.contains("127.0.0.10:4662"), "{output}");
    assert_eq!(session.callback_error, None);
    drop(session);
    server.join().unwrap();
}

#[test]
fn load_servers_replaces_list_and_persists() {
    let dir = unique_path("load-servers");
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.xml");
    Config::new("0.02").write_file(&config_path).unwrap();
    let persisted_path = dir.join("server.met");
    std::fs::write(&persisted_path, serialize_server_met(&[])).unwrap();
    let input_path = dir.join("new-server.met");
    let entries = vec![
        ServerMetEntry {
            ip: u32::from_le_bytes([10, 0, 0, 2]),
            port: 4661,
            tags: vec![Tag::new(
                TagId::Id(1),
                TagValue::String("Loaded".to_string()),
            )],
        },
        ServerMetEntry {
            ip: u32::from_le_bytes([10, 0, 0, 3]),
            port: 4662,
            tags: Vec::new(),
        },
    ];
    std::fs::write(&input_path, serialize_server_met(&entries)).unwrap();

    let mut session = Session::load(Some(&config_path), Some(&persisted_path));
    session.server_priorities = vec![2, 0];
    let output = session.handle(Command::LoadServers {
        target: input_path.display().to_string(),
        cleanup: false,
    });
    assert_eq!(output, "servers loaded: 2 server(s)\n");
    assert_eq!(session.servers, entries);
    assert_eq!(session.server_priorities, vec![1, 1]);
    let persisted = parse_server_met(&std::fs::read(&persisted_path).unwrap()).unwrap();
    assert_eq!(persisted, entries);

    // A malformed file leaves the current list untouched.
    let bad_path = dir.join("bad.met");
    std::fs::write(&bad_path, b"not a server.met").unwrap();
    let output = session.load_servers_from_path(&bad_path.display().to_string(), false);
    assert!(output.starts_with("servers load: "), "{output}");
    assert_eq!(session.servers, entries);

    // Import removes the temporary upload after reading it.
    let upload_path = dir.join("upload.met");
    let single = vec![entries[0].clone()];
    std::fs::write(&upload_path, serialize_server_met(&single)).unwrap();
    let output = session.load_servers_from_path(&upload_path.display().to_string(), true);
    assert_eq!(output, "servers loaded: 1 server(s)\n");
    assert_eq!(session.servers, single);
    assert!(!upload_path.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn download_from_mock_peer() {
    let data: Vec<u8> = (0..10_000).map(|i| (i * 13 + 3) as u8).collect();
    let hash = md4(&data);

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let peer_data = data.clone();
    let peer = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        accept_download_peer(&mut stream, hash);

        loop {
            let request = match Packet::read(&mut stream) {
                Ok(packet) => packet,
                Err(_) => break,
            };
            if request.command != ClientCommand::RequestParts as u8 {
                continue;
            }
            let request = BlockRequest::parse(&request.payload).unwrap();
            for (start, end) in request.blocks {
                let mut cursor = start;
                while cursor < end {
                    let next = (cursor + 4096).min(end);
                    SendingPart {
                        file_hash: hash,
                        start: cursor,
                        end: next,
                        data: peer_data[cursor as usize..next as usize].to_vec(),
                    }
                    .to_packet()
                    .write(&mut stream)
                    .unwrap();
                    cursor = next;
                }
            }
        }
    });

    let item = SearchResultItem {
        hash,
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: address.port(),
        tags: vec![
            Tag::new(TagId::Id(1), TagValue::String("file.bin".into())),
            Tag::new(TagId::Id(2), TagValue::Uint32(data.len() as u32)),
        ],
    };

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let dir = unique_path("direct-download");
    std::fs::create_dir_all(&dir).unwrap();
    session.download_dir = Some(dir.clone());
    session.set_search_results(vec![item]);

    let message = session.download(0).unwrap();
    assert!(message.contains("complete: true"));
    assert_eq!(session.downloads.len(), 1);
    assert!(session.downloads.get(0).unwrap().is_complete());
    assert_eq!(session.downloads.get(0).unwrap().name, "file.bin");
    assert_eq!(std::fs::read(dir.join("file.bin")).unwrap(), data);
    assert!(!dir.join(".tmp/001.part").exists());
    assert!(!dir.join(".tmp/001.part.met").exists());
    assert_eq!(
        session.completed_paths.get(&hash),
        Some(&dir.join("file.bin"))
    );
    assert!(!dir.join("002.part").exists());
    assert!(!dir.join("002.part.met").exists());

    peer.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn direct_download_reuses_queued_hash_without_duplicating() {
    let data: Vec<u8> = (0..10_000).map(|i| (i * 23 + 7) as u8).collect();
    let hash = md4(&data);
    let (peer_addr, peer) = spawn_mock_peer(data.clone(), hash);
    let item = SearchResultItem {
        hash,
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: peer_addr.port(),
        tags: vec![
            Tag::new(TagId::Id(1), TagValue::String("new.bin".into())),
            Tag::new(TagId::Id(2), TagValue::Uint32(data.len() as u32)),
        ],
    };
    let dir = unique_path("direct-reuse");
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    let mut existing = Download::new(hash, data.len() as u64, Vec::new());
    existing.name = "reused.bin".into();
    session.downloads.add(existing);
    session.set_search_results(vec![item]);

    let message = session.download(0).unwrap();
    assert!(message.contains("complete: true"), "{message}");
    assert_eq!(session.downloads.len(), 1);
    let queued = session.downloads.get(0).unwrap();
    assert_eq!(queued.name, "reused.bin");
    assert!(queued.is_complete());
    assert_eq!(std::fs::read(dir.join("reused.bin")).unwrap(), data);

    peer.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn search_download_queries_server_sources_immediately() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let requested = Arc::new(AtomicBool::new(false));
    let server_requested = Arc::clone(&requested);
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _login = Packet::read(&mut stream).unwrap();
        let mut payload = 0x7F00_0001u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, payload)
            .write(&mut stream)
            .unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let request = Packet::read(&mut stream).unwrap();
        assert_eq!(request.command, ServerCommand::GetSourcesObfu as u8);
        server_requested.store(true, Ordering::Relaxed);
        let mut reply = request.payload.clone();
        reply.push(1);
        reply.extend_from_slice(&u32::from_le_bytes([127, 0, 0, 1]).to_le_bytes());
        reply.extend_from_slice(&2u16.to_le_bytes());
        Packet::new(ServerCommand::FoundSources as u8, reply)
            .write(&mut stream)
            .unwrap();
        thread::sleep(Duration::from_millis(50));
    });

    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    let mut session = Session::new(config, Vec::new());
    session.start_services(&ServiceConfig {
        ed2k_server: Some(address),
        ..ServiceConfig::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while !session
        .ed2k
        .as_ref()
        .is_some_and(|service| service.status().connected)
    {
        assert!(
            Instant::now() < deadline,
            "mock server connection timed out"
        );
        thread::sleep(Duration::from_millis(10));
    }
    let item = SearchResultItem {
        hash: [0xEE; 16],
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: 1,
        tags: vec![
            Tag::new(
                TagId::Id(FileTag::Name as u8),
                TagValue::String("movie.mkv".into()),
            ),
            Tag::new(
                TagId::Id(FileTag::Size as u8),
                TagValue::Uint32(100_000_000),
            ),
        ],
    };
    session.set_search_results(vec![item]);
    let message = session.download(0).unwrap();
    assert!(message.contains("with 2 source(s)"), "{message}");
    assert!(requested.load(Ordering::Relaxed));

    drop(session);
    server.join().unwrap();
}

#[test]
fn direct_download_falls_back_to_found_source() {
    let data: Vec<u8> = (0..10_000).map(|i| (i * 17 + 9) as u8).collect();
    let hash = md4(&data);
    let (peer_addr, peer) = spawn_mock_peer(data.clone(), hash);
    let (server_addr, server) = spawn_source_server(peer_addr, hash, Duration::from_millis(50));

    let dead_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_addr = dead_listener.local_addr().unwrap();
    drop(dead_listener);

    let item = SearchResultItem {
        hash,
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: dead_addr.port(),
        tags: vec![
            Tag::new(TagId::Id(1), TagValue::String("fallback.bin".into())),
            Tag::new(TagId::Id(2), TagValue::Uint32(data.len() as u32)),
        ],
    };
    let server_entry = ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: server_addr.port(),
        tags: Vec::new(),
    };
    let dir = unique_path("direct-fallback");
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::new(Config::new("0.02"), vec![server_entry]);
    session.download_dir = Some(dir.clone());
    session.connect_to(0).unwrap();
    session.set_search_results(vec![item]);

    let message = session.download(0).unwrap();
    assert!(message.contains("complete: true"), "{message}");
    assert!(message.contains(&peer_addr.to_string()), "{message}");
    assert_eq!(session.downloads.len(), 1);
    assert_eq!(std::fs::read(dir.join("fallback.bin")).unwrap(), data);
    assert!(!dir.join(".tmp/001.part").exists());
    assert!(!dir.join(".tmp/001.part.met").exists());
    assert!(!dir.join("002.part").exists());

    drop(session);
    peer.join().unwrap();
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn direct_download_tries_next_source_after_queued_peer() {
    let data: Vec<u8> = (0..10_000).map(|i| (i * 19 + 5) as u8).collect();
    let hash = md4(&data);
    let (peer_addr, peer) = spawn_mock_peer(data.clone(), hash);
    let (queued_addr, queued) = spawn_queued_peer(hash, 7);
    let (server_addr, server) = spawn_source_server(peer_addr, hash, Duration::from_millis(50));

    let item = SearchResultItem {
        hash,
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: queued_addr.port(),
        tags: vec![
            Tag::new(TagId::Id(1), TagValue::String("queued.bin".into())),
            Tag::new(TagId::Id(2), TagValue::Uint32(data.len() as u32)),
        ],
    };
    let server_entry = ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: server_addr.port(),
        tags: Vec::new(),
    };
    let dir = unique_path("direct-queued");
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::new(Config::new("0.02"), vec![server_entry]);
    session.download_dir = Some(dir.clone());
    session.connect_to(0).unwrap();
    session.set_search_results(vec![item]);

    let message = session.download(0).unwrap();
    assert!(message.contains("complete: true"), "{message}");
    assert!(message.contains(&peer_addr.to_string()), "{message}");
    assert_eq!(std::fs::read(dir.join("queued.bin")).unwrap(), data);
    assert!(!dir.join(".tmp/001.part").exists());
    assert!(!dir.join(".tmp/001.part.met").exists());

    drop(session);
    queued.join().unwrap();
    peer.join().unwrap();
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn direct_download_reports_queued_peer_without_alternatives() {
    let data: Vec<u8> = (0..1000).map(|i| (i * 11 + 3) as u8).collect();
    let hash = md4(&data);
    let (queued_addr, queued) = spawn_queued_peer(hash, 42);
    let item = SearchResultItem {
        hash,
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: queued_addr.port(),
        tags: vec![
            Tag::new(TagId::Id(1), TagValue::String("only-queued.bin".into())),
            Tag::new(TagId::Id(2), TagValue::Uint32(data.len() as u32)),
        ],
    };
    let dir = unique_path("direct-queued-only");
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.set_search_results(vec![item]);

    let error = session.download(0).unwrap_err();
    assert!(error.contains("peer queued at position 42"), "{error}");
    assert!(session.downloads.is_empty());
    assert!(!dir.join(".tmp/001.part").exists());
    assert!(!dir.join(".tmp/001.part.met").exists());

    queued.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

fn match_search_item(name: &str, size: u32, hash: [u8; 16]) -> SearchResultItem {
    SearchResultItem {
        hash,
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: 5000,
        tags: vec![
            Tag::new(
                TagId::Id(FileTag::Name as u8),
                TagValue::String(name.to_string()),
            ),
            Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(size)),
        ],
    }
}

fn multifile_torrent_bytes(name: &str, total: u64) -> Vec<u8> {
    use lphant_bittorrent::bencode::{self, Value};
    use std::collections::BTreeMap;
    let half = total / 2;
    let pieces = lphant_bittorrent::sha1::sha1(&vec![0u8; total as usize]);
    let mut info = BTreeMap::new();
    info.insert("name".into(), Value::text(name));
    info.insert("piece length".into(), Value::int(total as i64));
    info.insert("pieces".into(), Value::bytes(pieces));
    let file = |path: &str, length: u64| {
        let mut entry = BTreeMap::new();
        entry.insert("length".into(), Value::int(length as i64));
        entry.insert("path".into(), Value::list(vec![Value::text(path)]));
        Value::dict(entry)
    };
    info.insert(
        "files".into(),
        Value::list(vec![file("part1.bin", half), file("part2.bin", half)]),
    );
    let mut root = BTreeMap::new();
    root.insert("info".into(), Value::dict(info));
    bencode::encode(&Value::dict(root))
}

#[test]
fn torrent_match_candidates_require_exact_size_and_normalized_names() {
    let data = vec![0u8; 1024];
    let bytes = hybrid_torrent_bytes("Ubuntu 26.04 Desktop amd64.iso", &data, 256, None);
    let torrent = TorrentInfo::parse(&bytes).unwrap();
    let edk = vec![
        match_search_item("ubuntu-26.04-desktop-amd64.iso", 1024, [0x11; 16]),
        match_search_item("ubuntu-26.04-desktop-amd64.iso", 1025, [0x12; 16]),
        match_search_item("unrelated.iso", 1024, [0x13; 16]),
    ];
    let kad = vec![
        KadKeyword::new([0x11; 16], "Ubuntu.26.04.Desktop.amd64.iso", 1024),
        KadKeyword::new([0x14; 16], "Ubuntu 26.04 Desktop iso", 1024),
        KadKeyword::new([0x15; 16], "Ubuntu 26.04 Desktop amd64 iso", 1023),
    ];
    let candidates = candidates_for_torrent(7, &torrent, &edk, &kad);
    assert_eq!(candidates.len(), 2, "{candidates:?}");
    let high = candidates
        .iter()
        .find(|candidate| candidate.hash == "11".repeat(16))
        .unwrap();
    assert_eq!(high.source, "eDonkey");
    assert_eq!(high.confidence, MatchConfidence::High);
    assert_eq!(high.torrent_id, Some(7));
    assert_eq!(
        high.ed2k_link.as_deref(),
        Some(
            format!(
                "ed2k://|file|ubuntu-26.04-desktop-amd64.iso|1024|{}|/",
                "11".repeat(16).to_uppercase()
            )
            .as_str()
        )
    );
    let medium = candidates
        .iter()
        .find(|candidate| candidate.hash == "14".repeat(16))
        .unwrap();
    assert_eq!(medium.source, "Kad");
    assert_eq!(medium.confidence, MatchConfidence::Medium);
    assert!(candidates.iter().all(|candidate| candidate.attachable));
}

#[test]
fn match_search_result_lists_managed_and_local_single_file_torrents() {
    let dir = unique_path("match-managed-local");
    std::fs::create_dir_all(&dir).unwrap();
    let managed_data: Vec<u8> = (0..2048).map(|index| (index * 13 + 1) as u8).collect();
    let local_data: Vec<u8> = (0..2048).map(|index| (index * 17 + 3) as u8).collect();
    let managed_bytes = hybrid_torrent_bytes("Match.Movie.2024.mkv", &managed_data, 512, None);
    let unmatched_bytes = hybrid_torrent_bytes("Other.File.mkv", &managed_data, 512, None);
    let local_bytes = hybrid_torrent_bytes("match movie 2024 mkv", &local_data, 512, None);
    let local_path = dir.join("match-local.torrent");
    std::fs::write(&local_path, &local_bytes).unwrap();

    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        ..BtConfig::default()
    })
    .unwrap();
    let managed_id = bt.add_torrent_file(managed_bytes).unwrap();
    let _ = bt.add_torrent_file(unmatched_bytes).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && bt.torrent_bytes(managed_id).is_none() {
        thread::sleep(Duration::from_millis(10));
    }
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.bittorrent = Some(Arc::new(bt));
    session.set_search_results(vec![match_search_item(
        "match-movie-2024.mkv",
        2048,
        md4(&managed_data),
    )]);

    let output = session.handle(Command::MatchTorrent(MatchRequest::Result {
        engine: MatchEngine::Ed2k,
        index: 0,
        torrent_file: Some(local_path.to_string_lossy().into_owned()),
    }));
    assert!(output.contains("2 candidate(s)"), "{output}");
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.match_candidates.len(), 2);
    assert_eq!(snapshot.match_query, "match-movie-2024.mkv");
    let managed = snapshot
        .match_candidates
        .iter()
        .find(|candidate| candidate.source == "Torrent")
        .unwrap();
    assert_eq!(managed.torrent_id, Some(managed_id));
    assert_eq!(managed.confidence, "High");
    assert!(managed.attachable);
    let local = snapshot
        .match_candidates
        .iter()
        .find(|candidate| candidate.source == "Torrent file")
        .unwrap();
    assert_eq!(local.torrent_id, None);
    assert_eq!(local.confidence, "High");
    assert!(local.attachable);
    let expected_ed2k_hash = hex(&md4(&managed_data)).to_uppercase();
    assert!(local
        .ed2k_link
        .as_deref()
        .unwrap()
        .contains(&format!("|2048|{expected_ed2k_hash}|/")));

    let wrong_torrent = session.handle(Command::MatchAttach {
        torrent_id: Some(managed_id + 99),
        index: 0,
    });
    assert!(wrong_torrent.contains("targets torrent"), "{wrong_torrent}");
    let invalid = session.handle(Command::MatchAttach {
        torrent_id: None,
        index: 99,
    });
    assert!(invalid.contains("invalid candidate index"), "{invalid}");

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn match_multifile_local_torrent_is_shown_but_not_attachable() {
    let dir = unique_path("match-multifile");
    std::fs::create_dir_all(&dir).unwrap();
    let local_path = dir.join("multi.torrent");
    std::fs::write(&local_path, multifile_torrent_bytes("Bundle.2024", 2048)).unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.set_search_results(vec![match_search_item("bundle 2024", 2048, [0x22; 16])]);
    let output = session.handle(Command::MatchTorrent(MatchRequest::Result {
        engine: MatchEngine::Ed2k,
        index: 0,
        torrent_file: Some(local_path.to_string_lossy().into_owned()),
    }));
    assert!(output.contains("1 candidate(s)"), "{output}");
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.match_candidates.len(), 1);
    assert!(!snapshot.match_candidates[0].attachable);
    assert!(snapshot.match_candidates[0]
        .note
        .as_deref()
        .unwrap()
        .contains("multi-file"));
    let attach = session.handle(Command::MatchAttach {
        torrent_id: None,
        index: 0,
    });
    assert!(attach.contains("not attachable"), "{attach}");
    let _ = std::fs::remove_dir_all(dir);
}

fn spawn_auto_match_ed2k_server(
    name: String,
    size: u32,
    hash: [u8; 16],
) -> (SocketAddr, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);
        let mut ident = vec![0u8; 30];
        ident.extend_from_slice(&10u16.to_le_bytes());
        ident.extend_from_slice(b"AutoMatch");
        ident.extend_from_slice(&0u32.to_le_bytes());
        ident.extend_from_slice(&0u16.to_le_bytes());
        Packet::new(ServerCommand::ServerIdent as u8, ident)
            .write(&mut stream)
            .unwrap();
        let mut id = 0x7F00_0002u32.to_le_bytes().to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, id)
            .write(&mut stream)
            .unwrap();
        loop {
            let packet = match Packet::read(&mut stream) {
                Ok(packet) => packet,
                Err(_) => break,
            };
            if packet.command == ServerCommand::SearchRequest as u8 {
                let mut result = 1u32.to_le_bytes().to_vec();
                result.extend_from_slice(&hash);
                result.extend_from_slice(&u32::from_le_bytes([127, 0, 0, 1]).to_le_bytes());
                result.extend_from_slice(&5000u16.to_le_bytes());
                result.extend_from_slice(&2u32.to_le_bytes());
                Tag::new(TagId::Id(1), TagValue::String(name.clone()))
                    .write(&mut result)
                    .unwrap();
                Tag::new(TagId::Id(2), TagValue::Uint32(size))
                    .write(&mut result)
                    .unwrap();
                Packet::new(ServerCommand::SearchResult as u8, result)
                    .write(&mut stream)
                    .unwrap();
                Packet::new(
                    ServerCommand::SearchResult as u8,
                    0u32.to_le_bytes().to_vec(),
                )
                .write(&mut stream)
                .unwrap();
            }
        }
    });
    (addr, handle)
}

#[test]
fn auto_cross_match_uses_search_results_and_attaches_by_torrent() {
    let dir = unique_path("auto-match-local");
    std::fs::create_dir_all(&dir).unwrap();
    let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 17 + 9) as u8).collect();
    let name = "Auto.Match.2024.bin";
    let hash = md4(&data);
    let bytes = hybrid_torrent_bytes(name, &data, 16 * 1024, None);
    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        ..BtConfig::default()
    })
    .unwrap();
    let torrent_id = bt.add_torrent_file(bytes).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && bt.torrent_bytes(torrent_id).is_none() {
        thread::sleep(Duration::from_millis(10));
    }
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.bittorrent = Some(Arc::new(bt));
    session.start_web(0, None).unwrap();
    session.set_search_results(vec![match_search_item(name, data.len() as u32, md4(&data))]);
    session.tick();
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.auto_matches.len(), 1);
    assert_eq!(snapshot.auto_matches[0].torrent_id, torrent_id);
    assert_eq!(snapshot.auto_matches[0].status, "done");
    assert_eq!(snapshot.auto_matches[0].candidates.len(), 1);
    assert_eq!(snapshot.auto_matches[0].candidates[0].confidence, "High");
    assert_eq!(snapshot.auto_matches[0].candidates[0].name, name);

    let attached = session.handle(Command::MatchAttach {
        torrent_id: Some(torrent_id),
        index: 0,
    });
    assert!(attached.contains("attached"), "{attached}");
    assert!(session.hybrids.contains_key(&hash));
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn auto_cross_match_queries_ed2k_service_automatically() {
    let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 19 + 3) as u8).collect();
    let name = "auto.service.match.bin";
    let hash = md4(&data);
    let (server_addr, server) =
        spawn_auto_match_ed2k_server(name.to_string(), data.len() as u32, hash);
    let dir = unique_path("auto-match-service");
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.start_services(&ServiceConfig {
        bt_port: Some(0),
        bt_dir: Some(dir.clone()),
        ed2k_server: Some(server_addr),
        ..ServiceConfig::default()
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline
        && !session
            .ed2k
            .as_ref()
            .is_some_and(|service| service.status().connected)
    {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        session
            .ed2k
            .as_ref()
            .is_some_and(|service| service.status().connected),
        "ed2k service did not connect"
    );
    let bt = session.bittorrent.as_ref().unwrap().clone();
    let bytes = hybrid_torrent_bytes(name, &data, 16 * 1024, None);
    let torrent_id = bt.add_torrent_file(bytes).unwrap();
    session.start_web(0, None).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        session.tick();
        if let Some(row) = session
            .web_snapshot()
            .auto_matches
            .into_iter()
            .find(|row| row.torrent_id == torrent_id)
        {
            if row.status == "done" && !row.candidates.is_empty() {
                assert_eq!(row.candidates[0].name, name);
                assert_eq!(row.candidates[0].size, data.len() as u64);
                assert_eq!(row.candidates[0].confidence, "High");
                break;
            }
        }
        assert!(
            Instant::now() < deadline,
            "automatic match did not complete: {:?}",
            session.web_snapshot().auto_matches
        );
        thread::sleep(Duration::from_millis(20));
    }
    drop(session);
    let _ = server.join();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn auto_cross_match_skips_multifile_torrents() {
    let dir = unique_path("auto-match-multifile");
    std::fs::create_dir_all(&dir).unwrap();
    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        ..BtConfig::default()
    })
    .unwrap();
    let torrent_id = bt
        .add_torrent_file(multifile_torrent_bytes("Bundle.2024", 2048))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && bt.torrent_bytes(torrent_id).is_none() {
        thread::sleep(Duration::from_millis(10));
    }
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.bittorrent = Some(Arc::new(bt));
    session.start_web(0, None).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        session.tick();
        if let Some(row) = session
            .web_snapshot()
            .auto_matches
            .into_iter()
            .find(|row| row.torrent_id == torrent_id)
        {
            assert_eq!(row.status, "skipped");
            assert!(row.candidates.is_empty());
            assert!(row
                .error
                .as_deref()
                .is_some_and(|message| message.contains("single-file")));
            break;
        }
        assert!(Instant::now() < deadline, "no auto match entry created");
        thread::sleep(Duration::from_millis(10));
    }
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bt_uploaded_totals_survive_restarts_and_resets() {
    let mut entry = BtUploadedTotal::default();
    assert!(update_bt_uploaded_entry(&mut entry, 100));
    assert_eq!(entry.cumulative, 100);
    assert_eq!(entry.last_raw, 100);
    assert!(!update_bt_uploaded_entry(&mut entry, 100));
    assert!(update_bt_uploaded_entry(&mut entry, 150));
    assert_eq!(entry.cumulative, 150);
    // Simulated restart where librqbit restarts its raw counter at zero.
    assert!(update_bt_uploaded_entry(&mut entry, 20));
    assert_eq!(entry.cumulative, 170);
    assert_eq!(entry.last_raw, 20);
    assert!(update_bt_uploaded_entry(&mut entry, 30));
    assert_eq!(entry.cumulative, 180);
    assert_eq!(entry.last_raw, 30);

    let dir = unique_path("bt-uploaded-stats");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("uploaded.stats");
    let mut totals = HashMap::new();
    totals.insert("abc123".to_string(), entry);
    save_bt_uploaded_stats(&path, &totals).unwrap();
    let loaded = load_bt_uploaded_stats(&path);
    assert_eq!(
        loaded.get("abc123").map(|entry| entry.cumulative),
        Some(180)
    );
    assert_eq!(loaded.get("abc123").map(|entry| entry.last_raw), Some(30));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shared_snapshot_includes_matching_bittorrent_uploaded_bytes() {
    let dir = unique_path("shared-bt-uploaded");
    std::fs::create_dir_all(&dir).unwrap();
    let data: Vec<u8> = (0..16 * 1024).map(|index| (index * 11 + 3) as u8).collect();
    let bytes = hybrid_torrent_bytes("shared-file.bin", &data, 4096, None);
    let info = TorrentInfo::parse(&bytes).unwrap();
    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        ..BtConfig::default()
    })
    .unwrap();
    let torrent_id = bt.add_torrent_file(bytes).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && bt.torrent_bytes(torrent_id).is_none() {
        thread::sleep(Duration::from_millis(10));
    }
    let hash = md4(&data);
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.bittorrent = Some(Arc::new(bt));
    session.bt_uploaded_totals.insert(
        hex(&info.info_hash),
        BtUploadedTotal {
            cumulative: 12_345,
            last_raw: 12_345,
        },
    );
    let mut download = Download::new(hash, data.len() as u64, vec![]);
    download.name = "shared-file.bin".into();
    download.receive(0, data.len() as u64);
    session.downloads.add(download);

    let rows = session.shared_snapshot_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].uploaded, 12_345);
    assert_eq!(rows[0].bt_uploaded, 12_345);
    assert_eq!(rows[0].edk_uploaded, 0);
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn multifile_torrent_files_match_shared_files_by_name_and_size() {
    let total = 2048u64;
    let bytes = hybrid_torrent_bytes("Bundle.2024", &vec![0u8; total as usize], total, None);
    let single = TorrentInfo::parse(&bytes).unwrap();
    assert!(bt_info_matches_shared_file(&single, "Bundle.2024", total));
    assert!(!bt_info_matches_shared_file(
        &single,
        "Bundle.2024",
        total + 1
    ));

    let multi_bytes = multifile_torrent_bytes("Bundle.2024", total);
    let multi = TorrentInfo::parse(&multi_bytes).unwrap();
    assert!(bt_info_matches_shared_file(&multi, "part1.bin", total / 2));
    assert!(bt_info_matches_shared_file(&multi, "part2.bin", total / 2));
    assert!(!bt_info_matches_shared_file(&multi, "part1.bin", total));
}

#[test]
fn match_attach_local_torrent_starts_hybrid_download() {
    let dir = unique_path("match-attach-local");
    std::fs::create_dir_all(&dir).unwrap();
    let data = vec![0x5Au8; 4096];
    let name = "matched.local.bin";
    let bytes = hybrid_torrent_bytes(name, &data, 1024, None);
    let local_path = dir.join("matched.torrent");
    std::fs::write(&local_path, &bytes).unwrap();
    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        ..BtConfig::default()
    })
    .unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.bittorrent = Some(Arc::new(bt));
    session.set_search_results(vec![match_search_item(
        "matched-local.bin",
        4096,
        md4(&data),
    )]);
    let found = session.handle(Command::MatchTorrent(MatchRequest::Result {
        engine: MatchEngine::Ed2k,
        index: 0,
        torrent_file: Some(local_path.to_string_lossy().into_owned()),
    }));
    assert!(found.contains("1 candidate(s)"), "{found}");
    let local_bad = session.handle(Command::MatchAttach {
        torrent_id: Some(3),
        index: 0,
    });
    assert!(local_bad.contains("local torrent file"), "{local_bad}");
    let attached = session.handle(Command::MatchAttach {
        torrent_id: None,
        index: 0,
    });
    assert!(attached.contains("attached"), "{attached}");
    assert!(attached.contains("hybrid bt listener:"), "{attached}");
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.hybrid_listeners.len(), 1);
    assert!(snapshot.hybrid_listeners[0]
        .name
        .contains("matched.local.bin"));
    assert!(!snapshot.hybrid_listeners[0].address.is_empty());
    assert_eq!(snapshot.hybrid_listeners[0].error, None);
    let hash = md4(&data);
    assert!(session.hybrids.contains_key(&hash));
    assert!(session.downloads.find_by_hash(&hash).is_some());
    assert_eq!(session.bt_hybrids.len(), 1);
    assert_eq!(session.bt_attachments.len(), 1);
    assert!(
        session.bittorrent.as_ref().unwrap().list().is_empty(),
        "local torrent should move out of librqbit into the hybrid download"
    );
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn match_torrent_for_torrent_reports_search_failures() {
    let dir = unique_path("match-torrent-errors");
    std::fs::create_dir_all(&dir).unwrap();
    let data = vec![0x33u8; 1024];
    let single = hybrid_torrent_bytes("single.match.bin", &data, 512, None);
    let multi = multifile_torrent_bytes("bundle.match", 2048);
    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        ..BtConfig::default()
    })
    .unwrap();
    let single_id = bt.add_torrent_file(single).unwrap();
    let multi_id = bt.add_torrent_file(multi).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline
        && (bt.torrent_bytes(single_id).is_none() || bt.torrent_bytes(multi_id).is_none())
    {
        thread::sleep(Duration::from_millis(10));
    }
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.bittorrent = Some(Arc::new(bt));

    let multi_out = session.handle(Command::MatchTorrent(MatchRequest::Torrent {
        torrent_id: multi_id,
        query: None,
    }));
    assert!(multi_out.contains("only single-file"), "{multi_out}");
    assert_eq!(
        session.web_snapshot().match_error.as_deref(),
        Some("only single-file torrents can be matched")
    );

    let out = session.handle(Command::MatchTorrent(MatchRequest::Torrent {
        torrent_id: single_id,
        query: Some("single match".into()),
    }));
    assert!(out.contains("no compatible candidates"), "{out}");
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.match_query, "single match");
    assert!(snapshot.match_candidates.is_empty());
    let error = snapshot.match_error.as_deref().unwrap_or_default();
    assert!(error.contains("eDonkey: not connected"), "{error}");
    assert!(error.contains("Kad: Kad is disabled"), "{error}");

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bt_diagnostics_commands_cache_probes_and_expose_web_snapshot() {
    let dir = unique_path("bt-diagnostics");
    std::fs::create_dir_all(&dir).unwrap();
    let closed_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed_listener.local_addr().unwrap().port();
    drop(closed_listener);
    let tracker_url = format!("http://127.0.0.1:{closed_port}/announce?passkey=secret");
    let sanitized_url = format!("http://127.0.0.1:{closed_port}/announce");
    let bt = BtSession::new(BtConfig {
        download_dir: dir.clone(),
        disable_trackers: true,
        enable_dht: false,
        trackers: vec![tracker_url],
        ..BtConfig::default()
    })
    .unwrap();
    let id = bt
        .add_torrent_file(hybrid_torrent_bytes("diag.bin", &[1u8; 1024], 512, None))
        .unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.bittorrent = Some(Arc::new(bt));

    let dht = session.handle(Command::BitTorrent(BtAction::Dht));
    assert!(dht.contains("bt dht: disabled"), "{dht}");
    assert!(dht.contains("bt trackers: disabled"), "{dht}");
    let snapshot = session.web_snapshot();
    assert!(!snapshot.bt_dht.as_ref().unwrap().enabled);
    assert!(!snapshot.bt_trackers_enabled);
    assert_eq!(snapshot.bt_trackers.len(), 1);
    assert_eq!(snapshot.bt_trackers[0].status, "configured");
    assert_eq!(snapshot.bt_trackers[0].url, sanitized_url);
    assert!(!snapshot.bt_trackers[0].url.contains("secret"));

    let trackers = session.handle(Command::BitTorrent(BtAction::Trackers(id)));
    assert!(trackers.contains("configured (not probed)"), "{trackers}");
    assert!(trackers.contains(&sanitized_url), "{trackers}");
    assert!(!trackers.contains("secret"), "{trackers}");
    let missing = session.handle(Command::BitTorrent(BtAction::Trackers(999)));
    assert!(missing.contains("no such torrent"), "{missing}");

    let probed = session.handle(Command::BitTorrent(BtAction::Probe(id)));
    assert!(probed.contains("bt probe: 1 tracker(s)"), "{probed}");
    assert!(probed.contains(": error"), "{probed}");
    assert!(probed.contains(&sanitized_url), "{probed}");
    assert!(!probed.contains("secret"), "{probed}");
    assert!(session.bt_tracker_probes.contains_key(&id));
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.bt_trackers.len(), 1);
    assert_eq!(snapshot.bt_trackers[0].status, "error");
    assert!(snapshot.bt_trackers[0]
        .error
        .as_deref()
        .is_some_and(|error| error.contains("tracker")));
    assert!(snapshot.bt_trackers[0].latency_ms.is_some());
    assert!(snapshot.bt_trackers[0].checked_secs_ago.is_some());
    let cached = session.handle(Command::BitTorrent(BtAction::Trackers(id)));
    assert!(cached.contains(": error"), "{cached}");

    let removed = session.handle(Command::BitTorrent(BtAction::Remove {
        id,
        delete_files: false,
    }));
    assert!(removed.contains("removed"), "{removed}");
    assert!(session.bt_tracker_probes.is_empty());
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bt_diagnostics_commands_require_bittorrent() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    for action in [BtAction::Dht, BtAction::Trackers(0), BtAction::Probe(0)] {
        assert_eq!(
            session.handle(Command::BitTorrent(action)),
            "bt: disabled\n"
        );
    }
}

fn unique_path(tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "lphant-session-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ))
}

fn sample_link(name: &str, hash: u8, size: u64) -> String {
    format!(
        "ed2k://|file|{name}|{size}|{}|/",
        hex(&[hash; 16]).to_uppercase()
    )
}

#[test]
fn shared_priority_by_hash_updates_download_and_web_snapshot() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let mut download = Download::new([0x55; 16], 100, vec![[0x55; 16]]);
    download.name = "shared.bin".into();
    download.receive(0, 100);
    session.downloads.add(download);

    let hash = hex(&[0x55; 16]).to_uppercase();
    let output = session.handle(Command::SharedPriority {
        hash: hash.clone(),
        priority: 2,
    });
    assert_eq!(output, "shared.bin: upload priority = High\n");
    assert_eq!(session.downloads.get(0).unwrap().up_priority, 2);

    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.shared_files.len(), 1);
    assert_eq!(snapshot.shared_files[0].name, "shared.bin");
    assert_eq!(snapshot.shared_files[0].size, 100);
    assert_eq!(snapshot.shared_files[0].hash, hash.to_ascii_lowercase());
    assert_eq!(snapshot.shared_files[0].priority, 2);

    let bad = session.handle(Command::SharedPriority {
        hash: "zz".into(),
        priority: 2,
    });
    assert!(bad.contains("hash must be 32 hex"), "{bad}");
    let unknown = session.handle(Command::SharedPriority {
        hash: "0123456789abcdef0123456789abcdef".into(),
        priority: 2,
    });
    assert!(unknown.contains("file is not shared"), "{unknown}");
}

#[test]
fn disconnect_and_refresh_without_connection_fail_cleanly() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    assert_eq!(
        session.handle(Command::Disconnect),
        "disconnect: not connected\n"
    );
    let output = session.handle(Command::RefreshServers);
    assert!(
        output.contains("servers refresh: not connected"),
        "{output}"
    );
}

#[test]
fn web_snapshot_maps_server_priority_and_connection_defaults() {
    use lphant_ed2k::{Tag, TagId, TagValue};
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.servers.push(ServerMetEntry {
        ip: u32::from_le_bytes([127, 0, 0, 1]),
        port: 4661,
        tags: vec![Tag::new(
            TagId::Id(1),
            TagValue::String("MockServer".into()),
        )],
    });
    session.server_priorities = vec![2];
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.servers.len(), 1);
    assert_eq!(snapshot.servers[0].name, "MockServer");
    assert_eq!(snapshot.servers[0].address, "127.0.0.1:4661");
    assert_eq!(snapshot.servers[0].priority, 2);
    assert!(!snapshot.servers[0].connected);
    assert_eq!(snapshot.servers[0].ping, None);
    assert!(!snapshot.ed2k_connection.active);
    assert!(!snapshot.ed2k_connection.connected);
}

#[test]
fn load_without_config_uses_lphant_defaults_in_cli_and_web() {
    let mut session = Session::load(None, None);
    assert_eq!(session.config.properties.len(), 54);
    assert_eq!(session.config.get_ushort("TCPPort"), Some(4662));
    assert_eq!(session.config.get_ushort("BTListenPort"), Some(51413));
    // `AutoReconnectKad` defaults to True, so loading starts Kad on
    // UDP 4672 (or records the bind error if the port is busy).
    assert!(session.kad.is_some() || session.kad_error.is_some());
    assert!(session.ed2k.is_none());
    assert!(session.bittorrent.is_none());

    let config_text = session.render_config();
    assert!(
        config_text.contains("MaxConnections = 100"),
        "{config_text}"
    );
    assert!(
        config_text.contains("MaxSourcesPerFile = 20"),
        "{config_text}"
    );
    assert!(
        config_text.contains("AutoReconnect = True"),
        "{config_text}"
    );
    assert!(
        config_text.contains("AutoReconnectKad = True"),
        "{config_text}"
    );
    assert!(config_text.contains("ICHEnabled = True"), "{config_text}");
    assert!(
        config_text.contains("AutoExtendSearch = True"),
        "{config_text}"
    );
    assert!(
        config_text.contains("WebInterfacePort = 0"),
        "{config_text}"
    );
    assert!(
        config_text.contains("MaxDownloadRate = 55"),
        "{config_text}"
    );
    assert!(config_text.contains("MaxWriteRate = 0"), "{config_text}");
    assert!(
        config_text.contains("PreallocateFiles = False"),
        "{config_text}"
    );

    session.start_web(0, None).unwrap();
    let snapshot = session.web_snapshot();
    assert_eq!(snapshot.config.len(), 54);
    assert_eq!(snapshot.config_types.len(), 54);
    assert!(snapshot
        .config_types
        .iter()
        .any(|(key, ty)| key == "TCPPort" && ty == "ushort"));
    assert!(snapshot
        .config
        .iter()
        .any(|(key, value)| key == "MaxConnections" && value == "100"));
    assert!(snapshot
        .config
        .iter()
        .any(|(key, value)| key == "Language" && value == "en-US"));
}

#[test]
fn default_config_path_is_lowercase_xdg_location() {
    assert_eq!(
        default_config_path_for(Some(Path::new("/tmp/xdg")), Some(Path::new("/tmp/home"))),
        PathBuf::from("/tmp/xdg/lphant/config.xml")
    );
    assert_eq!(
        default_config_path_for(None, Some(Path::new("/tmp/home"))),
        PathBuf::from("/tmp/home/.config/lphant/config.xml")
    );
    assert_eq!(
        default_config_path_for(None, None),
        PathBuf::from("config.xml")
    );
}

#[test]
fn config_file_is_created_with_defaults_when_missing() {
    let dir = unique_path("config-create");
    let path = dir.join("nested").join("config.xml");
    assert!(!path.exists());

    let mut session = Session::load(Some(&path), None);
    assert_eq!(session.config_error, None);
    assert!(path.exists());
    let created = Config::parse_file(&path).unwrap();
    assert_eq!(created.properties.len(), 54);
    assert_eq!(created.get_ushort("TCPPort"), Some(4662));
    assert_eq!(created.get_ushort("BTListenPort"), Some(51413));

    let output = session.set_config_value("MaxConnections", "222");
    assert!(output.contains("MaxConnections = 222"), "{output}");
    assert_eq!(
        Config::parse_file(&path).unwrap().get_int("MaxConnections"),
        Some(222)
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn existing_config_file_is_loaded_and_migrated_without_overwrite() {
    let dir = unique_path("config-existing");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("MaxConnections", "int", Value::Int(111));
    for key in OBSOLETE_CONFIG_KEYS {
        config.set(key, "string", Value::String("legacy".into()));
    }
    config.write_file(&path).unwrap();

    assert!(ensure_config_file(&path).is_ok());
    let migrated = Config::parse_file(&path).unwrap();
    assert_eq!(migrated.get_int("MaxConnections"), Some(111));
    assert_eq!(migrated.get_ushort("BTListenPort"), Some(51413));
    assert_eq!(migrated.get_ushort("HybridListenPort"), Some(0));
    for key in OBSOLETE_CONFIG_KEYS {
        assert!(migrated.get(key).is_none(), "obsolete key {key} kept");
    }
    let session = Session::load(Some(&path), None);
    assert_eq!(session.config_error, None);
    assert_eq!(session.config.get_int("MaxConnections"), Some(111));
    assert_eq!(session.config.get_ushort("BTListenPort"), Some(51413));
    assert_eq!(session.config.get_ushort("HybridListenPort"), Some(0));
    for key in OBSOLETE_CONFIG_KEYS {
        assert!(session.config.get(key).is_none());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn existing_config_keeps_explicit_false_defaults() {
    let dir = unique_path("config-preserve-false");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    for key in [
        "AutoReconnect",
        "AutoReconnectKad",
        "ICHEnabled",
        "AutoExtendSearch",
    ] {
        config.set(key, "bool", Value::Bool(false));
    }
    config.write_file(&path).unwrap();

    assert!(ensure_config_file(&path).is_ok());
    let migrated = Config::parse_file(&path).unwrap();
    for key in [
        "AutoReconnect",
        "AutoReconnectKad",
        "ICHEnabled",
        "AutoExtendSearch",
    ] {
        assert_eq!(migrated.get_bool(key), Some(false), "{key}");
    }
    let session = Session::load(Some(&path), None);
    assert_eq!(session.config_error, None);
    for key in [
        "AutoReconnect",
        "AutoReconnectKad",
        "ICHEnabled",
        "AutoExtendSearch",
    ] {
        assert_eq!(session.config.get_bool(key), Some(false), "{key}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bit_torrent_listen_port_resolution_prefers_cli_then_config() {
    assert_eq!(resolve_bt_listen_port(None, None), Some(51413));
    assert_eq!(resolve_bt_listen_port(None, Some(6881)), Some(6881));
    assert_eq!(resolve_bt_listen_port(None, Some(0)), None);
    assert_eq!(resolve_bt_listen_port(Some(51500), Some(6881)), Some(51500));
    assert_eq!(resolve_bt_listen_port(Some(0), Some(6881)), None);
}

#[test]
fn hybrid_listen_port_resolution_prefers_cli_then_config() {
    assert_eq!(resolve_hybrid_listen_port(None, None), None);
    assert_eq!(resolve_hybrid_listen_port(None, Some(0)), None);
    assert_eq!(resolve_hybrid_listen_port(None, Some(51414)), Some(51414));
    assert_eq!(
        resolve_hybrid_listen_port(Some(51500), Some(51414)),
        Some(51500)
    );
    assert_eq!(resolve_hybrid_listen_port(Some(0), Some(51414)), None);

    let mut config = Config::new("0.02");
    config.set("HybridListenPort", "ushort", Value::UShort(51414));
    let mut session = Session::new(config, Vec::new());
    session.start_services(&ServiceConfig::default());
    assert_eq!(session.hybrid_listen_port, Some(51414));
    session.start_services(&ServiceConfig {
        hybrid_port: Some(51500),
        ..ServiceConfig::default()
    });
    assert_eq!(session.hybrid_listen_port, Some(51500));
    session.start_services(&ServiceConfig {
        hybrid_port: Some(0),
        ..ServiceConfig::default()
    });
    assert_eq!(session.hybrid_listen_port, None);
}

#[test]
fn corrupt_config_file_is_reported_and_preserved() {
    let dir = unique_path("config-corrupt");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    let broken = b"<lphantKernel><properties><broken";
    std::fs::write(&path, broken).unwrap();

    let error = ensure_config_file(&path).unwrap_err();
    assert!(error.contains("load"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), broken);

    let session = Session::load(Some(&path), None);
    assert!(session
        .config_error
        .as_deref()
        .is_some_and(|message| message.contains("load")));
    assert_eq!(session.config.properties.len(), 54);
    assert_eq!(std::fs::read(&path).unwrap(), broken);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn setconfig_updates_typed_values_and_persists() {
    let dir = unique_path("config");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("MaxConnections", "int", Value::Int(140));
    config.write_file(&path).unwrap();

    let mut session = Session::load(Some(&path), None);
    let output = session.handle(Command::SetConfig {
        key: "MaxConnections".into(),
        value: "200".into(),
    });
    assert_eq!(output, "MaxConnections = 200\n");
    assert_eq!(session.config.get_int("MaxConnections"), Some(200));
    let reloaded = Config::parse_file(&path).unwrap();
    assert_eq!(reloaded.get_int("MaxConnections"), Some(200));

    let output = session.set_config_value("MaxConnections", "nope");
    assert!(output.contains("invalid int"), "{output}");
    assert_eq!(session.config.get_int("MaxConnections"), Some(200));

    let output = session.set_config_value("NewFlag", "true");
    assert_eq!(output, "NewFlag = True\n");
    assert_eq!(session.config.get_bool("NewFlag"), Some(true));

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn setpass_stores_the_md5_hash_and_updates_the_web_state() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.start_web(0, None).unwrap();
    session
        .web_state
        .as_ref()
        .unwrap()
        .write()
        .unwrap()
        .sessions
        .push("old-session".to_string());
    let output = session.handle(Command::SetPass {
        password: "secret".into(),
    });
    assert!(output.contains("New password: secret"));
    assert_eq!(
        session.config.get_string("RemotePassword"),
        Some("5EBE2294ECD0E0F08EAB7690D2A6EE69")
    );
    let state = session.web_state.as_ref().unwrap().read().unwrap();
    assert_eq!(
        state.password.as_deref(),
        Some("5EBE2294ECD0E0F08EAB7690D2A6EE69")
    );
    assert!(state.sessions.is_empty());
}

#[test]
fn setconfig_remote_password_hashes_and_revokes_web_sessions() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.start_web(0, None).unwrap();
    session
        .web_state
        .as_ref()
        .unwrap()
        .write()
        .unwrap()
        .sessions
        .push("old-session".into());
    let output = session.handle(Command::SetConfig {
        key: "RemotePassword".into(),
        value: "newpass".into(),
    });
    assert!(
        output.starts_with("RemotePassword = "),
        "unexpected output: {output}"
    );
    let expected = lphant_core::md5::md5_hex(b"newpass");
    assert_eq!(
        session.config.get_string("RemotePassword"),
        Some(expected.as_str())
    );
    let state = session.web_state.as_ref().unwrap().read().unwrap();
    assert_eq!(state.password.as_deref(), Some(expected.as_str()));
    assert!(state.sessions.is_empty());
}

#[test]
fn tick_preserves_web_login_sessions() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session
        .start_web(0, Some("5EBE2294ECD0E0F08EAB7690D2A6EE69".into()))
        .unwrap();
    session
        .web_state
        .as_ref()
        .unwrap()
        .write()
        .unwrap()
        .sessions
        .push("live-session".into());
    session.tick();
    let state = session.web_state.as_ref().unwrap().read().unwrap();
    assert_eq!(state.sessions, vec!["live-session".to_string()]);
    assert_eq!(
        state.password.as_deref(),
        Some("5EBE2294ECD0E0F08EAB7690D2A6EE69")
    );
}

#[test]
fn addlink_stores_stop_resume_cancel_and_rejects_duplicates() {
    let dir = unique_path("queue");
    let temp_dir = dir.join(".tmp");
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());

    let link = sample_link("movie.avi", 0xAB, 100);
    let output = session.handle(Command::AddLink { link: link.clone() });
    assert!(output.contains("Added movie.avi"), "{output}");
    assert_eq!(session.downloads.len(), 1);
    assert_eq!(session.downloads.get(0).unwrap().name, "movie.avi");
    assert!(temp_dir.join("001.part.met").exists());

    let output = session.add_link(&link);
    assert!(output.contains("already in the queue"), "{output}");

    let output = session.handle(Command::Stop {
        index: Some(0),
        all: false,
    });
    assert!(output.contains("stopped 1"), "{output}");
    assert!(session.downloads.get(0).unwrap().is_stopped());
    assert!(session
        .render_files(FilesFilter::default())
        .contains("| 0 #! movie.avi"));

    let output = session.handle(Command::Resume {
        index: None,
        all: true,
    });
    assert!(output.contains("resumed 1"), "{output}");
    assert!(!session.downloads.get(0).unwrap().is_stopped());

    let output = session.handle(Command::Cancel { index: 0 });
    assert!(output.contains("cancelled movie.avi"), "{output}");
    assert!(session.downloads.is_empty());
    assert!(!temp_dir.join("001.part").exists());
    assert!(!temp_dir.join("001.part.met").exists());

    assert!(session
        .add_link("ed2k://|file|bad|1|zz|/")
        .contains("hash must be"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn priority_files_and_shared_and_invalid_values() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.add_link(&sample_link("shared.bin", 0x11, 10));

    let output = session.set_priority(PriorityTarget::Files, 2, 0);
    assert!(output.contains("download priority = High"), "{output}");
    assert_eq!(session.downloads.get(0).unwrap().down_priority, 2);

    let output = session.set_priority(PriorityTarget::Files, 4, 0);
    assert_eq!(output, "Too high priority\n");
    assert_eq!(session.downloads.get(0).unwrap().down_priority, 2);

    // Completing the file moves it into the shared list.
    session.downloads.get_mut(0).unwrap().receive(0, 10);
    let output = session.set_priority(PriorityTarget::Shared, 3, 0);
    assert!(output.contains("upload priority = VeryHigh"), "{output}");
    assert_eq!(session.downloads.get(0).unwrap().up_priority, 3);

    assert!(session
        .set_priority(PriorityTarget::Servers, 1, 0)
        .contains("invalid server index"));
}

#[test]
fn fileinfo_filenames_comments_and_sources() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.add_link(&sample_link("info.bin", 0x22, 20));
    session.downloads.get_mut(0).unwrap().receive(0, 10);

    let info = session.handle(Command::FileInfo { index: 0 });
    assert!(info.contains("Name : info.bin"), "{info}");
    assert!(info.contains("PercentCompleted : 50"), "{info}");
    assert!(info.contains("Status : Ready"), "{info}");
    assert!(
        info.contains("Hash : 22222222222222222222222222222222"),
        "{info}"
    );

    let names = session.handle(Command::FileNames { index: 0 });
    assert!(names.contains("info.bin"), "{names}");
    let comments = session.handle(Command::FileComments { index: 0 });
    assert!(comments.contains("None"), "{comments}");
    let sources = session.handle(Command::Sources {
        index: 0,
        only_downloading: false,
    });
    assert_eq!(sources, "No sources found\n");
    assert!(session.render_file_info(9).contains("invalid file index"));
}

#[test]
fn sources_d_filter_shows_only_the_active_source() {
    let data = vec![0u8; 100];
    let hash = md4(&data);

    let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer_addr = peer_listener.local_addr().unwrap();
    let peer_ip = match peer_addr {
        SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
        _ => unreachable!(),
    };
    let active = Source {
        ip: peer_ip,
        port: peer_addr.port(),
        crypt_options: 0,
        user_hash: None,
    };
    let inactive = Source {
        ip: u32::from_le_bytes([10, 0, 0, 9]),
        port: 5000,
        crypt_options: 0,
        user_hash: None,
    };
    let peer = thread::spawn(move || {
        let (stream, _) = peer_listener.accept().unwrap();
        thread::sleep(Duration::from_millis(800));
        drop(stream);
    });

    let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server_addr = server_listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = server_listener.accept().unwrap();
        let login = Packet::read(&mut stream).unwrap();
        assert_eq!(login.command, ServerCommand::LoginRequest as u8);
        let mut payload = 0x7F00_0001u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, payload)
            .write(&mut stream)
            .unwrap();
        loop {
            let request = match Packet::read(&mut stream) {
                Ok(packet) => packet,
                Err(_) => break,
            };
            if request.command != ServerCommand::GetSourcesObfu as u8 {
                continue;
            }
            assert_eq!(request.payload, hash);
            let mut payload = hash.to_vec();
            payload.push(2);
            payload.extend_from_slice(&active.ip.to_le_bytes());
            payload.extend_from_slice(&active.port.to_le_bytes());
            payload.extend_from_slice(&inactive.ip.to_le_bytes());
            payload.extend_from_slice(&inactive.port.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, payload)
                .write(&mut stream)
                .unwrap();
        }
    });

    let service = Ed2kService::start(Ed2kConfig::new(server_addr)).unwrap();
    let mut logged_in = false;
    for _ in 0..250 {
        if service.status().client_id.is_some() {
            logged_in = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(logged_in, "service did not log in");

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let download = Download::new(hash, data.len() as u64, vec![hash]);
    session.downloads.add(download.clone());
    session.ed2k = Some(service);
    let path = unique_path("sources-d").with_extension("part");
    session
        .ed2k
        .as_ref()
        .unwrap()
        .download(download, path.clone(), vec![active], 1)
        .expect("download");

    let mut active_seen = false;
    for _ in 0..250 {
        if session.ed2k.as_ref().unwrap().active_source(&hash) == Some(active) {
            active_seen = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(active_seen, "active source was not registered");

    let active_text = format!(
        "{}:{}",
        Ipv4Addr::from(active.ip.to_le_bytes()),
        active.port
    );
    let inactive_text = format!(
        "{}:{}",
        Ipv4Addr::from(inactive.ip.to_le_bytes()),
        inactive.port
    );
    let all = session.render_sources(0, false);
    assert!(all.contains(&active_text), "{all}");
    assert!(all.contains(&inactive_text), "{all}");

    let downloading = session.render_sources(0, true);
    assert!(downloading.contains(&active_text), "{downloading}");
    assert!(!downloading.contains(&inactive_text), "{downloading}");
    assert_eq!(downloading.lines().count(), 1, "{downloading}");

    assert!(session.ed2k.as_ref().unwrap().cancel_transfer(&hash));
    drop(session);
    let _ = std::fs::remove_file(&path);
    peer.join().unwrap();
    server.join().unwrap();
}

#[test]
fn shared_threads_memory_and_status_are_real() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    assert_eq!(
        session.handle(Command::Shared),
        "There is no shared files yet.\n"
    );
    assert!(session
        .handle(Command::Threads)
        .contains("threads: available="));
    assert!(session.handle(Command::Memory).starts_with("mem usage: "));

    session.add_link(&sample_link("counted.bin", 0x33, 10));
    let status = session.handle(Command::Status);
    assert!(status.contains("(Files: 1 Users: 0)"), "{status}");
    assert!(status.contains("(EDK: 0)(BT: 0)"), "{status}");

    session.downloads.get_mut(0).unwrap().receive(0, 10);
    let shared = session.handle(Command::Shared);
    assert!(shared.contains("counted.bin"), "{shared}");
    assert!(shared.contains("priority=Normal"), "{shared}");
}

#[test]
fn displaysearch_sorts_size_and_availability() {
    fn item(name: &str, size: u32, sources: u32) -> SearchResultItem {
        SearchResultItem {
            hash: [name.len() as u8; 16],
            ip: 0,
            port: 0,
            tags: vec![
                Tag::new(
                    TagId::Id(FileTag::Name as u8),
                    TagValue::String(name.to_string()),
                ),
                Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(size)),
                Tag::new(TagId::Id(FileTag::Sources as u8), TagValue::Uint32(sources)),
            ],
        }
    }

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.search_results = vec![item("small.bin", 10, 2), item("big.bin", 500, 9)];

    let by_size = session.display_search(Some(1), Some(SearchSort::Size), true);
    assert!(by_size.contains("big.bin"), "{by_size}");
    let by_availability = session.display_search(None, Some(SearchSort::Availability), false);
    assert!(
        by_availability.find("small.bin").unwrap() < by_availability.find("big.bin").unwrap(),
        "{by_availability}"
    );
}

#[test]
fn persists_and_restores_download_queue() {
    let dir = unique_path("queue-persist");

    let mut download = Download::new([0xAB; 16], 1_000, vec![[0xCD; 16]]);
    download.name = "saved.bin".to_string();
    download.receive(100, 200);

    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.download_dir = Some(dir.clone());
    session.downloads.add(download);
    session.persist_downloads().unwrap();

    assert!(dir.join(".tmp/001.part").exists());
    assert!(dir.join(".tmp/001.part.met").exists());

    // A fresh session loading the same directory falls back to
    // `<download-dir>/.tmp` when `TempFolders` is not configured.
    let config_path = dir.join("config.xml");
    Config::new("0.02").write_file(&config_path).unwrap();
    let mut restored = Session::load_with_download_dir(Some(&config_path), None, Some(&dir));
    assert_eq!(restored.config_error, None);
    assert_eq!(restored.download_dir.as_deref(), Some(dir.as_path()));
    assert_eq!(restored.downloads.len(), 1);
    let restored_download = restored.downloads.get(0).unwrap();
    assert_eq!(restored_download.name, "saved.bin");
    assert_eq!(restored_download.chunk_hashes, vec![[0xCD; 16]]);
    assert_eq!(restored_download.gaps.ranges(), &[(0, 100), (200, 1_000)]);
    assert!(restored
        .render_files(FilesFilter::default())
        .contains("saved.bin"));
    assert!(restored.pending_transfers.contains_key(&[0xAB; 16]));
    restored.stop_downloads(Some(0), false);
    assert!(!restored.pending_transfers.contains_key(&[0xAB; 16]));

    // Without a download directory, persisting is a no-op.
    let ephemeral = Session::new(Config::new("0.02"), Vec::new());
    assert!(ephemeral.persist_downloads().is_ok());

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn retry_starts_at_most_one_pending_transfer_per_tick() {
    let dir = unique_path("retry-one-per-tick");
    std::fs::create_dir_all(&dir).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server_addr = listener.local_addr().unwrap();
    let requested = Arc::new(std::sync::Mutex::new(Vec::new()));
    let server_requested = Arc::clone(&requested);
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _login = Packet::read(&mut stream).unwrap();
        let mut payload = 0x7F00_0001u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, payload)
            .write(&mut stream)
            .unwrap();
        while let Ok(packet) = Packet::read(&mut stream) {
            if packet.command != ServerCommand::GetSourcesObfu as u8 {
                continue;
            }
            let mut hash = [0u8; 16];
            hash.copy_from_slice(&packet.payload);
            server_requested.lock().unwrap().push(hash);
            let mut reply = hash.to_vec();
            reply.push(1);
            reply.extend_from_slice(&u32::from_le_bytes([127, 0, 0, 1]).to_le_bytes());
            reply.extend_from_slice(&9u16.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, reply)
                .write(&mut stream)
                .unwrap();
        }
    });
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    let mut session = Session::new(config, Vec::new());
    session.download_dir = Some(dir.clone());
    session.start_services(&ServiceConfig {
        ed2k_server: Some(server_addr),
        ..ServiceConfig::default()
    });
    for _ in 0..250 {
        if session
            .ed2k
            .as_ref()
            .is_some_and(|service| service.status().connected)
        {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let hash_a = [0xAA; 16];
    let hash_b = [0xBB; 16];
    session
        .downloads
        .add(Download::new(hash_a, 100, Vec::new()));
    session
        .downloads
        .add(Download::new(hash_b, 100, Vec::new()));
    let due = Instant::now() - Duration::from_secs(1);
    session.pending_transfers.insert(hash_a, due);
    session.pending_transfers.insert(hash_b, due);

    session.retry_pending_transfers();
    assert_eq!(session.pending_transfers.len(), 1);
    assert_eq!(requested.lock().unwrap().len(), 1);
    session.retry_pending_transfers();
    assert!(session.pending_transfers.is_empty());
    assert_eq!(requested.lock().unwrap().len(), 2);

    drop(session);
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn restored_download_resumes_and_failed_transfer_is_retried() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = unique_path("resume");
    let hash = [0xAB; 16];
    let mut download = Download::new(hash, 1_000, vec![[0xCD; 16]]);
    download.name = "restored.bin".into();
    download.receive(100, 200);
    let mut saved = Session::new(Config::new("0.02"), Vec::new());
    saved.download_dir = Some(dir.clone());
    saved.downloads.add(download);
    saved.persist_downloads().unwrap();
    drop(saved);
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.write_file(dir.join("config.xml")).unwrap();

    let requested = Arc::new(AtomicBool::new(false));
    let server_requested = Arc::clone(&requested);
    let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server_addr = server_listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = server_listener.accept().unwrap();
        let _login = Packet::read(&mut stream).unwrap();
        let mut payload = 0x7F00_0001u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&0u32.to_le_bytes());
        Packet::new(ServerCommand::IDChange as u8, payload)
            .write(&mut stream)
            .unwrap();
        loop {
            let packet = match Packet::read(&mut stream) {
                Ok(packet) => packet,
                Err(_) => break,
            };
            if packet.command != ServerCommand::GetSourcesObfu as u8 {
                continue;
            }
            assert_eq!(packet.payload, hash);
            let mut reply = hash.to_vec();
            reply.push(1);
            reply.extend_from_slice(&u32::from_le_bytes([127, 0, 0, 1]).to_le_bytes());
            reply.extend_from_slice(&9u16.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, reply)
                .write(&mut stream)
                .unwrap();
            server_requested.store(true, Ordering::Relaxed);
        }
    });

    let mut session = Session::load_with_services(
        Some(&dir.join("config.xml")),
        None,
        Some(&dir),
        &ServiceConfig {
            ed2k_server: Some(server_addr),
            ..ServiceConfig::default()
        },
    );
    assert!(session.pending_transfers.contains_key(&hash));
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && !requested.load(Ordering::Relaxed) {
        session.tick();
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        requested.load(Ordering::Relaxed),
        "restored download never started"
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline
        && !session.pending_transfers.contains_key(&hash)
        && !session.transfer_errors.contains_key(&hash)
    {
        session.tick();
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        session.transfer_errors.contains_key(&hash),
        "failed worker error was not recorded"
    );
    assert!(
        session.pending_transfers.contains_key(&hash),
        "failed transfer was not scheduled for retry"
    );
    drop(session);
    server.join().unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn shared_rate_limits_apply_from_config_and_update_live() {
    let mut session = Session::new(Config::lphant_defaults(), Vec::new());
    // Defaults: 55 KB/s down, 1024 KB/s (1 MB/s) up, writes unlimited; idle
    // engines split the network budget 50/50.
    assert_eq!(session.rate.total_download_bps, Some(55 * 1024));
    assert_eq!(session.rate.total_upload_bps, Some(1024 * 1024));
    assert_eq!(session.rate.total_write_bps, None);
    assert_eq!(session.rate.write_limiter.limit_bps(), None);
    assert!(session.render_status().contains("Write limit: unlimited"));
    assert_eq!(
        session.rate.edk_download_limiter.limit_bps(),
        Some(55 * 512)
    );
    assert_eq!(
        session.rate.edk_upload_limiter.limit_bps(),
        Some(512 * 1024)
    );

    let output = session.set_config_value("MaxDownloadRate", "100");
    assert!(output.starts_with("MaxDownloadRate = "), "{output}");
    assert_eq!(session.rate.total_download_bps, Some(100 * 1024));
    assert_eq!(
        session.rate.edk_download_limiter.limit_bps(),
        Some(100 * 512)
    );

    let output = session.set_config_value("MaxWriteRate", "64");
    assert!(output.starts_with("MaxWriteRate = "), "{output}");
    assert_eq!(session.rate.total_write_bps, Some(64 * 1024));
    assert_eq!(session.rate.write_limiter.limit_bps(), Some(64 * 1024));
    assert!(session.render_status().contains("Write limit: 64 KB/s"));
    session.set_config_value("MaxWriteRate", "0.5");
    assert_eq!(session.rate.write_limiter.limit_bps(), Some(512));

    // 0 means unlimited in every direction.
    session.set_config_value("MaxDownloadRate", "0");
    session.set_config_value("MaxUploadRate", "0");
    session.set_config_value("MaxWriteRate", "0");
    assert_eq!(session.rate.total_download_bps, None);
    assert_eq!(session.rate.total_upload_bps, None);
    assert_eq!(session.rate.total_write_bps, None);
    assert_eq!(session.rate.edk_download_limiter.limit_bps(), None);
    assert_eq!(session.rate.edk_upload_limiter.limit_bps(), None);
    assert_eq!(session.rate.write_limiter.limit_bps(), None);
}

#[test]
fn write_limit_calculation_and_tick_apply_config_changes() {
    let mut config = Config::new("0.02");
    for (raw, expected) in [
        (0.0, None),
        (-1.0, None),
        (f32::NAN, None),
        (f32::INFINITY, None),
        (0.5, Some(512)),
        (1.0, Some(1024)),
        (100.0, Some(100 * 1024)),
    ] {
        config.set("MaxWriteRate", "float", Value::Float(raw));
        assert_eq!(RateControl::write_limit_bps(&config), expected, "{raw}");
    }

    let mut config = Config::new("0.02");
    config.set("MaxWriteRate", "float", Value::Float(32.0));
    let mut session = Session::new(config, Vec::new());
    assert_eq!(session.rate.write_limiter.limit_bps(), Some(32 * 1024));
    session
        .config
        .set("MaxWriteRate", "float", Value::Float(48.0));
    session.tick();
    assert_eq!(session.rate.total_write_bps, Some(48 * 1024));
    assert_eq!(session.rate.write_limiter.limit_bps(), Some(48 * 1024));
}

#[test]
fn preallocate_files_controls_part_lifecycle_and_respects_disk_checks() {
    let dir = unique_path("preallocate-parts");
    let temp_dir = dir.join(".tmp");
    let mut config = Config::new("0.02");
    config.set("PreallocateFiles", "bool", Value::Bool(true));
    let mut session = Session::new(config, Vec::new());
    session.download_dir = Some(dir.clone());

    let output = session.set_config_value("PreallocateFiles", "true");
    assert_eq!(output, "PreallocateFiles = True\n");
    assert_eq!(session.config.get_bool("PreallocateFiles"), Some(true));

    let size = 64 * 1024u64;
    let link = sample_link("prealloc.bin", 0x6A, size);
    let output = session.add_link(&link);
    assert!(output.contains("Added prealloc.bin"), "{output}");
    let part = temp_dir.join("001.part");
    assert_eq!(std::fs::metadata(&part).unwrap().len(), size);
    {
        let mut store = PartFileStore::open(&part).unwrap();
        store.write_at(256, b"keep").unwrap();
    }

    // Resuming/re-saving the queue preserves the existing .part bytes.
    session.persist_downloads().unwrap();
    assert!(!temp_dir.join("002.part").exists());
    let mut store = PartFileStore::open(&part).unwrap();
    assert_eq!(store.read_at(256, 4).unwrap(), b"keep");
    drop(store);

    // Even with preallocation enabled the disk-space guard still applies.
    let huge = Download::new([0x6B; 16], u64::MAX / 2, Vec::new());
    let error = session
        .check_disk_for(&huge, &temp_dir.join("huge.part"))
        .unwrap_err();
    assert!(error.contains("insufficient disk space"), "{error}");

    // Cancelling removes the preallocated .part and its .part.met sidecar.
    let output = session.cancel_download(0);
    assert!(output.contains("cancelled prealloc.bin"), "{output}");
    assert!(!part.exists());
    assert!(!temp_dir.join("001.part.met").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn existing_config_without_preallocate_files_stays_sparse_and_untouched() {
    let dir = unique_path("config-prealloc-legacy");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("MaxConnections", "int", Value::Int(111));
    config.set("BTListenPort", "ushort", Value::UShort(51413));
    config.set("HybridListenPort", "ushort", Value::UShort(0));
    config.write_file(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(ensure_config_file(&path).is_ok());
    let loaded = Config::parse_file(&path).unwrap();
    assert_eq!(loaded.get("PreallocateFiles"), None);
    let session = Session::load(Some(&path), None);
    assert_eq!(session.config_error, None);
    assert!(!session.preallocate_files());
    // Existing configs without PreallocateFiles are not rewritten on load,
    // so deployed config.xml files keep their bytes.
    assert_eq!(before, std::fs::read(&path).unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn existing_config_without_write_rate_keeps_unlimited_default() {
    let dir = unique_path("config-write-legacy");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    let mut config = Config::new("0.02");
    config.set("MaxConnections", "int", Value::Int(111));
    config.set("BTListenPort", "ushort", Value::UShort(51413));
    config.set("HybridListenPort", "ushort", Value::UShort(0));
    config.write_file(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(ensure_config_file(&path).is_ok());
    let loaded = Config::parse_file(&path).unwrap();
    assert_eq!(loaded.get("MaxWriteRate"), None);
    let session = Session::load(Some(&path), None);
    assert_eq!(session.config_error, None);
    assert_eq!(session.rate.write_limiter.limit_bps(), None);
    assert!(session.render_status().contains("Write limit: unlimited"));
    // Existing configs without MaxWriteRate are not rewritten on load, so
    // deployed config.xml files keep their bytes.
    assert_eq!(before, std::fs::read(&path).unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn port_mapping_requests_follow_active_services_and_dedupe() {
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(4662));
    config.set("UDPPort", "ushort", Value::UShort(4672));
    let requests = build_port_mapping_requests(&config, true, Some(4672), Some(51413), Some(51414));
    let summary: Vec<(PortProtocol, u16, &str)> = requests
        .iter()
        .map(|request| {
            (
                request.protocol,
                request.internal_port,
                request.description.as_str(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (PortProtocol::Tcp, 4662, "lphant-ed2k"),
            (PortProtocol::Udp, 4672, "lphant-ed2k"),
            (PortProtocol::Tcp, 51413, "lphant-bt"),
            (PortProtocol::Udp, 51413, "lphant-bt"),
            (PortProtocol::Tcp, 51414, "lphant-hybrid"),
        ]
    );
    assert!(build_port_mapping_requests(&config, false, None, None, None).is_empty());
}

#[test]
fn formats_port_forwarding_status() {
    let status = PortForwardStatus {
        enabled: true,
        running: true,
        backend: Some(lphant_portmap::MappingBackend::NatPmp),
        gateway: Some(Ipv4Addr::new(192, 168, 1, 1)),
        local_ip: Some(Ipv4Addr::new(192, 168, 1, 10)),
        external_ip: Some(Ipv4Addr::new(203, 0, 113, 5)),
        mappings: vec![lphant_portmap::MappedPort {
            protocol: PortProtocol::Tcp,
            internal_port: 4662,
            external_port: 4662,
            description: "lphant-ed2k".into(),
            lease_secs: 3600,
        }],
        last_error: None,
    };
    let line = format_port_forward_status(&status);
    assert_eq!(
        line,
        "Port mapping: NAT-PMP · gateway 192.168.1.1 · local 192.168.1.10 · external 203.0.113.5 · TCP 4662\n"
    );
    let unavailable = PortForwardStatus {
        backend: None,
        last_error: Some("no gateway".into()),
        ..PortForwardStatus::default()
    };
    assert_eq!(
        format_port_forward_status(&unavailable),
        "Port mapping: Unavailable: no gateway\n"
    );
}

#[test]
fn port_forwarding_is_not_started_by_default_in_service_config() {
    let mut session = Session::new(Config::lphant_defaults(), Vec::new());
    session.start_services(&ServiceConfig {
        kad_port: Some(0),
        ..ServiceConfig::default()
    });
    assert!(session.port_forward_status().is_none());
}

#[test]
fn ip_filter_loads_reloads_and_blocks_servers_and_sources() {
    let dir = unique_path("ipfilter");
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.xml");
    let mut config = Config::lphant_defaults();
    config.set("IPFilterEnabled", "bool", Value::Bool(true));
    let mut session = Session::new(config, Vec::new());
    session.config_path = Some(config_path);
    std::fs::write(
        dir.join("ipfilter.dat"),
        "10.0.0.0 - 10.0.0.255 , 100 , blocked\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("ipfilter_static.dat"),
        "10.0.0.10 - 10.0.0.10 , 255 , allowed\n",
    )
    .unwrap();
    session.reload_ip_filter();

    assert!(session.ip_filter_error.is_none());
    assert!(session.ip_filter.contains("10.0.0.1".parse().unwrap()));
    assert!(!session.ip_filter.contains("10.0.0.10".parse().unwrap()));
    assert!(!session.ip_filter.contains("11.0.0.1".parse().unwrap()));
    assert_eq!(session.ip_filter.stats().files, 2);
    assert_eq!(session.ip_filter.stats().entries, 2);
    let status = session.render_status();
    assert!(
        status.contains("IP filter: 2 entries from 2 file(s), 2 blocked ranges (v4 2, v6 0)"),
        "{status}"
    );

    session
        .servers
        .push(lphant_ed2k::servermet::ServerMetEntry {
            ip: u32::from_le_bytes([10, 0, 0, 1]),
            port: 4661,
            tags: Vec::new(),
        });
    session.server_priorities.push(1);
    let blocked = session.connect_to(0).unwrap_err();
    assert!(blocked.contains("blocked by IP filter"), "{blocked}");

    session.set_config_value("IPFilterEnabled", "False");
    assert!(session.ip_filter.stats().entries == 0);
    assert!(!session.ip_filter.contains("10.0.0.1".parse().unwrap()));
    assert!(!session.render_status().contains("IP filter:"));
    std::fs::write(
        dir.join("ipfilter.dat"),
        "203.0.113.0 - 203.0.113.255 , 100 , updated\n",
    )
    .unwrap();
    let command = session.handle(Command::IpFilter(IpFilterAction::Status));
    assert!(
        command.contains("0 entries") && command.contains("[disabled]"),
        "{command}"
    );
    session.set_config_value("IPFilterEnabled", "True");
    let command = session.handle(Command::IpFilter(IpFilterAction::Reload));
    assert!(session.ip_filter.contains("203.0.113.1".parse().unwrap()));
    assert!(command.contains("1 blocked ranges"), "{command}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn kad_shared_publisher_publishes_sources_and_keywords() {
    let a = KadService::start(NodeId([0x11; 16]), "127.0.0.1:0").unwrap();
    let b = KadService::start(NodeId([0x22; 16]), "127.0.0.1:0").unwrap();
    a.bootstrap(b.local_addr()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && a.status().nodes == 0 {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(a.status().nodes >= 1, "Kad bootstrap failed");

    let file_hash = [0x77; 16];
    let mut shared = SharedFile::new(
        file_hash,
        "Ubuntu Test Image.iso",
        4096,
        PathBuf::from("/tmp/ubuntu-test.iso"),
    );
    shared.comment = "imagen verificada".into();
    shared.rating = 5;
    let mut publisher = KadSharedPublisher::default();
    publisher.publish_if_due(&a, &[shared], 4662, 4672);

    let key = NodeId(file_hash);
    let mut found_sources = false;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let sources = a.lookup_sources(key, Duration::from_secs(2)).unwrap();
        if sources
            .iter()
            .any(|source| source.tcp_port == 4662 && source.udp_port == 4672)
        {
            found_sources = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(found_sources, "published Kad source not found");

    let keyword_key = kad_keyword_node_id("ubuntu");
    let mut found_keyword = false;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let keywords = a
            .lookup_keywords(keyword_key, Duration::from_secs(2))
            .unwrap();
        if keywords.iter().any(|keyword| {
            keyword.file_hash == file_hash
                && keyword.name == "Ubuntu Test Image.iso"
                && keyword.size == 4096
        }) {
            found_keyword = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(found_keyword, "published Kad keyword not found");

    // Already published entries are not immediately re-sent.
    assert_eq!(publisher.source_next.len(), 1);
    assert!(publisher.source_next[&file_hash] > Instant::now());
    assert!(publisher.published_sources.contains(&file_hash));
    assert!(publisher
        .published_keywords
        .contains(&(file_hash, keyword_key.0)));

    let mut found_note = false;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let notes = a.lookup_notes(key, Duration::from_secs(2)).unwrap();
        if notes.iter().any(|note| {
            note.name == "Ubuntu Test Image.iso"
                && note.comment == "imagen verificada"
                && note.rating == 5
                && note.size == 4096
        }) {
            found_note = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(found_note, "published Kad note not found");
    assert!(publisher.published_notes.contains(&file_hash));
}

#[test]
fn disk_space_check_rejects_impossible_download() {
    let dir = unique_path("disk-check");
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    let hash = [0x5A; 16];
    let mut download = Download::new(hash, u64::MAX / 2, Vec::new());
    download.name = "huge.bin".into();
    let error = session
        .check_disk_for(&download, &dir.join("huge.part"))
        .unwrap_err();
    assert!(error.contains("insufficient disk space"), "{error}");
    let small = Download::new(hash, 16, Vec::new());
    assert!(session
        .check_disk_for(&small, &dir.join("small.part"))
        .is_ok());
    session.disk_free_bytes = Some(1234);
    assert!(session.render_status().contains("Disk free:"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn web_snapshot_copy_preserves_telemetry_rows() {
    let mut snapshot = WebState {
        disk_free_bytes: Some(4096),
        reputation: Some(lphant_web::ReputationRow {
            corrupt_bytes: 512,
            banned_peers: 1,
            tracked_peers: 2,
        }),
        ip_filter: Some("7 entries".into()),
        port_forward: Some(lphant_web::PortForwardRow {
            backend: Some("natpmp".into()),
            ..Default::default()
        }),
        startup_diag: lphant_web::StartupDiagRow {
            shared_cache_exact: 1,
            shared_cache_grace: 2,
            shared_cache_miss: 3,
            shared_cache_deferred: 4,
            shared_hash_bytes: 5,
            shared_hash_nanos: 6,
            bt_restore_nanos: 7,
            bt_restore_torrents: 8,
            bt_restore_state: "live=1".into(),
            bt_restore_settled_nanos: 9,
        },
        ..Default::default()
    };
    snapshot.version = "9.9.9".into();
    let mut target = WebState::default();
    copy_snapshot(&mut target, snapshot);
    assert_eq!(target.disk_free_bytes, Some(4096));
    assert_eq!(
        target.reputation.as_ref().map(|row| row.corrupt_bytes),
        Some(512)
    );
    assert_eq!(target.ip_filter.as_deref(), Some("7 entries"));
    assert!(target.port_forward.is_some());
    assert_eq!(target.startup_diag.shared_cache_grace, 2);
    assert_eq!(target.startup_diag.shared_hash_bytes, 5);
    assert_eq!(target.startup_diag.bt_restore_state, "live=1");
}

fn watched_test_torrent(name: &str, data: &[u8]) -> Vec<u8> {
    use std::collections::BTreeMap;
    let mut info = BTreeMap::new();
    info.insert(
        "length".to_string(),
        lphant_bittorrent::Value::int(data.len() as i64),
    );
    info.insert("name".to_string(), lphant_bittorrent::Value::text(name));
    info.insert(
        "piece length".to_string(),
        lphant_bittorrent::Value::int(16_384),
    );
    info.insert(
        "pieces".to_string(),
        lphant_bittorrent::Value::bytes(lphant_bittorrent::sha1(data).to_vec()),
    );
    let mut root = BTreeMap::new();
    root.insert("announce".to_string(), lphant_bittorrent::Value::text(""));
    root.insert("info".to_string(), lphant_bittorrent::Value::dict(info));
    lphant_bittorrent::bencode::encode(&lphant_bittorrent::Value::dict(root))
}

#[test]
fn bt_watch_dir_imports_new_torrents_and_respects_toggles() {
    let dir = unique_path("bt-watch");
    let watch = dir.join("watch");
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&watch).unwrap();
    std::fs::create_dir_all(&downloads).unwrap();
    let torrent = watched_test_torrent("watched.bin", b"watched payload");
    std::fs::write(watch.join("first.torrent"), &torrent).unwrap();

    let mut config = Config::lphant_defaults();
    config.set(
        "BTWatchDir",
        "string",
        Value::String(watch.display().to_string()),
    );
    config.set("BTAutoaddTorrents", "bool", Value::Bool(true));
    config.set("BTAutostartTorrents", "bool", Value::Bool(false));
    let mut session = Session::new(config, Vec::new());
    session.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: downloads.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));
    session.bt_watch_checked_at = Instant::now() - Duration::from_secs(60);
    session.tick();
    let torrents = session.bittorrent.as_ref().unwrap().list();
    assert_eq!(torrents.len(), 1, "{torrents:?}");
    assert_eq!(torrents[0].name.as_deref(), Some("watched.bin"));
    assert_eq!(session.bt_watch_seen.len(), 1);

    // Re-scanning the same unchanged file does not duplicate the torrent.
    session.bt_watch_checked_at = Instant::now() - Duration::from_secs(60);
    session.tick();
    assert_eq!(session.bittorrent.as_ref().unwrap().list().len(), 1);

    // Disabling BTAutoaddTorrents skips new files.
    let mut disabled_config = Config::lphant_defaults();
    disabled_config.set(
        "BTWatchDir",
        "string",
        Value::String(watch.display().to_string()),
    );
    disabled_config.set("BTAutoaddTorrents", "bool", Value::Bool(false));
    disabled_config.set("BTAutostartTorrents", "bool", Value::Bool(true));
    let mut disabled = Session::new(disabled_config, Vec::new());
    disabled.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: downloads.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));
    disabled.bt_watch_checked_at = Instant::now() - Duration::from_secs(60);
    disabled.tick();
    assert!(disabled.bittorrent.as_ref().unwrap().list().is_empty());

    drop(session);
    drop(disabled);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn watch_backoff_grows_to_cap_and_resets() {
    let mut backoff = WatchBackoff::default();
    assert_eq!(backoff.interval(), Duration::from_secs(2));
    backoff.note_unchanged();
    assert_eq!(backoff.interval(), Duration::from_secs(4));
    backoff.note_unchanged();
    assert_eq!(backoff.interval(), Duration::from_secs(8));
    backoff.note_unchanged();
    assert_eq!(backoff.interval(), Duration::from_secs(16));
    backoff.note_unchanged();
    assert_eq!(backoff.interval(), Duration::from_secs(30));
    backoff.note_unchanged();
    assert_eq!(backoff.interval(), Duration::from_secs(30));
    backoff.note_change();
    assert_eq!(backoff.interval(), Duration::from_secs(2));
}

#[test]
fn shared_folders_watch_backs_off_and_resets_on_changes() {
    let dir = unique_path("shared-backoff");
    let shared = dir.join("shared");
    let temp = dir.join("temp");
    std::fs::create_dir_all(&shared).unwrap();
    let data_a = b"first shared file".to_vec();
    let data_b = b"second shared file".to_vec();
    std::fs::write(shared.join("a.bin"), &data_a).unwrap();
    let mut config = Config::new("0.02");
    config.set("TCPPort", "ushort", Value::UShort(0));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    let mut session = Session::new(config, Vec::new());
    session.start_services(&ServiceConfig {
        ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
        ..ServiceConfig::default()
    });

    run_shared_folder_scan(&mut session);
    assert_eq!(
        session.shared_folders_backoff.interval(),
        Duration::from_secs(2)
    );
    run_shared_folder_scan(&mut session);
    assert_eq!(
        session.shared_folders_backoff.interval(),
        Duration::from_secs(4)
    );
    run_shared_folder_scan(&mut session);
    assert_eq!(
        session.shared_folders_backoff.interval(),
        Duration::from_secs(8)
    );

    // Adding a file is detected and resets the polling fallback to 2 s.
    std::fs::write(shared.join("b.bin"), &data_b).unwrap();
    run_shared_folder_scan(&mut session);
    assert_eq!(
        session.shared_folders_backoff.interval(),
        Duration::from_secs(2)
    );
    let names = |session: &Session| {
        let mut names: Vec<String> = session
            .ed2k
            .as_ref()
            .unwrap()
            .shared_files()
            .into_iter()
            .map(|file| file.name)
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        names(&session),
        vec!["a.bin".to_string(), "b.bin".to_string()]
    );

    // Renames and deletions are also detected via the adaptive scan.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::rename(shared.join("b.bin"), shared.join("renamed.bin")).unwrap();
    run_shared_folder_scan(&mut session);
    assert_eq!(
        session.shared_folders_backoff.interval(),
        Duration::from_secs(2)
    );
    assert_eq!(
        names(&session),
        vec!["a.bin".to_string(), "renamed.bin".to_string()]
    );

    std::thread::sleep(Duration::from_millis(20));
    std::fs::remove_file(shared.join("renamed.bin")).unwrap();
    run_shared_folder_scan(&mut session);
    assert_eq!(
        session.shared_folders_backoff.interval(),
        Duration::from_secs(2)
    );
    assert_eq!(names(&session), vec!["a.bin".to_string()]);

    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bt_watch_dir_backoff_detects_add_change_rename_and_remove() {
    let dir = unique_path("bt-watch-backoff");
    let watch = dir.join("watch");
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&watch).unwrap();
    std::fs::create_dir_all(&downloads).unwrap();
    let torrent = watched_test_torrent("watched.bin", b"watched payload");
    let mut config = Config::lphant_defaults();
    config.set(
        "BTWatchDir",
        "string",
        Value::String(watch.display().to_string()),
    );
    config.set("BTAutoaddTorrents", "bool", Value::Bool(true));
    config.set("BTAutostartTorrents", "bool", Value::Bool(false));
    let mut session = Session::new(config, Vec::new());
    session.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: downloads.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));

    let force_tick = |session: &mut Session| {
        session.bt_watch_checked_at = Instant::now() - Duration::from_secs(60);
        session.tick();
    };

    force_tick(&mut session);
    assert_eq!(session.bt_watch_backoff.interval(), Duration::from_secs(4));
    force_tick(&mut session);
    assert_eq!(session.bt_watch_backoff.interval(), Duration::from_secs(8));

    let first = watch.join("first.torrent");
    std::fs::write(&first, &torrent).unwrap();
    force_tick(&mut session);
    assert_eq!(session.bt_watch_backoff.interval(), Duration::from_secs(2));
    assert_eq!(session.bittorrent.as_ref().unwrap().list().len(), 1);
    assert!(session.bt_watch_seen.contains_key(&first));

    force_tick(&mut session);
    assert_eq!(session.bt_watch_backoff.interval(), Duration::from_secs(4));

    let renamed = watch.join("renamed.torrent");
    std::fs::rename(&first, &renamed).unwrap();
    force_tick(&mut session);
    assert_eq!(session.bt_watch_backoff.interval(), Duration::from_secs(2));
    assert!(!session.bt_watch_seen.contains_key(&first));
    assert!(session.bt_watch_seen.contains_key(&renamed));

    std::fs::remove_file(&renamed).unwrap();
    force_tick(&mut session);
    assert_eq!(session.bt_watch_backoff.interval(), Duration::from_secs(2));
    assert!(session.bt_watch_seen.is_empty());

    drop(session);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn alt_speed_schedule_parses_and_activates_window() {
    assert_eq!(parse_schedule_minutes("00:00"), Some(0));
    assert_eq!(parse_schedule_minutes("07:30"), Some(450));
    assert_eq!(parse_schedule_minutes("24:00"), Some(1440));
    assert_eq!(parse_schedule_minutes("24:01"), None);
    assert_eq!(parse_schedule_minutes("7"), None);
    assert_eq!(parse_schedule_days("weekdays"), Some(0b0001_1111));
    assert_eq!(parse_schedule_days("Sat,Sun"), Some(0b0110_0000));
    assert_eq!(parse_schedule_days("Funday"), None);
    assert_eq!(parse_schedule_days(""), None);

    let daytime = parse_schedule_window("08:00", "18:00", "Mon,Tue,Wed,Thu,Fri").unwrap();
    let monday_noon = LocalClock {
        weekday: 0,
        minutes: 12 * 60,
    };
    let monday_early = LocalClock {
        weekday: 0,
        minutes: 7 * 60,
    };
    let saturday_noon = LocalClock {
        weekday: 5,
        minutes: 12 * 60,
    };
    assert!(schedule_window_active(daytime, monday_noon));
    assert!(!schedule_window_active(daytime, monday_early));
    assert!(!schedule_window_active(daytime, saturday_noon));

    // Overnight Friday 23:00 -> Saturday 06:00 includes Friday's selected
    // day after midnight in Saturday's early hours.
    let overnight = parse_schedule_window("23:00", "06:00", "Fri").unwrap();
    let friday_late = LocalClock {
        weekday: 4,
        minutes: 23 * 60 + 30,
    };
    let saturday_early = LocalClock {
        weekday: 5,
        minutes: 5 * 60,
    };
    let saturday_late = LocalClock {
        weekday: 5,
        minutes: 23 * 60 + 30,
    };
    assert!(schedule_window_active(overnight, friday_late));
    assert!(schedule_window_active(overnight, saturday_early));
    assert!(!schedule_window_active(overnight, saturday_late));

    let mut config = Config::lphant_defaults();
    config.set("AltSpeedEnabled", "bool", Value::Bool(true));
    config.set("AltDownloadRate", "float", Value::Float(10.0));
    config.set("AltUploadRate", "float", Value::Float(20.0));
    config.set("AltScheduleStart", "string", Value::String("08:00".into()));
    config.set("AltScheduleEnd", "string", Value::String("18:00".into()));
    config.set("AltScheduleDays", "string", Value::String("Mon".into()));
    assert_eq!(
        RateControl::limits_at(&config, Some(monday_noon)),
        (Some(10 * 1024), Some(20 * 1024), true)
    );
    assert_eq!(
        RateControl::limits_at(&config, Some(monday_early)),
        (Some(55 * 1024), Some(1024 * 1024), false)
    );
    config.set("AltSpeedEnabled", "bool", Value::Bool(false));
    assert_eq!(
        RateControl::limits_at(&config, Some(monday_noon)),
        (Some(55 * 1024), Some(1024 * 1024), false)
    );

    let mut session = Session::new(config, Vec::new());
    session
        .config
        .set("AltSpeedEnabled", "bool", Value::Bool(true));
    let status = session.render_status();
    assert!(status.contains("Alt speeds: active") || status.contains("Alt speeds: inactive"));
}

#[test]
fn file_comments_ratings_and_alternative_names_update_and_render() {
    let mut session = Session::new(Config::new("0.02"), Vec::new());
    session.add_link(&sample_link("info.bin", 0x22, 20));
    assert_eq!(session.downloads.len(), 1);
    session.set_search_results(vec![match_search_item("alt-info.bin", 20, [0x22; 16])]);
    session
        .kad_search_results
        .push(KadKeyword::new([0x22; 16], "kad-info.bin", 20));

    let names = session.handle(Command::FileNames { index: 0 });
    assert!(names.contains("info.bin"), "{names}");
    assert!(names.contains("alt-info.bin"), "{names}");
    assert!(names.contains("kad-info.bin"), "{names}");

    let output = session.set_file_comment(0, "muy bueno".into());
    assert!(output.contains("muy bueno"), "{output}");
    let output = session.set_file_rating(0, 4);
    assert!(output.contains("4/5"), "{output}");
    let comments = session.handle(Command::FileComments { index: 0 });
    assert!(comments.contains("Rating: 4/5"), "{comments}");
    assert!(comments.contains("Comment: muy bueno"), "{comments}");
    assert!(session.set_file_rating(0, 9).contains("between 0 and 5"));
    assert!(session
        .render_file_comments(9)
        .contains("invalid file index"));

    assert_eq!(
        crate::command::parse("setcomment 0 hola mundo").unwrap(),
        Command::SetFileComment {
            index: 0,
            comment: "hola mundo".into(),
        }
    );
    assert_eq!(
        crate::command::parse("setrating 0 5").unwrap(),
        Command::SetFileRating {
            index: 0,
            rating: 5
        }
    );
    assert!(crate::command::parse("setrating 0 6").is_err());
}

#[test]
fn file_notes_persist_and_restore_with_downloads() {
    let dir = unique_path("notes-persist");
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.xml");
    let temp = dir.join("temp");
    let mut config = Config::lphant_defaults();
    config.set("AutoReconnectKad", "bool", Value::Bool(false));
    config.set("AutoReconnect", "bool", Value::Bool(false));
    config.set(
        "TempFolders",
        "string[]",
        Value::StringArray(vec![temp.display().to_string()]),
    );
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![dir.join("shared").display().to_string()]),
    );
    config.write_file(&config_path).unwrap();

    let mut session = Session::load(Some(&config_path), None);
    session.add_link(&sample_link("noted.bin", 0x44, 100));
    assert!(session
        .set_file_comment(0, "nota local".into())
        .contains("nota local"));
    assert!(session.set_file_rating(0, 4).contains("4/5"));
    let hash = [0x44; 16];
    assert_eq!(
        session.file_notes.get(&hash).map(|note| note.rating),
        Some(4)
    );
    assert!(dir.join("file_notes.state").exists());
    drop(session);

    let restored = Session::load(Some(&config_path), None);
    assert_eq!(restored.downloads.len(), 1);
    assert_eq!(restored.downloads.get(0).unwrap().comment, "nota local");
    assert_eq!(restored.downloads.get(0).unwrap().rating, 4);
    assert_eq!(
        restored
            .file_notes
            .get(&hash)
            .map(|note| note.comment.as_str()),
        Some("nota local")
    );
    assert!(decode_file_notes(b"garbage").is_none());

    // Clearing both fields removes the persistent note.
    let mut cleared = restored;
    cleared.set_file_comment(0, String::new());
    cleared.set_file_rating(0, 0);
    assert!(!cleared.file_notes.contains_key(&hash));
    drop(cleared);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn bt_copy_to_incoming_copies_finished_torrent_only_when_enabled() {
    let dir = unique_path("bt-copy-incoming");
    let downloads = dir.join("downloads");
    let shared = dir.join("shared");
    std::fs::create_dir_all(&downloads).unwrap();
    std::fs::create_dir_all(&shared).unwrap();
    let data = b"copy me to incoming";
    let source = downloads.join("copied.bin");
    std::fs::write(&source, data).unwrap();
    let torrent = watched_test_torrent("copied.bin", data);

    let mut config = Config::lphant_defaults();
    config.set("AutoReconnectKad", "bool", Value::Bool(false));
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    config.set("BTCopyToIncoming", "bool", Value::Bool(false));
    let mut session = Session::new(config, Vec::new());
    session.bt_download_dir = Some(downloads.clone());
    session.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: downloads.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));
    let id = session
        .bittorrent
        .as_ref()
        .unwrap()
        .add_torrent_file(torrent)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if session
            .bittorrent
            .as_ref()
            .unwrap()
            .get(id)
            .is_some_and(|torrent| torrent.finished)
        {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(session
        .bittorrent
        .as_ref()
        .unwrap()
        .get(id)
        .is_some_and(|torrent| torrent.finished));

    session.poll_bt_copy_to_incoming();
    assert!(!shared.join("copied.bin").exists());
    assert!(session.bt_copied.is_empty());

    session
        .config
        .set("BTCopyToIncoming", "bool", Value::Bool(true));
    session.poll_bt_copy_to_incoming();
    assert_eq!(std::fs::read(shared.join("copied.bin")).unwrap(), data);
    assert_eq!(session.bt_copied.len(), 1);

    drop(session);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn bt_seed_idle_timeout_pauses_inactive_finished_torrents() {
    let dir = unique_path("bt-seed-idle");
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let data = b"idle seed timeout payload";
    std::fs::write(downloads.join("idle.bin"), data).unwrap();
    let torrent = watched_test_torrent("idle.bin", data);

    let mut config = Config::lphant_defaults();
    config.set("AutoReconnectKad", "bool", Value::Bool(false));
    config.set("BTSeedIdleTimeout", "int", Value::Int(1));
    let mut session = Session::new(config, Vec::new());
    session.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: downloads.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));
    let id = session
        .bittorrent
        .as_ref()
        .unwrap()
        .add_torrent_file(torrent)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if session
            .bittorrent
            .as_ref()
            .unwrap()
            .get(id)
            .is_some_and(|torrent| torrent.finished && torrent.state == "live")
        {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let torrent = session.bittorrent.as_ref().unwrap().get(id).unwrap();
    assert!(torrent.finished && torrent.state == "live", "{torrent:?}");

    // Timeout 0 disables enforcement.
    session
        .config
        .set("BTSeedIdleTimeout", "int", Value::Int(0));
    session.bt_seed_idle.insert(
        torrent.info_hash.clone(),
        (
            Instant::now() - Duration::from_secs(120),
            torrent.uploaded_bytes,
        ),
    );
    session.enforce_bt_seed_idle();
    assert_eq!(
        session.bittorrent.as_ref().unwrap().get(id).unwrap().state,
        "live"
    );

    // A one-minute timeout with no upload activity pauses the seed.
    session
        .config
        .set("BTSeedIdleTimeout", "int", Value::Int(1));
    session.bt_seed_idle.insert(
        torrent.info_hash.clone(),
        (
            Instant::now() - Duration::from_secs(61),
            torrent.uploaded_bytes,
        ),
    );
    session.enforce_bt_seed_idle();
    assert_eq!(
        session.bittorrent.as_ref().unwrap().get(id).unwrap().state,
        "paused"
    );
    assert!(session.bt_seed_idle.is_empty());

    drop(session);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn bt_completed_script_runs_once_per_finished_torrent() {
    use std::os::unix::fs::PermissionsExt;
    let dir = unique_path("bt-script");
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let marker = dir.join("marker.txt");
    let script = dir.join("done.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s|%s\\n' \"$1\" \"$2\" >> '{}'\n",
            marker.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let data = b"scripted torrent";
    std::fs::write(downloads.join("scripted.bin"), data).unwrap();
    let torrent = watched_test_torrent("scripted.bin", data);

    let mut config = Config::lphant_defaults();
    config.set("AutoReconnectKad", "bool", Value::Bool(false));
    config.set(
        "BTCompletedScript",
        "string",
        Value::String(script.display().to_string()),
    );
    let mut session = Session::new(config, Vec::new());
    session.bt_download_dir = Some(downloads.clone());
    session.bittorrent = Some(Arc::new(
        BtSession::new(BtConfig {
            download_dir: downloads.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    ));
    let id = session
        .bittorrent
        .as_ref()
        .unwrap()
        .add_torrent_file(torrent)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if session
            .bittorrent
            .as_ref()
            .unwrap()
            .get(id)
            .is_some_and(|torrent| torrent.finished)
        {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let info_hash = session
        .bittorrent
        .as_ref()
        .unwrap()
        .get(id)
        .unwrap()
        .info_hash;
    session.poll_bt_completed_scripts();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && !marker.exists() {
        thread::sleep(Duration::from_millis(20));
    }
    let first = std::fs::read_to_string(&marker).unwrap();
    assert_eq!(first.lines().count(), 1, "script should run once: {first}");
    assert!(first.contains("scripted.bin"), "{first}");
    assert!(first.contains(&info_hash), "{first}");
    session.poll_bt_completed_scripts();
    thread::sleep(Duration::from_millis(100));
    let second = std::fs::read_to_string(&marker).unwrap();
    assert_eq!(second, first);

    // BTAutostartTorrents=false adds manually via `bt add` in paused state.
    let paused_torrent = watched_test_torrent("paused.bin", b"paused payload");
    let paused_path = dir.join("paused.torrent");
    std::fs::write(&paused_path, paused_torrent).unwrap();
    session
        .config
        .set("BTAutostartTorrents", "bool", Value::Bool(false));
    let output = session.handle(Command::BitTorrent(BtAction::Add(
        paused_path.display().to_string(),
    )));
    assert!(output.contains("added torrent"), "{output}");
    let paused = session
        .bittorrent
        .as_ref()
        .unwrap()
        .list()
        .into_iter()
        .find(|torrent| torrent.name.as_deref() == Some("paused.bin"))
        .unwrap();
    assert_ne!(paused.state, "live");

    drop(session);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn bt_tick_uses_a_single_snapshot_for_all_subsystems_and_web() {
    use std::os::unix::fs::PermissionsExt;
    let dir = unique_path("bt-tick-snapshot");
    let downloads = dir.join("downloads");
    let shared = dir.join("shared");
    std::fs::create_dir_all(&downloads).unwrap();
    std::fs::create_dir_all(&shared).unwrap();
    let data = b"single snapshot tick payload";
    let source = downloads.join("snap.bin");
    std::fs::write(&source, data).unwrap();
    let torrent = watched_test_torrent("snap.bin", data);
    let script = dir.join("done.sh");
    let marker = dir.join("done.marker");
    std::fs::write(&script, format!("#!/bin/sh\n: > '{}'\n", marker.display())).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut config = Config::lphant_defaults();
    config.set("AutoReconnectKad", "bool", Value::Bool(false));
    config.set(
        "SharedFolders",
        "string[]",
        Value::StringArray(vec![shared.display().to_string()]),
    );
    config.set("BTCopyToIncoming", "bool", Value::Bool(true));
    config.set("BTSeedIdleTimeout", "int", Value::Int(1));
    config.set("BTSeedRatio", "int", Value::Int(200));
    config.set(
        "BTCompletedScript",
        "string",
        Value::String(script.display().to_string()),
    );
    let mut session = Session::new(config, Vec::new());
    session.bt_download_dir = Some(downloads.clone());
    // A completed eDonkey download exercises shared-row BT upload lookup too.
    let mut completed = Download::new([0x59; 16], data.len() as u64, vec![[0x59; 16]]);
    completed.name = "snap.bin".into();
    completed.receive(0, data.len() as u64);
    session.downloads.add(completed);
    let bt = Arc::new(
        BtSession::new(BtConfig {
            download_dir: downloads.clone(),
            disable_trackers: true,
            ..BtConfig::default()
        })
        .unwrap(),
    );
    session.bittorrent = Some(Arc::clone(&bt));
    let id = bt.add_torrent_file(torrent).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if bt
            .get(id)
            .is_some_and(|torrent| torrent.finished && torrent.state == "live")
        {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(bt
        .get(id)
        .is_some_and(|torrent| torrent.finished && torrent.state == "live"));
    session.start_web(0, None).unwrap();

    // Snapshot view is injected once and reused even by web/tracker rows.
    let mut synthetic = sample_bt_torrent();
    synthetic.id = 77;
    synthetic.name = Some("synthetic.bin".into());
    let before_synthetic = bt.list_calls();
    let synthetic_state = session.web_snapshot_with_bt(std::slice::from_ref(&synthetic));
    assert_eq!(synthetic_state.bittorrent.len(), 1);
    assert_eq!(synthetic_state.bittorrent[0].id, 77);
    assert_eq!(synthetic_state.bittorrent[0].name, "synthetic.bin");
    assert_eq!(bt.list_calls(), before_synthetic);

    let before_tick = bt.list_calls();
    session.tick();
    assert_eq!(
        bt.list_calls(),
        before_tick + 1,
        "tick must take exactly one BitTorrent list snapshot"
    );
    {
        let state = session.web_state.as_ref().unwrap().read().unwrap();
        assert_eq!(state.bittorrent.len(), 1);
        assert_eq!(state.bittorrent[0].id, id);
        assert_eq!(state.bittorrent[0].name, "snap.bin");
    }
    assert!(session
        .bt_uploaded_totals
        .contains_key(&bt.get(id).unwrap().info_hash));
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && !marker.exists() {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        marker.exists(),
        "completion script should run from tick snapshot"
    );

    drop(session);
    drop(bt);
    std::fs::remove_dir_all(dir).ok();
}
