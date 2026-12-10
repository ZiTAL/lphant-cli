//! CLI session state and command rendering.
//!
//! Wires the parsed commands to the working pieces: `config.xml`,
//! `server.met`, server login and search (blocking TCP).

use std::fmt::Write as _;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lphant_core::config::{Config, Value};
use lphant_core::partfile::PartFileStore;
use lphant_ed2k::download::DownloadQueue;
use lphant_ed2k::downloader::download_from_peer;
use lphant_ed2k::servermet::{parse_server_met, ServerMetEntry};
use lphant_ed2k::{
    CreditLedger, Download, IdChange, LoginRequest, SearchResultItem, ServerCommand,
    ServerConnection, ServerIdent, UploadQueue,
};

use crate::command::{help_text, Command, FilesFilter};

pub struct Session {
    pub config: Config,
    pub servers: Vec<ServerMetEntry>,
    pub downloads: DownloadQueue,
    pub uploads: UploadQueue,
    pub credits: CreditLedger,
    /// Directory holding the persisted download queue (`NNN.part` +
    /// `NNN.part.met` pairs); `None` disables queue persistence.
    pub download_dir: Option<PathBuf>,
    connection: Option<ServerConnection>,
    search_results: Vec<SearchResultItem>,
}

impl Session {
    pub fn new(config: Config, servers: Vec<ServerMetEntry>) -> Self {
        Self {
            config,
            servers,
            downloads: DownloadQueue::new(),
            uploads: UploadQueue::new(4),
            credits: CreditLedger::default(),
            download_dir: None,
            connection: None,
            search_results: Vec::new(),
        }
    }

    pub fn load(config_path: Option<&Path>, server_met_path: Option<&Path>) -> Self {
        Self::load_with_download_dir(config_path, server_met_path, None)
    }

    /// Like [`Self::load`], but also restores the download queue persisted
    /// in `download_dir` (if any) so [`Self::persist_downloads`] can save
    /// it back there on shutdown.
    pub fn load_with_download_dir(
        config_path: Option<&Path>,
        server_met_path: Option<&Path>,
        download_dir: Option<&Path>,
    ) -> Self {
        let config = config_path
            .and_then(|path| Config::parse_file(path).ok())
            .unwrap_or_else(|| Config::new("0.02"));

        let servers = server_met_path
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| parse_server_met(&bytes).ok())
            .unwrap_or_default();

        let mut session = Self::new(config, servers);
        if let Some(dir) = download_dir {
            session.download_dir = Some(dir.to_path_buf());
            if let Ok(queue) = DownloadQueue::load_from_dir(dir) {
                session.downloads = queue;
            }
        }
        session
    }

    /// Saves the download queue (`.met` + `.part`) into `download_dir`,
    /// if one was configured. A no-op otherwise.
    pub fn persist_downloads(&self) -> Result<(), String> {
        match &self.download_dir {
            None => Ok(()),
            Some(dir) => self
                .downloads
                .save_to_dir(dir, now_secs())
                .map_err(|error| error.to_string()),
        }
    }

    pub fn handle(&mut self, command: Command) -> String {
        match command {
            Command::Exit | Command::Empty => String::new(),
            Command::Help => help_text().to_string(),
            Command::Config => self.render_config(),
            Command::Status => self.render_status(),
            Command::Servers { limit } => self.render_servers(limit),
            Command::Connect { index } => match self.connect_to(index.unwrap_or(0)) {
                Ok(message) => message,
                Err(error) => format!("connect: {error}\n"),
            },
            Command::Search { query } => match self.search(&query) {
                Ok(results) => self.render_results(&results),
                Err(error) => format!("search: {error}\n"),
            },
            Command::Download { index } => match self.download(index) {
                Ok(message) => message,
                Err(error) => format!("download: {error}\n"),
            },
            Command::Files(filter) => self.render_files(filter),
            Command::Uploads => self.render_uploads(),
            other => format!("not implemented yet: {other:?}\n"),
        }
    }

    pub fn connect_to(&mut self, index: usize) -> Result<String, String> {
        let server = self
            .servers
            .get(index)
            .ok_or_else(|| "invalid server index".to_string())?;

        let address = SocketAddrV4::new(Ipv4Addr::from(server.ip.to_le_bytes()), server.port);
        let mut connection =
            ServerConnection::connect(address).map_err(|error| error.to_string())?;
        let _ = connection.set_read_timeout(Some(Duration::from_secs(5)));
        connection
            .login(&LoginRequest::new([0u8; 16], 0, 4662, "lphant-engine"))
            .map_err(|error| error.to_string())?;

        let mut id = None;
        let mut name = None;
        for _ in 0..8 {
            let packet = connection.recv().map_err(|error| error.to_string())?;
            if packet.command == ServerCommand::IDChange as u8 {
                id = IdChange::parse(&packet.payload)
                    .ok()
                    .map(|change| change.id);
                break;
            }
            if packet.command == ServerCommand::ServerIdent as u8 {
                name = ServerIdent::parse(&packet.payload)
                    .ok()
                    .map(|ident| ident.name);
            }
        }

        self.connection = Some(connection);
        Ok(format!(
            "Connected to {} (ID {:?})\n",
            name.unwrap_or_else(|| "server".to_string()),
            id
        ))
    }

    pub fn search(&mut self, query: &str) -> Result<Vec<SearchResultItem>, String> {
        let connection = self
            .connection
            .as_mut()
            .ok_or_else(|| "not connected".to_string())?;

        connection
            .search(query)
            .map_err(|error| error.to_string())?;

        let mut results = Vec::new();
        loop {
            match connection.recv() {
                Ok(packet) if packet.command == ServerCommand::SearchResult as u8 => {
                    results.extend(
                        SearchResultItem::parse_all(&packet.payload)
                            .map_err(|error| error.to_string())?,
                    );
                }
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::UnexpectedEof
                            | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    break;
                }
                Err(error) => return Err(error.to_string()),
            }
        }

        self.search_results = results.clone();
        Ok(results)
    }

    pub fn set_search_results(&mut self, results: Vec<SearchResultItem>) {
        self.search_results = results;
    }

    pub fn download(&mut self, index: usize) -> Result<String, String> {
        let item = self
            .search_results
            .get(index)
            .cloned()
            .ok_or_else(|| "invalid search result index".to_string())?;
        let mut download =
            Download::from_search(&item).ok_or_else(|| "search result has no size".to_string())?;

        let address = SocketAddrV4::new(Ipv4Addr::from(item.ip.to_le_bytes()), item.port);
        let mut connection =
            ServerConnection::connect(address).map_err(|error| error.to_string())?;
        let _ = connection.set_read_timeout(Some(Duration::from_secs(10)));

        let path = match &self.download_dir {
            Some(dir) => self
                .downloads
                .store_path_for(dir, &download)
                .map_err(|error| error.to_string())?,
            None => std::env::temp_dir().join(format!("lphant-{}.part", hex(&download.file_hash))),
        };
        let mut store = PartFileStore::open(&path).map_err(|error| error.to_string())?;
        let fetched = download_from_peer(&mut connection, &mut download, &mut store)
            .map_err(|error| error.to_string())?;
        let complete = download.is_complete();
        self.downloads.add(download);
        self.persist_downloads()?;

        Ok(format!(
            "downloaded {fetched} chunk(s) from {address} (complete: {complete})\n"
        ))
    }

    pub fn render_files(&self, filter: FilesFilter) -> String {
        if self.downloads.is_empty() {
            return "no files\n".to_string();
        }

        let mut out = String::new();
        for (index, download) in self.downloads.iter().enumerate() {
            if filter.started_only && download.is_complete() {
                continue;
            }
            if filter.stopped_only && !download.is_complete() {
                continue;
            }
            let _ = writeln!(
                out,
                "{index:>4}: {} {}/{}",
                download.name,
                download.progress_bytes(),
                download.size
            );
        }
        out
    }

    pub fn render_uploads(&self) -> String {
        if self.uploads.is_empty() {
            return "no uploads\n".to_string();
        }

        let mut out = String::new();
        for (index, slot) in self.uploads.active().iter().enumerate() {
            let _ = writeln!(
                out,
                "{index:>4}: {} requested={} granted={} uploading",
                slot.peer.user_name, slot.peer.requested, slot.granted
            );
        }
        let active = self.uploads.active().len();
        for (index, peer) in self.uploads.waiting().iter().enumerate() {
            let _ = writeln!(
                out,
                "{:>4}: {} requested={} granted=0 waiting",
                active + index,
                peer.user_name,
                peer.requested
            );
        }
        out
    }

    pub fn render_config(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "lphant config");
        for property in &self.config.properties {
            let _ = writeln!(out, "{} = {}", property.key, format_value(&property.value));
        }
        out
    }

    pub fn render_status(&self) -> String {
        format!(
            "Connected to: Not Connected (Files: {} Users: 0)\n\
             HighID: False\n\
             Downloaded:0(Webcache: 0)\n\
             Uploaded:{}\n\
             Avg. Down speed:0\n\
             Download Speed:0\n\
             Upload Speed:0\n\
             Connections:0\n",
            self.downloads.len(),
            self.credits.uploaded
        )
    }

    pub fn render_servers(&self, limit: Option<usize>) -> String {
        if self.servers.is_empty() {
            return "No servers loaded (pass --server-met PATH)\n".to_string();
        }

        let limit = limit.unwrap_or(20).min(self.servers.len());
        let mut out = String::new();
        for (index, server) in self.servers.iter().take(limit).enumerate() {
            let name = server.name().unwrap_or("(unnamed)");
            let users = server
                .users()
                .map(|value| value.to_string())
                .unwrap_or_default();
            let files = server
                .files()
                .map(|value| value.to_string())
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{index:>4}: {name} ({ip}:{port}) users={users} files={files}",
                ip = format_ip(server.ip),
                port = server.port
            );
        }
        out
    }

    pub fn render_results(&self, results: &[SearchResultItem]) -> String {
        if results.is_empty() {
            return "no results\n".to_string();
        }

        let mut out = String::new();
        for (index, item) in results.iter().enumerate() {
            let _ = writeln!(
                out,
                "{index:>4}: {} ({} bytes) sources={}",
                item.name().unwrap_or("(unnamed)"),
                item.size().unwrap_or(0),
                item.sources().unwrap_or(0)
            );
        }
        out
    }

    pub fn last_search_results(&self) -> &[SearchResultItem] {
        &self.search_results
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn now_secs() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs().min(u32::MAX as u64) as u32)
        .unwrap_or(0)
}

fn format_value(value: &Value) -> String {
    match value {
        Value::Bool(value) => if *value { "True" } else { "False" }.to_string(),
        Value::Int(value) => value.to_string(),
        Value::UInt(value) => value.to_string(),
        Value::Short(value) => value.to_string(),
        Value::UShort(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
        Value::String(value) => value.clone(),
        Value::StringArray(values) => values.join(", "),
    }
}

fn format_ip(ip: u32) -> String {
    let bytes = ip.to_le_bytes();
    format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3])
}

#[cfg(test)]
mod tests {
    use super::*;
    use lphant_core::md4::md4;
    use lphant_ed2k::{
        BlockRequest, ClientCommand, FileStatus, Packet, SendingPart, Tag, TagId, TagValue,
        UploadPeer,
    };
    use std::net::TcpListener;
    use std::thread;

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
    fn renders_uploads_queue() {
        let mut session = Session::new(Config::new("0.02"), Vec::new());
        assert_eq!(session.handle(Command::Uploads), "no uploads\n");
        assert_eq!(session.render_uploads(), "no uploads\n");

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
        assert!(rendered.contains("0: peer-1 requested=1000 granted=250 uploading"));
        assert!(rendered.contains("1: peer-2 requested=5000 granted=0 waiting"));
        assert_eq!(session.handle(Command::Uploads), rendered);
        assert!(session.render_status().contains("Uploaded:250"));
    }

    #[test]
    fn formats_ip_little_endian() {
        assert_eq!(format_ip(0xC3F5_F4F3_u32.swap_bytes()), "195.245.244.243");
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
    fn download_from_mock_peer() {
        let data: Vec<u8> = (0..10_000).map(|i| (i * 13 + 3) as u8).collect();
        let hash = md4(&data);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _request = Packet::read(&mut stream).unwrap();

            FileStatus {
                file_hash: Some(hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();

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
        session.set_search_results(vec![item]);

        let message = session.download(0).unwrap();
        assert!(message.contains("complete: true"));
        assert_eq!(session.downloads.len(), 1);
        assert!(session.downloads.get(0).unwrap().is_complete());
        assert_eq!(session.downloads.get(0).unwrap().name, "file.bin");

        peer.join().unwrap();
    }

    #[test]
    fn persists_and_restores_download_queue() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "lphant-session-queue-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));

        let mut download = Download::new([0xAB; 16], 1_000, vec![[0xCD; 16]]);
        download.name = "saved.bin".to_string();
        download.receive(100, 200);

        let mut session = Session::new(Config::new("0.02"), Vec::new());
        session.download_dir = Some(dir.clone());
        session.downloads.add(download);
        session.persist_downloads().unwrap();

        assert!(dir.join("001.part").exists());
        assert!(dir.join("001.part.met").exists());

        // A fresh session loading the same directory restores the queue
        // with gaps and hashes intact.
        let restored = Session::load_with_download_dir(None, None, Some(&dir));
        assert_eq!(restored.download_dir.as_deref(), Some(dir.as_path()));
        assert_eq!(restored.downloads.len(), 1);
        let restored_download = restored.downloads.get(0).unwrap();
        assert_eq!(restored_download.name, "saved.bin");
        assert_eq!(restored_download.chunk_hashes, vec![[0xCD; 16]]);
        assert_eq!(restored_download.gaps.ranges(), &[(0, 100), (200, 1_000)]);
        assert!(restored
            .render_files(FilesFilter::default())
            .contains("saved.bin"));

        // Without a download directory, persisting is a no-op.
        let ephemeral = Session::new(Config::new("0.02"), Vec::new());
        assert!(ephemeral.persist_downloads().is_ok());

        std::fs::remove_dir_all(&dir).ok();
    }
}
