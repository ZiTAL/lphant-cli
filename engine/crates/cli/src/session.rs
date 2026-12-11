//! CLI session state and command rendering.
//!
//! Wires the parsed commands to the working pieces: `config.xml`,
//! `server.met`, server login and search (blocking TCP).

use std::fmt::Write as _;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lphant_bittorrent::{BtConfig, BtSession};
use lphant_core::config::{Config, Value};
use lphant_core::partfile::PartFileStore;
use lphant_ed2k::download::DownloadQueue;
use lphant_ed2k::downloader::download_from_peer;
use lphant_ed2k::servermet::{parse_server_met, ServerMetEntry};
use lphant_ed2k::{
    CreditLedger, Download, IdChange, LoginRequest, SearchResultItem, ServerCommand,
    ServerConnection, ServerIdent, UploadQueue,
};
use lphant_kad::{KadService, KadSource, KadValue, NodeId};
use lphant_web::{BtRow, DownloadRow, KadRow, ServerRow, UploadRow, WebServer, WebState};

use crate::command::{help_text, BtAction, Command, FilesFilter, KadAction};

/// Network services started by the engine.
#[derive(Debug, Clone, Default)]
pub struct ServiceConfig {
    /// Kademlia UDP port (`None` = decide from config).
    pub kad_port: Option<u16>,
    /// BitTorrent TCP listen port (`None` = decide from config).
    pub bt_port: Option<u16>,
    /// BitTorrent download folder (defaults to `--download-dir` or `.`).
    pub bt_dir: Option<PathBuf>,
    /// Web interface port (`None` = decide from config).
    pub web_port: Option<u16>,
    /// Web interface password (`None` = no login).
    pub web_password: Option<String>,
}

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
    pub kad: Option<Arc<KadService>>,
    pub kad_error: Option<String>,
    pub bittorrent: Option<Arc<BtSession>>,
    pub bt_error: Option<String>,
    pub web_state: Option<Arc<RwLock<WebState>>>,
    pub web_addr: Option<SocketAddr>,
    pub web_error: Option<String>,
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
            kad: None,
            kad_error: None,
            bittorrent: None,
            bt_error: None,
            web_state: None,
            web_addr: None,
            web_error: None,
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
        Self::load_with_services(
            config_path,
            server_met_path,
            download_dir,
            &ServiceConfig::default(),
        )
    }

    /// Loads state and starts the network services enabled by `services`
    /// (or by the loaded `config.xml`).
    pub fn load_with_services(
        config_path: Option<&Path>,
        server_met_path: Option<&Path>,
        download_dir: Option<&Path>,
        services: &ServiceConfig,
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
        session.start_services(services);
        session
    }

    /// Starts Kad and/or BitTorrent. Failures are recorded in
    /// `kad_error`/`bt_error` and reported by `kad status`/`bt list`
    /// instead of preventing the engine from running.
    pub fn start_services(&mut self, services: &ServiceConfig) {
        let kad_port = services.kad_port.or_else(|| {
            let configured = self.config.get_bool("AutoReconnectKad").unwrap_or(false)
                || self
                    .config
                    .get_string("KadID")
                    .map(|id| !id.is_empty())
                    .unwrap_or(false);
            if configured {
                self.config.get_ushort("UDPPort").or(Some(4672))
            } else {
                None
            }
        });
        if let Some(port) = kad_port {
            let id = self.local_kad_id();
            match KadService::start(id, SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)) {
                Ok(service) => self.kad = Some(Arc::new(service)),
                Err(error) => self.kad_error = Some(format!("bind udp {port}: {error}")),
            }
        }

        let bt_enabled = services.bt_port.is_some()
            || services.bt_dir.is_some()
            || self.config.get_bool("BitTorrentEnabled").unwrap_or(false);
        if bt_enabled {
            let port = services
                .bt_port
                .or_else(|| self.config.get_ushort("TCPPort"))
                .filter(|port| *port != 0);
            let dir = services
                .bt_dir
                .clone()
                .or_else(|| self.download_dir.clone())
                .unwrap_or_else(|| PathBuf::from("."));
            let bt_config = BtConfig {
                download_dir: dir,
                listen_port: port,
                enable_dht: true,
                ..BtConfig::default()
            };
            match BtSession::new(bt_config) {
                Ok(session) => self.bittorrent = Some(Arc::new(session)),
                Err(error) => self.bt_error = Some(error.to_string()),
            }
        }

        let web_port = services.web_port.or_else(|| {
            if self.config.get_bool("WebInterfaceEnabled").unwrap_or(false) {
                self.config
                    .get_ushort("WebInterfacePort")
                    .filter(|port| *port != 0)
            } else {
                None
            }
        });
        if let Some(port) = web_port {
            if let Err(error) = self.start_web(port, services.web_password.clone()) {
                self.web_error = Some(format!("bind tcp {port}: {error}"));
            }
        }
    }

    /// Binds the web front-end, seeds it with the current state and starts
    /// its accept loop plus a one-second Kad/BitTorrent refresher.
    pub fn start_web(&mut self, port: u16, password: Option<String>) -> io::Result<()> {
        let server = WebServer::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))?;
        let addr = server.local_addr()?;
        let state = server.state();
        {
            let mut guard = state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            copy_snapshot(&mut guard, self.web_snapshot());
            guard.password = password;
        }
        self.web_state = Some(Arc::clone(&state));
        self.web_addr = Some(addr);

        let kad = self.kad.clone();
        let bittorrent = self.bittorrent.clone();
        let refresh_state = Arc::clone(&state);
        std::thread::Builder::new()
            .name("lphant-web-refresh".to_string())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_secs(1));
                let mut guard = refresh_state
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if let Some(kad) = &kad {
                    let status = kad.status();
                    guard.kad = Some(KadRow {
                        addr: status.addr.to_string(),
                        id: status.id.hex(),
                        nodes: status.nodes,
                        value_keys: status.value_keys,
                        error: None,
                    });
                }
                if let Some(bittorrent) = &bittorrent {
                    guard.bittorrent = bittorrent.list().into_iter().map(bt_row).collect();
                }
            })?;

        std::thread::Builder::new()
            .name("lphant-web".to_string())
            .spawn(move || loop {
                let _ = server.serve_once();
            })?;
        Ok(())
    }

    /// Current state rendered by the web front-end.
    pub fn web_snapshot(&self) -> WebState {
        let mut state = WebState::default();
        state.version = env!("CARGO_PKG_VERSION").to_string();
        state.downloads = self
            .downloads
            .iter()
            .map(|download| DownloadRow {
                name: download.name.clone(),
                size: download.size,
                progress: download.progress_bytes(),
            })
            .collect();
        state.servers = self
            .servers
            .iter()
            .map(|server| ServerRow {
                name: server.name().unwrap_or("(unnamed)").to_string(),
                address: format!("{}:{}", format_ip(server.ip), server.port),
                users: server.users().unwrap_or(0),
                files: server.files().unwrap_or(0),
            })
            .collect();
        for peer in self.uploads.waiting() {
            state.uploads.push(UploadRow {
                peer_name: peer.user_name.clone(),
                requested: peer.requested,
                granted: 0,
                status: "waiting".to_string(),
            });
        }
        for slot in self.uploads.active() {
            state.uploads.push(UploadRow {
                peer_name: slot.peer.user_name.clone(),
                requested: slot.peer.requested,
                granted: slot.granted,
                status: "uploading".to_string(),
            });
        }
        state.config = self
            .config
            .properties
            .iter()
            .map(|property| (property.key.clone(), format_value(&property.value)))
            .collect();
        state.kad = match (&self.kad, &self.kad_error) {
            (Some(service), _) => {
                let status = service.status();
                Some(KadRow {
                    addr: status.addr.to_string(),
                    id: status.id.hex(),
                    nodes: status.nodes,
                    value_keys: status.value_keys,
                    error: None,
                })
            }
            (None, Some(error)) => Some(KadRow {
                addr: String::new(),
                id: String::new(),
                nodes: 0,
                value_keys: 0,
                error: Some(error.clone()),
            }),
            (None, None) => None,
        };
        state.bittorrent = self
            .bittorrent
            .as_ref()
            .map(|session| session.list().into_iter().map(bt_row).collect())
            .unwrap_or_default();
        state
    }

    fn refresh_web(&self) {
        let Some(shared) = &self.web_state else {
            return;
        };
        let snapshot = self.web_snapshot();
        let mut guard = shared
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        copy_snapshot(&mut guard, snapshot);
    }

    fn local_kad_id(&self) -> NodeId {
        self.config
            .get_string("KadID")
            .and_then(decode_base64)
            .and_then(|bytes| <[u8; 16]>::try_from(bytes).ok())
            .map(NodeId)
            .unwrap_or_else(|| {
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|elapsed| elapsed.as_nanos())
                    .unwrap_or_default();
                let host = std::env::var("HOSTNAME").unwrap_or_default();
                let seed = format!("lphant-kad-{host}-{}-{nanos}", std::process::id());
                NodeId(lphant_core::md4::md4(seed.as_bytes()))
            })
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
        let output = match command {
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
            Command::Kad(action) => self.handle_kad(action),
            Command::BitTorrent(action) => self.handle_bt(action),
            other => format!("not implemented yet: {other:?}\n"),
        };
        self.refresh_web();
        output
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

    pub fn render_kad(&self) -> String {
        match (&self.kad, &self.kad_error) {
            (Some(service), _) => {
                let status = service.status();
                format!(
                    "kad: listening on {}\nkad id: {}\nnodes: {}\nvalue keys: {}\n",
                    status.addr,
                    status.id.hex(),
                    status.nodes,
                    status.value_keys
                )
            }
            (None, Some(error)) => format!("kad: error: {error}\n"),
            (None, None) => "kad: disabled\n".to_string(),
        }
    }

    pub fn handle_kad(&mut self, action: KadAction) -> String {
        match action {
            KadAction::Status => self.render_kad(),
            KadAction::Bootstrap(addr) => {
                let Some(service) = &self.kad else {
                    return self.render_kad();
                };
                let addr: std::net::SocketAddr = match addr.parse() {
                    Ok(addr) => addr,
                    Err(error) => return format!("kad bootstrap: invalid address: {error}\n"),
                };
                match service.bootstrap(addr) {
                    Ok(()) => format!("kad: bootstrap sent to {addr}\n"),
                    Err(error) => format!("kad bootstrap: {error}\n"),
                }
            }
            KadAction::GetPeers(key) => {
                let Some(service) = &self.kad else {
                    return self.render_kad();
                };
                let Some(key) = NodeId::from_hex(&key) else {
                    return "kad getpeers: key must be 32 hex characters\n".to_string();
                };
                match service.get_peers(key) {
                    Ok(count) => format!("kad: getpeers {} sent to {count} nodes\n", key.hex()),
                    Err(error) => format!("kad getpeers: {error}\n"),
                }
            }
            KadAction::Publish { key, ip, tcp, udp } => {
                let Some(service) = &self.kad else {
                    return self.render_kad();
                };
                let Some(key) = NodeId::from_hex(&key) else {
                    return "kad publish: key must be 32 hex characters\n".to_string();
                };
                let ip: Ipv4Addr = match ip.parse() {
                    Ok(ip) => ip,
                    Err(error) => return format!("kad publish: invalid ip: {error}\n"),
                };
                let source = KadSource::new(u32::from_le_bytes(ip.octets()), udp, tcp);
                match service.publish(key, KadValue::Source(source)) {
                    Ok(count) => format!("kad: published {} to {count} nodes\n", key.hex()),
                    Err(error) => format!("kad publish: {error}\n"),
                }
            }
        }
    }

    pub fn render_bt(&self) -> String {
        match (&self.bittorrent, &self.bt_error) {
            (Some(session), _) => {
                let torrents = session.list();
                if torrents.is_empty() {
                    return "bt: 0 torrents\n".to_string();
                }
                let mut out = format!("bt: {} torrents\n", torrents.len());
                for torrent in torrents {
                    let _ = writeln!(
                        out,
                        "  {:>3} {:<8} {:>6.1}% {}/{} {}",
                        torrent.id,
                        torrent.state,
                        torrent.percent(),
                        torrent.progress_bytes,
                        torrent.total_bytes,
                        torrent.name.as_deref().unwrap_or(&torrent.info_hash)
                    );
                }
                out
            }
            (None, Some(error)) => format!("bt: error: {error}\n"),
            (None, None) => "bt: disabled\n".to_string(),
        }
    }

    pub fn handle_bt(&mut self, action: BtAction) -> String {
        match action {
            BtAction::List => self.render_bt(),
            BtAction::Add(target) => {
                let Some(session) = &self.bittorrent else {
                    return self.render_bt();
                };
                let result = if target.starts_with("magnet:") {
                    session.add_magnet(&target)
                } else {
                    match std::fs::read(&target) {
                        Ok(bytes) => session.add_torrent_file(bytes),
                        Err(error) => {
                            return format!("bt add: cannot read {target}: {error}\n");
                        }
                    }
                };
                match result {
                    Ok(id) => format!("bt: added torrent {id}\n"),
                    Err(error) => format!("bt add: {error}\n"),
                }
            }
            BtAction::Pause(id) => match &self.bittorrent {
                Some(session) => match session.pause(id) {
                    Ok(()) => format!("bt: paused {id}\n"),
                    Err(error) => format!("bt pause: {error}\n"),
                },
                None => self.render_bt(),
            },
            BtAction::Resume(id) => match &self.bittorrent {
                Some(session) => match session.resume(id) {
                    Ok(()) => format!("bt: resumed {id}\n"),
                    Err(error) => format!("bt resume: {error}\n"),
                },
                None => self.render_bt(),
            },
            BtAction::Remove { id, delete_files } => match &self.bittorrent {
                Some(session) => match session.remove(id, delete_files) {
                    Ok(()) => format!("bt: removed {id}\n"),
                    Err(error) => format!("bt remove: {error}\n"),
                },
                None => self.render_bt(),
            },
        }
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

fn copy_snapshot(target: &mut WebState, snapshot: WebState) {
    target.version = snapshot.version;
    target.downloads = snapshot.downloads;
    target.servers = snapshot.servers;
    target.uploads = snapshot.uploads;
    target.config = snapshot.config;
    target.kad = snapshot.kad;
    target.bittorrent = snapshot.bittorrent;
}

fn bt_row(torrent: lphant_bittorrent::BtTorrent) -> BtRow {
    BtRow {
        id: torrent.id,
        name: torrent.name.unwrap_or_else(|| torrent.info_hash.clone()),
        state: torrent.state,
        progress_bytes: torrent.progress_bytes,
        total_bytes: torrent.total_bytes,
        info_hash: torrent.info_hash,
        download_bytes_per_sec: torrent.download_bytes_per_sec,
        upload_bytes_per_sec: torrent.upload_bytes_per_sec,
        finished: torrent.finished,
    }
}

/// Decodes standard base64 (the `KadID` config property).
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u8;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        } as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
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
        assert_eq!(snapshot.uploads[0].status, "waiting");
        assert!(snapshot
            .config
            .iter()
            .any(|(key, value)| key == "Language" && value == "en-US"));
        assert!(snapshot.kad.is_none());
        assert!(snapshot.bittorrent.is_empty());
    }

    #[test]
    fn web_ui_serves_kad_and_json() {
        let mut session = Session::new(Config::new("0.02"), Vec::new());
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
            response.contains("\"kad\":{\"addr\":\"0.0.0.0:"),
            "{response}"
        );
        assert!(response.contains("\"bittorrent\":[]"), "{response}");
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
        assert!(text.starts_with("kad: listening on 0.0.0.0:"), "{text}");
        assert!(text.contains("kad id: "), "{text}");
        assert!(text.contains("nodes: 0"), "{text}");

        let bootstrap = session.handle(Command::Kad(KadAction::Bootstrap(
            "127.0.0.1:1".to_string(),
        )));
        assert!(
            bootstrap.starts_with("kad: bootstrap sent to 127.0.0.1:1"),
            "{bootstrap}"
        );
    }

    #[test]
    fn decodes_base64_kad_ids() {
        let decoded = decode_base64("l2A0/L7jAkaTO4PJ61YZ7g==").unwrap();
        assert_eq!(decoded.len(), 16);
        assert_eq!(decoded[0], 0x97);
        assert_eq!(decode_base64("bad!").is_none(), true);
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
