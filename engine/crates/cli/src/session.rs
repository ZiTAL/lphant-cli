//! CLI session state and command rendering.
//!
//! Wires the parsed commands to the working pieces: `config.xml`,
//! `server.met`, server login and search (blocking TCP).

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::io::Write as _;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lphant_bittorrent::{BtConfig, BtSession, BtTorrent};
use lphant_core::config::{Config, Value};
use lphant_core::partfile::PartFileStore;
use lphant_core::rate_limit::{allocate_rate_limits, TokenBucket};
use lphant_ed2k::client::Source;
use lphant_ed2k::download::DownloadQueue;
use lphant_ed2k::download::STATE_COMPLETE;
use lphant_ed2k::downloader::download_from_peer;
use lphant_ed2k::servermet::{
    merge_server_list, parse_server_met, serialize_server_met, ServerMetEntry,
};
use lphant_ed2k::service::{Ed2kConfig, Ed2kService, TransferEvent};
use lphant_ed2k::{
    global_search_udp, merge_search_results, parse_server_list, CreditLedger, Download, IdChange,
    LoginRequest, SearchResultItem, ServerCommand, ServerConnection, ServerIdent, ServerListEntry,
    UploadQueue,
};
use lphant_kad::{KadKeyword, KadService, KadSource, KadValue, NodeId};
use lphant_web::{
    BtRow, DownloadRow, Ed2kConnectionRow, KadRow, Network, SearchRow, ServerRow, SharedRow,
    UploadRow, WebServer, WebState,
};

use crate::command::{
    help_text, BtAction, Command, FilesFilter, KadAction, PriorityTarget, SearchSort,
};

/// 3.51 `CTelnetSession` table borders/headers for `files`, `servers` and
/// `uploads` (all 79 columns wide); rows are built to the same width.
const FILES_TABLE_BORDER: &str =
    "+----------------------------------+----------+------+------------+-----------+";
const FILES_TABLE_HEADER: &str =
    "| n - File Name                    |      size|    % |    Sources |     Speed |";
const SERVERS_TABLE_BORDER: &str =
    "+------------------------------------+------------+----------------+----------+";
const SERVERS_TABLE_HEADER: &str =
    "| n - Server Name                    | Users      | Files          | Priority |";
const UPLOADS_TABLE_BORDER: &str =
    "+------------------+---------------------------------+------------+-----------+";
const UPLOADS_TABLE_HEADER: &str =
    "| User name        | File Name                       |   uploaded |     Speed |";

const DIRECT_PEER_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const DIRECT_PEER_READ_TIMEOUT: Duration = Duration::from_secs(30);
const DIRECT_SOURCE_LOOKUP_TIMEOUT: Duration = Duration::from_secs(2);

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
    /// eDonkey server kept alive by the background service.
    pub ed2k_server: Option<SocketAddr>,
}

pub struct Session {
    pub config: Config,
    pub servers: Vec<ServerMetEntry>,
    pub downloads: DownloadQueue,
    pub uploads: UploadQueue,
    pub credits: CreditLedger,
    /// Destination directory for completed eDonkey downloads; legacy
    /// `NNN.part`/`NNN.part.met` pairs found here are also migrated on load.
    /// `None` uses `SharedFolders[0]` (or a temp fallback).
    pub download_dir: Option<PathBuf>,
    connection: Option<ServerConnection>,
    connected_server: Option<String>,
    search_results: Vec<SearchResultItem>,
    ed2k_search_error: Option<String>,
    kad_search_results: Vec<KadKeyword>,
    kad_search_error: Option<String>,
    /// Discovery network recorded for each queued download.
    download_origins: HashMap<[u8; 16], Network>,
    /// Path of the loaded `config.xml`, so `setconfig`/`setpass` can persist.
    config_path: Option<PathBuf>,
    /// Error loading/creating the config file, if any.
    pub config_error: Option<String>,
    /// Path of the loaded `server.met`, so learned servers can persist.
    server_met_path: Option<PathBuf>,
    /// Per-server priority (index aligns with `servers`).
    server_priorities: Vec<u8>,
    /// Hybrid attachments: torrent id -> attached ed2k links (metadata only;
    /// the transfer loop treats them as independent sources).
    bt_attachments: HashMap<usize, Vec<String>>,
    pub kad: Option<Arc<KadService>>,
    pub kad_error: Option<String>,
    pub bittorrent: Option<Arc<BtSession>>,
    pub bt_error: Option<String>,
    pub web_state: Option<Arc<RwLock<WebState>>>,
    pub web_addr: Option<SocketAddr>,
    pub web_error: Option<String>,
    pub ed2k: Option<Ed2kService>,
    pub ed2k_error: Option<String>,
    /// Last transfer error per file hash.
    pub transfer_errors: HashMap<[u8; 16], String>,
    /// Hashes of downloads scheduled to (re)start, with their next attempt.
    pending_transfers: HashMap<[u8; 16], Instant>,
    /// Async Kad source lookups, their in-flight/done tracking and results.
    kad_source_queries: Vec<KadSourceQuery>,
    kad_lookup_inflight: HashSet<[u8; 16]>,
    /// Completion time of the last Kad source lookup per file hash; lookups
    /// are repeated after `KAD_SOURCE_LOOKUP_TTL`.
    kad_lookup_done: HashMap<[u8; 16], Instant>,
    kad_source_cache: HashMap<[u8; 16], Vec<Source>>,
    /// Final paths of completed downloads (after `.part` -> real name).
    completed_paths: HashMap<[u8; 16], PathBuf>,
    /// Download speed samples per file hash (for `status`/`files`/web).
    download_speeds: HashMap<[u8; 16], SpeedSample>,
    /// Upload-byte counter sample for `status`.
    last_uploaded: Cell<u64>,
    last_upload_at: Cell<Instant>,
    rate: RateControl,
}

#[derive(Debug, Clone, Copy)]
struct SpeedSample {
    bytes: u64,
    at: Instant,
    per_sec: u64,
}

type KadSourceQuery = ([u8; 16], Receiver<([u8; 16], Vec<Source>)>);

/// Combined bandwidth budget shared by eDonkey and BitTorrent.
struct RateControl {
    total_download_bps: Option<u64>,
    total_upload_bps: Option<u64>,
    edk_download_limiter: Arc<TokenBucket>,
    edk_upload_limiter: Arc<TokenBucket>,
    bt_download_bps: Option<u64>,
    bt_upload_bps: Option<u64>,
    last_sample_at: Instant,
    last_edk_download_bytes: u64,
    last_edk_upload_bytes: u64,
    last_bt_download_bytes: u64,
    last_bt_upload_bytes: u64,
    recent_edk_download_bps: u64,
    recent_edk_upload_bps: u64,
    recent_bt_download_bps: u64,
    recent_bt_upload_bps: u64,
}

impl RateControl {
    fn parse_bps(config: &Config, key: &str) -> Option<u64> {
        let kb_per_sec = config.get_float(key)? as f64;
        if !kb_per_sec.is_finite() || kb_per_sec <= 0.0 {
            return None;
        }
        let bytes = (kb_per_sec * 1024.0).round();
        Some(bytes.clamp(1.0, u64::MAX as f64) as u64)
    }

    fn new(config: &Config) -> Self {
        let total_download_bps = Self::parse_bps(config, "MaxDownloadRate");
        let total_upload_bps = Self::parse_bps(config, "MaxUploadRate");
        let (edk_down, bt_down) = allocate_rate_limits(total_download_bps, false, false, 0, 0);
        let (edk_up, bt_up) = allocate_rate_limits(total_upload_bps, false, false, 0, 0);
        Self {
            total_download_bps,
            total_upload_bps,
            edk_download_limiter: Arc::new(TokenBucket::new(edk_down)),
            edk_upload_limiter: Arc::new(TokenBucket::new(edk_up)),
            bt_download_bps: bt_down,
            bt_upload_bps: bt_up,
            last_sample_at: Instant::now(),
            last_edk_download_bytes: 0,
            last_edk_upload_bytes: 0,
            last_bt_download_bytes: 0,
            last_bt_upload_bytes: 0,
            recent_edk_download_bps: 0,
            recent_edk_upload_bps: 0,
            recent_bt_download_bps: 0,
            recent_bt_upload_bps: 0,
        }
    }

    fn refresh_totals(&mut self, config: &Config) -> bool {
        let download = Self::parse_bps(config, "MaxDownloadRate");
        let upload = Self::parse_bps(config, "MaxUploadRate");
        let changed = download != self.total_download_bps || upload != self.total_upload_bps;
        self.total_download_bps = download;
        self.total_upload_bps = upload;
        changed
    }
}

fn default_config_path_for(xdg_config_home: Option<&Path>, home: Option<&Path>) -> PathBuf {
    if let Some(xdg) = xdg_config_home.filter(|path| !path.as_os_str().is_empty()) {
        return xdg.join("lphant").join("config.xml");
    }
    if let Some(home) = home.filter(|path| !path.as_os_str().is_empty()) {
        return home.join(".config").join("lphant").join("config.xml");
    }
    PathBuf::from("config.xml")
}

/// Default configuration path: `$XDG_CONFIG_HOME/lphant/config.xml`,
/// falling back to `$HOME/.config/lphant/config.xml`.
pub fn default_config_path() -> PathBuf {
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    default_config_path_for(xdg.as_deref(), home.as_deref())
}

fn write_config_file(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    config
        .write_file(path)
        .map_err(|error| format!("write {}: {error}", path.display()))
}

/// Loads `config.xml` from `path`; creates it with Lphant defaults when it
/// does not exist. Existing malformed files are reported and left untouched.
/// Obsolete legacy keys removed from the schema; existing `config.xml` files
/// are migrated by dropping them when loaded.
/// How long a completed Kad source lookup suppresses another lookup for the
/// same file hash before retries query Kad again.
const KAD_SOURCE_LOOKUP_TTL: Duration = Duration::from_secs(60);

pub const OBSOLETE_CONFIG_KEYS: [&str; 15] = [
    "StartNextStoppedFile",
    "BTSeedTime",
    "WebCacheEnabled",
    "WebCacheProxy",
    "WebCacheProxyPort",
    "TelnetInterfaceEnabled",
    "TelnetInterfacePort",
    "RemoteControlEnabled",
    "RemoteControlPort",
    "WebInterfaceUseNew",
    "UseSyncSockets",
    "SocketsMode",
    "OSigEnabled",
    "BTUpSpeedBalance",
    "BTFixedSpeedBalance",
];

pub fn load_or_create_config(path: &Path) -> Result<Config, String> {
    if path.exists() {
        let mut config = Config::parse_file(path)
            .map_err(|error| format!("load {}: {error}", path.display()))?;
        let mut changed = false;
        let before = config.properties.len();
        config
            .properties
            .retain(|property| !OBSOLETE_CONFIG_KEYS.contains(&property.key.as_str()));
        changed |= config.properties.len() != before;
        if config.get("BTListenPort").is_none() {
            let port = Config::lphant_defaults()
                .get_ushort("BTListenPort")
                .unwrap_or(51413);
            config.set("BTListenPort", "ushort", Value::UShort(port));
            changed = true;
        }
        if changed {
            write_config_file(path, &config)?;
        }
        return Ok(config);
    }
    let config = Config::lphant_defaults();
    write_config_file(path, &config)?;
    Ok(config)
}

fn resolve_bt_listen_port(override_port: Option<u16>, configured: Option<u16>) -> Option<u16> {
    match override_port {
        Some(0) => None,
        Some(port) => Some(port),
        None => match configured.unwrap_or(51413) {
            0 => None,
            port => Some(port),
        },
    }
}

/// Ensures `path` exists and parses, creating it with defaults when missing.
pub fn ensure_config_file(path: &Path) -> Result<(), String> {
    load_or_create_config(path).map(|_| ())
}

impl Session {
    pub fn new(config: Config, servers: Vec<ServerMetEntry>) -> Self {
        let rate = RateControl::new(&config);
        Self {
            config,
            servers,
            downloads: DownloadQueue::new(),
            uploads: UploadQueue::new(4),
            credits: CreditLedger::default(),
            download_dir: None,
            connection: None,
            connected_server: None,
            search_results: Vec::new(),
            ed2k_search_error: None,
            kad_search_results: Vec::new(),
            kad_search_error: None,
            download_origins: HashMap::new(),
            config_path: None,
            config_error: None,
            server_met_path: None,
            server_priorities: Vec::new(),
            bt_attachments: HashMap::new(),
            kad: None,
            kad_error: None,
            bittorrent: None,
            bt_error: None,
            web_state: None,
            web_addr: None,
            web_error: None,
            ed2k: None,
            ed2k_error: None,
            transfer_errors: HashMap::new(),
            pending_transfers: HashMap::new(),
            kad_source_queries: Vec::new(),
            kad_lookup_inflight: HashSet::new(),
            kad_lookup_done: HashMap::new(),
            kad_source_cache: HashMap::new(),
            completed_paths: HashMap::new(),
            download_speeds: HashMap::new(),
            last_uploaded: Cell::new(0),
            last_upload_at: Cell::new(Instant::now()),
            rate,
        }
    }

    pub fn load(config_path: Option<&Path>, server_met_path: Option<&Path>) -> Self {
        Self::load_with_download_dir(config_path, server_met_path, None)
    }

    /// Like [`Self::load`], but also sets the completed-download destination
    /// and migrates any legacy queue stored there; incomplete parts are
    /// restored from `TempFolders[0]` (or `<download-dir>/.tmp` fallback).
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
        let resolved_config_path = config_path.map(Path::to_path_buf);
        let (config, config_error) = match resolved_config_path.as_deref() {
            Some(path) => match load_or_create_config(path) {
                Ok(config) => (config, None),
                Err(error) => (Config::lphant_defaults(), Some(error)),
            },
            None => (Config::lphant_defaults(), None),
        };

        let servers = server_met_path
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| parse_server_met(&bytes).ok())
            .unwrap_or_default();

        let mut session = Self::new(config, servers);
        session.config_path = resolved_config_path;
        session.config_error = config_error;
        session.server_met_path = server_met_path.map(Path::to_path_buf);
        session.server_priorities = vec![1; session.servers.len()];
        if let Some(dir) = download_dir {
            session.download_dir = Some(dir.to_path_buf());
        }
        session.load_persisted_downloads();
        session.start_services(services);
        session
    }

    /// Starts Kad and/or BitTorrent. Failures are recorded in
    /// `kad_error`/`bt_error` and reported by `kad status`/`bt list`
    /// instead of preventing the engine from running.
    pub fn start_services(&mut self, services: &ServiceConfig) {
        let edk_download_limiter = Arc::clone(&self.rate.edk_download_limiter);
        let edk_upload_limiter = Arc::clone(&self.rate.edk_upload_limiter);
        let bt_download_bps = self.rate.bt_download_bps;
        let bt_upload_bps = self.rate.bt_upload_bps;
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

        let ed2k_server = services.ed2k_server.or_else(|| {
            if self.config.get_bool("AutoReconnect").unwrap_or(false) {
                self.servers.first().map(|server| {
                    SocketAddr::V4(SocketAddrV4::new(
                        Ipv4Addr::from(server.ip.to_le_bytes()),
                        server.port,
                    ))
                })
            } else {
                None
            }
        });
        if let Some(server) = ed2k_server {
            let mut config = Ed2kConfig::new(server);
            config.tcp_port = self.config.get_ushort("TCPPort").unwrap_or(4662);
            config.udp_port = self.config.get_ushort("UDPPort").unwrap_or(4672);
            config.listen_port = Some(config.tcp_port);
            config.download_limiter = Some(edk_download_limiter);
            config.upload_limiter = Some(edk_upload_limiter);
            config.upload_stats_path = self
                .download_dir
                .as_ref()
                .map(|dir| dir.join("uploaded.stats"));
            match Ed2kService::start(config) {
                Ok(service) => {
                    share_shared_folders(&service, &self.config);
                    register_completed_downloads(&service, &self.downloads, &self.completed_paths);
                    self.ed2k = Some(service);
                }
                Err(error) => self.ed2k_error = Some(format!("start ed2k service: {error}")),
            }
        }

        let bt_enabled = services.bt_port.is_some()
            || services.bt_dir.is_some()
            || self.config.get_bool("BitTorrentEnabled").unwrap_or(false);
        if bt_enabled {
            let port =
                resolve_bt_listen_port(services.bt_port, self.config.get_ushort("BTListenPort"));
            let dir = services
                .bt_dir
                .clone()
                .or_else(|| self.download_dir.clone())
                .unwrap_or_else(|| PathBuf::from("."));
            let bt_config = BtConfig {
                download_dir: dir,
                listen_port: port,
                enable_dht: true,
                download_limit_bps: bt_download_bps,
                upload_limit_bps: bt_upload_bps,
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
            let password = match &services.web_password {
                Some(clear) => Some(lphant_core::md5::md5_hex(clear.as_bytes())),
                None => self
                    .config
                    .get_string("RemotePassword")
                    .filter(|password| !password.is_empty())
                    .map(str::to_string),
            };
            if let Err(error) = self.start_web(port, password) {
                self.web_error = Some(format!("bind tcp {port}: {error}"));
            }
        }
        self.apply_rate_limits();
    }

    /// Binds the web front-end, seeds it with the current state and starts
    /// its accept loop plus a one-second Kad/BitTorrent refresher.
    /// `password` is the MD5 hex stored in `RemotePassword` (the web crate
    /// hashes the submitted password before comparing).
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
            .spawn(move || {
                let _ = server.serve_forever();
            })?;
        Ok(())
    }

    /// Current state rendered by the web front-end.
    pub fn web_snapshot(&self) -> WebState {
        let mut state = WebState {
            version: env!("CARGO_PKG_VERSION").to_string(),
            downloads: self
                .downloads
                .iter()
                .map(|download| DownloadRow {
                    name: download.name.clone(),
                    size: download.size,
                    progress: download.progress_bytes(),
                    speed: self.speed_for(&download.file_hash),
                    network: self.network_for_download(&download.file_hash),
                    stopped: download.is_stopped(),
                    peers_downloading: self
                        .ed2k
                        .as_ref()
                        .map_or(0, |service| service.peer_counts(&download.file_hash).0),
                    peers_connected: self
                        .ed2k
                        .as_ref()
                        .map_or(0, |service| service.peer_counts(&download.file_hash).1),
                    error: self.transfer_errors.get(&download.file_hash).cloned(),
                    known_sources: self
                        .ed2k
                        .as_ref()
                        .map_or(0, |service| service.sources(&download.file_hash).len())
                        as u32,
                    retry_pending: self.pending_transfers.contains_key(&download.file_hash),
                })
                .collect(),
            ..Default::default()
        };
        let service_status = self.ed2k.as_ref().map(Ed2kService::status);
        let connected_address = service_status
            .as_ref()
            .filter(|status| status.connected)
            .and_then(|status| status.server);
        state.server_entries = self.servers.clone();
        state.servers = self
            .servers
            .iter()
            .enumerate()
            .map(|(index, server)| {
                let connected = connected_address.is_some_and(|address| {
                    address.port() == server.port
                        && match address.ip() {
                            std::net::IpAddr::V4(ip) => {
                                u32::from_le_bytes(ip.octets()) == server.ip
                            }
                            std::net::IpAddr::V6(_) => false,
                        }
                });
                ServerRow {
                    name: server.name().unwrap_or("(unnamed)").to_string(),
                    address: format!("{}:{}", format_ip(server.ip), server.port),
                    users: server.users().unwrap_or(0),
                    files: server.files().unwrap_or(0),
                    priority: self.server_priorities.get(index).copied().unwrap_or(1),
                    connected,
                    ping: server.ping(),
                    description: server.description().unwrap_or("").to_string(),
                }
            })
            .collect();
        let mut connection = Ed2kConnectionRow::default();
        if let Some(status) = &service_status {
            connection.active = true;
            connection.connected = status.connected;
            connection.server_name = status.server_name.clone();
            connection.server_address = status.server.map(|address| address.to_string());
            connection.high_id = status.high_id;
            connection.client_id = status.client_id;
            connection.reconnects = status.reconnects;
            connection.last_error = status.last_error.clone();
        } else if self.connection.is_some() {
            connection.active = true;
            connection.connected = true;
            connection.server_name = self.connected_server.clone();
            connection.server_address = self.connected_server.clone();
        } else if let Some(error) = &self.ed2k_error {
            connection.last_error = Some(error.clone());
        }
        state.ed2k_connection = connection;
        state.shared_files = self.shared_snapshot_rows();
        let (waiting, active) = match &self.ed2k {
            Some(service) => service.uploads(),
            None => (
                self.uploads.waiting().to_vec(),
                self.uploads.active().to_vec(),
            ),
        };
        for peer in waiting {
            state.uploads.push(UploadRow {
                peer_name: peer.user_name.clone(),
                requested: peer.requested,
                granted: 0,
                status: "waiting".to_string(),
                network: self.upload_network(peer.file_hash),
            });
        }
        for slot in active {
            state.uploads.push(UploadRow {
                peer_name: slot.peer.user_name.clone(),
                requested: slot.peer.requested,
                granted: slot.granted,
                status: "uploading".to_string(),
                network: self.upload_network(slot.peer.file_hash),
            });
        }
        state.config = self
            .config
            .properties
            .iter()
            .map(|property| (property.key.clone(), format_value(&property.value)))
            .collect();
        state.config_types = self
            .config
            .properties
            .iter()
            .map(|property| (property.key.clone(), property.ty.clone()))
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
        state.ed2k_search_results = self
            .search_results
            .iter()
            .map(|item| SearchRow {
                name: item.name().unwrap_or("(unnamed)").to_string(),
                size: item.size64().unwrap_or(0),
                hash: hex(&item.hash),
                sources: item.sources().unwrap_or(0),
            })
            .collect();
        state.ed2k_search_error = self.ed2k_search_error.clone();
        state.kad_search_results = self
            .kad_search_results
            .iter()
            .map(|keyword| SearchRow {
                name: keyword.name.clone(),
                size: keyword.size,
                hash: hex(&keyword.file_hash),
                sources: 0,
            })
            .collect();
        state.kad_search_error = self.kad_search_error.clone();
        state
    }

    fn network_for_download(&self, file_hash: &[u8; 16]) -> Network {
        self.download_origins
            .get(file_hash)
            .copied()
            .unwrap_or(Network::Ed2k)
    }

    fn upload_network(&self, file_hash: Option<[u8; 16]>) -> Network {
        match file_hash.map(|hash| self.network_for_download(&hash)) {
            Some(Network::Kad) => Network::Kad,
            _ => Network::Ed2k,
        }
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

    fn first_config_path(&self, key: &str) -> Option<PathBuf> {
        self.config.get_string_array(key).and_then(|paths| {
            paths
                .iter()
                .find(|path| !path.trim().is_empty())
                .map(PathBuf::from)
        })
    }

    /// Directory for incomplete `.part`/`.part.met` pairs.
    fn temp_download_dir(&self) -> PathBuf {
        self.first_config_path("TempFolders")
            .or_else(|| self.download_dir.as_ref().map(|dir| dir.join(".tmp")))
            .unwrap_or_else(|| std::env::temp_dir().join("lphant-temp"))
    }

    /// Directory where completed downloads are moved/renamed.
    fn completed_download_dir(&self) -> PathBuf {
        self.download_dir
            .clone()
            .or_else(|| self.first_config_path("SharedFolders"))
            .unwrap_or_else(|| std::env::temp_dir().join("lphant-downloads"))
    }

    fn has_download_workspace(&self) -> bool {
        self.download_dir.is_some()
            || self.first_config_path("SharedFolders").is_some()
            || self.first_config_path("TempFolders").is_some()
    }

    /// Saves incomplete downloads (`.part` + `.part.met`) into the
    /// temporary downloads folder. Completed files are already finalized
    /// under their real names and are not persisted here.
    pub fn persist_downloads(&self) -> Result<(), String> {
        if !self.has_download_workspace() {
            return Ok(());
        }
        let dir = self.temp_download_dir();
        fs::create_dir_all(&dir).map_err(|error| format!("create {}: {error}", dir.display()))?;
        self.downloads
            .save_pending_to_dir(&dir, now_secs())
            .map_err(|error| error.to_string())
    }

    /// Restores incomplete downloads from the temp folder and migrates legacy
    /// `NNN.part`/`NNN.part.met` pairs from `download_dir` (completed files
    /// are renamed to their final name and their `.part.met` removed).
    fn load_persisted_downloads(&mut self) {
        if !self.has_download_workspace() {
            return;
        }
        let work_dir = self.temp_download_dir();
        let legacy_dir = self.download_dir.clone();
        let mut combined = DownloadQueue::new();

        if let Ok(queue) = DownloadQueue::load_from_dir(&work_dir) {
            for download in queue.iter().cloned() {
                if download.is_complete() {
                    if let Ok(part_path) = queue.store_path_for(&work_dir, &download) {
                        if let Ok(final_path) = self.finalize_part_file(&download, &part_path) {
                            self.completed_paths.insert(download.file_hash, final_path);
                        }
                    }
                }
                combined.add(download);
            }
        }

        if let Some(legacy_dir) = legacy_dir.filter(|dir| *dir != work_dir) {
            if let Ok(legacy) = DownloadQueue::load_from_dir(&legacy_dir) {
                for download in legacy.iter().cloned() {
                    if combined.find_by_hash(&download.file_hash).is_some() {
                        continue;
                    }
                    let Ok(source_part) = legacy.store_path_for(&legacy_dir, &download) else {
                        continue;
                    };
                    if !source_part.exists() {
                        continue;
                    }
                    if download.is_complete() {
                        if let Ok(final_path) = self.finalize_part_file(&download, &source_part) {
                            self.completed_paths.insert(download.file_hash, final_path);
                        }
                        combined.add(download);
                    } else if self
                        .migrate_incomplete_to_temp(&download, &source_part, &work_dir)
                        .is_ok()
                    {
                        combined.add(download);
                    }
                }
            }
        }

        self.downloads = combined;
        let now = Instant::now();
        self.pending_transfers = self
            .downloads
            .iter()
            .filter(|download| !download.is_complete() && !download.is_stopped())
            .map(|download| (download.file_hash, now))
            .collect();
    }

    fn migrate_incomplete_to_temp(
        &self,
        download: &Download,
        source_part: &Path,
        work_dir: &Path,
    ) -> Result<(), String> {
        let target_part = DownloadQueue::new()
            .store_path_for(work_dir, download)
            .map_err(|error| error.to_string())?;
        if target_part == source_part {
            return Ok(());
        }
        if target_part.exists() {
            return Err(format!(
                "target part already exists: {}",
                target_part.display()
            ));
        }
        let target_stem = target_part
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| format!("invalid part path {}", target_part.display()))?;
        write_part_met(work_dir, target_stem, download)?;
        let target_met = work_dir.join(format!("{target_stem}.part.met"));
        if let Err(error) = move_download_file(source_part, &target_part) {
            let _ = fs::remove_file(&target_met);
            return Err(error);
        }
        for path in part_sidecar_paths(source_part) {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }

    fn finalize_part_file(&self, download: &Download, part_path: &Path) -> Result<PathBuf, String> {
        let dest_dir = self.completed_download_dir();
        fs::create_dir_all(&dest_dir)
            .map_err(|error| format!("create {}: {error}", dest_dir.display()))?;
        let final_path = unique_download_path(&dest_dir, &download.name, &download.file_hash);
        if part_path.exists() {
            move_download_file(part_path, &final_path)?;
        }
        for path in part_sidecar_paths(part_path) {
            let _ = fs::remove_file(path);
        }
        Ok(final_path)
    }

    fn finalize_completed_hash(&mut self, file_hash: &[u8; 16]) {
        if self.completed_paths.contains_key(file_hash) {
            return;
        }
        let Some(index) = self.downloads.find_by_hash(file_hash) else {
            return;
        };
        let Some(download) = self.downloads.get(index).cloned() else {
            return;
        };
        let work_dir = self.temp_download_dir();
        let Ok(part_path) = self.downloads.store_path_for(&work_dir, &download) else {
            return;
        };
        if !part_path.exists() {
            return;
        }
        let Ok(final_path) = self.finalize_part_file(&download, &part_path) else {
            return;
        };
        self.completed_paths.insert(*file_hash, final_path.clone());
        if let Some(service) = &self.ed2k {
            let _ = service.share_download(&download, final_path);
        }
    }

    /// Merges a server-reported list into `servers`, deduplicating by
    /// `ip:port`. Returns how many servers were added.
    pub fn merge_server_list(&mut self, entries: &[ServerListEntry]) -> usize {
        let added = merge_server_list(&mut self.servers, entries);
        self.server_priorities.resize(self.servers.len(), 1);
        added
    }

    /// Replaces the server list with the entries loaded from a local
    /// `server.met` file and persists it when a path is configured.
    /// `cleanup` removes the file after reading (web upload temp files).
    pub fn load_servers_from_path(&mut self, path: &str, cleanup: bool) -> String {
        let read_result = std::fs::read(path);
        if cleanup {
            let _ = std::fs::remove_file(path);
        }
        let bytes = match read_result {
            Ok(bytes) => bytes,
            Err(error) => return format!("servers load: read {path}: {error}\n"),
        };
        let entries = match parse_server_met(&bytes) {
            Ok(entries) => entries,
            Err(error) => return format!("servers load: {error}\n"),
        };
        let count = entries.len();
        self.servers = entries;
        self.server_priorities = vec![1; count];
        if let Err(error) = self.persist_servers() {
            return format!("servers load: {error}\n");
        }
        format!("servers loaded: {count} server(s)\n")
    }

    /// Writes `servers` back to the loaded `server.met`, if any. A no-op
    /// when no path was configured.
    pub fn persist_servers(&self) -> Result<(), String> {
        match &self.server_met_path {
            None => Ok(()),
            Some(path) => std::fs::write(path, serialize_server_met(&self.servers))
                .map_err(|error| format!("write {}: {error}", path.display())),
        }
    }

    /// Asks the connected server for its server list (`GetServerList`),
    /// merges the reply into `servers` and persists `server.met` when a
    /// path is configured. Returns how many servers were added.
    pub fn refresh_server_list(&mut self) -> Result<usize, String> {
        let entries = if let Some(service) = &self.ed2k {
            service
                .request_server_list(Duration::from_secs(5))
                .map_err(|error| error.to_string())?
        } else if let Some(connection) = &mut self.connection {
            connection
                .get_server_list()
                .map_err(|error| error.to_string())?;
            let mut entries = None;
            loop {
                match connection.recv() {
                    Ok(packet) if packet.command == ServerCommand::ServerList as u8 => {
                        entries = Some(
                            parse_server_list(&packet.payload)
                                .map_err(|error| error.to_string())?,
                        );
                        break;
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
            entries.ok_or_else(|| "server list timed out".to_string())?
        } else {
            return Err("not connected".to_string());
        };

        let added = self.merge_server_list(&entries);
        self.persist_servers()?;
        Ok(added)
    }

    pub fn handle(&mut self, command: Command) -> String {
        self.drain_transfer_events();
        let output = match command {
            Command::Exit | Command::Empty => String::new(),
            Command::Help => help_text().to_string(),
            Command::Config => self.render_config(),
            Command::Status => self.render_status(),
            Command::Servers { limit } => self.render_servers(limit),
            Command::RefreshServers => match self.refresh_server_list() {
                Ok(added) => format!("server list refreshed: {added} new server(s)\n"),
                Err(error) => format!("servers refresh: {error}\n"),
            },
            Command::LoadServers { target, cleanup } => {
                self.load_servers_from_path(&target, cleanup)
            }
            Command::Connect { index } => match self.connect_to(index.unwrap_or(0)) {
                Ok(message) => message,
                Err(error) => format!("connect: {error}\n"),
            },
            Command::Disconnect => self.disconnect_ed2k(),
            Command::Search { query } => {
                self.search_results.clear();
                self.ed2k_search_error = None;
                match self.search(&query) {
                    Ok(results) => self.render_results(&results),
                    Err(error) => {
                        self.ed2k_search_error = Some(error.clone());
                        format!("search: {error}\n")
                    }
                }
            }
            Command::Download { index } => match self.download(index) {
                Ok(message) => message,
                Err(error) => format!("download: {error}\n"),
            },
            Command::Files(filter) => self.render_files(filter),
            Command::Uploads => self.render_uploads(),
            Command::Shared => self.render_shared(),
            Command::Threads => self.render_threads(),
            Command::Memory => self.render_memory(),
            Command::SetPass { password } => self.set_password(password),
            Command::SetConfig { key, value } => self.set_config_value(&key, &value),
            Command::Priority {
                target,
                priority,
                index,
            } => self.set_priority(target, priority, index),
            Command::SharedPriority { hash, priority } => {
                self.set_shared_priority_hash(&hash, priority)
            }
            Command::Stop { index, all } => self.stop_downloads(index, all),
            Command::Resume { index, all } => self.resume_downloads(index, all),
            Command::Cancel { index } => self.cancel_download(index),
            Command::Sources {
                index,
                only_downloading,
            } => self.render_sources(index, only_downloading),
            Command::FileInfo { index } => self.render_file_info(index),
            Command::FileNames { index } => self.render_file_names(index),
            Command::FileComments { index } => self.render_file_comments(index),
            Command::DisplaySearch {
                limit,
                sort,
                descending,
            } => self.display_search(limit, sort, descending),
            Command::AddLink { link } => self.add_link(&link),
            Command::Attach { index, link } => self.attach_link(index, &link),
            Command::DetachLink { index } => self.detach_link(index),
            Command::Kad(action) => self.handle_kad(action),
            Command::BitTorrent(action) => self.handle_bt(action),
            other => format!("not implemented yet: {other:?}\n"),
        };
        self.refresh_web();
        output
    }

    /// Sends `Disconnect` to the background eDonkey service, or drops the
    /// direct server connection, and clears the displayed server.
    pub fn disconnect_ed2k(&mut self) -> String {
        if let Some(service) = &self.ed2k {
            if let Err(error) = service.disconnect() {
                return format!("disconnect: {error}\n");
            }
            self.connected_server = None;
            return "disconnected\n".to_string();
        }
        if self.connection.take().is_some() {
            self.connected_server = None;
            return "disconnected\n".to_string();
        }
        "disconnect: not connected\n".to_string()
    }

    pub fn connect_to(&mut self, index: usize) -> Result<String, String> {
        let server = self
            .servers
            .get(index)
            .ok_or_else(|| "invalid server index".to_string())?;
        let address = SocketAddrV4::new(Ipv4Addr::from(server.ip.to_le_bytes()), server.port);

        if let Some(service) = &self.ed2k {
            service
                .connect(SocketAddr::V4(address))
                .map_err(|error| error.to_string())?;
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            loop {
                let status = service.status();
                if status.connected {
                    self.connected_server = status
                        .server_name
                        .clone()
                        .or_else(|| Some(address.to_string()));
                    return Ok(format!(
                        "Connected to {} (ID {:?})\n",
                        status.server_name.unwrap_or_else(|| address.to_string()),
                        status.client_id
                    ));
                }
                if std::time::Instant::now() >= deadline {
                    return Err(status
                        .last_error
                        .unwrap_or_else(|| "connection timed out".to_string()));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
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

    fn global_search_targets(&self) -> Vec<SocketAddr> {
        let connected = self
            .ed2k
            .as_ref()
            .and_then(|service| service.status().server);
        self.servers
            .iter()
            .filter_map(|server| {
                let ip = Ipv4Addr::from(server.ip.to_le_bytes());
                let udp_port = server.port.checked_add(4)?;
                let target = SocketAddr::V4(SocketAddrV4::new(ip, udp_port));
                if connected.is_some_and(|active| {
                    active.ip() == target.ip() && active.port().checked_add(4) == Some(udp_port)
                }) {
                    return None;
                }
                Some(target)
            })
            .collect()
    }

    pub fn search(&mut self, query: &str) -> Result<Vec<SearchResultItem>, String> {
        let targets = self.global_search_targets();
        let global_handle = (!targets.is_empty()).then(|| {
            let query = query.to_string();
            std::thread::spawn(move || global_search_udp(&targets, &query, Duration::from_secs(3)))
        });

        let local_result: Result<Vec<SearchResultItem>, String> = if let Some(service) = &self.ed2k
        {
            service
                .search(query, Duration::from_secs(5))
                .map_err(|error| error.to_string())
        } else if let Some(connection) = self.connection.as_mut() {
            (|| -> Result<Vec<SearchResultItem>, String> {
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
                Ok(results)
            })()
        } else {
            Err("not connected".to_string())
        };

        let global_results = global_handle
            .and_then(|handle| handle.join().ok())
            .unwrap_or_default();
        let mut results = Vec::new();
        match local_result {
            Ok(local) => merge_search_results(&mut results, local),
            Err(error) => {
                if global_results.is_empty() {
                    return Err(error);
                }
            }
        }
        merge_search_results(&mut results, global_results);
        self.search_results = results.clone();
        self.ed2k_search_error = None;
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

        let search_source = Source {
            ip: item.ip,
            port: item.port,
            crypt_options: 0,
            user_hash: None,
        };
        let existing_index = self.downloads.find_by_hash(&download.file_hash);
        if let Some(existing_index) = existing_index {
            let existing = self
                .downloads
                .get(existing_index)
                .cloned()
                .ok_or_else(|| "invalid queued download index".to_string())?;
            if existing.is_complete() {
                return Ok(format!("{} is already complete\n", existing.name));
            }
            if existing.is_stopped() {
                return Err(format!("{} is stopped; resume it first", existing.name));
            }
            if self.ed2k.is_some() {
                if let Some(slot) = self.downloads.get_mut(existing_index) {
                    if slot.chunk_hashes.is_empty() && !download.chunk_hashes.is_empty() {
                        slot.chunk_hashes = download.chunk_hashes.clone();
                    }
                }
                let mut queued = existing;
                if queued.chunk_hashes.is_empty() && !download.chunk_hashes.is_empty() {
                    queued.chunk_hashes = download.chunk_hashes.clone();
                }
                self.pending_transfers.remove(&queued.file_hash);
                self.transfer_errors.remove(&queued.file_hash);
                self.download_origins
                    .insert(queued.file_hash, Network::Ed2k);
                let attempts = transfer_attempts(&queued);
                let sources = self.start_transfer(&queued, vec![search_source], attempts)?;
                if sources == 0 {
                    self.transfer_errors
                        .insert(queued.file_hash, "no sources yet".to_string());
                    self.pending_transfers
                        .insert(queued.file_hash, Instant::now() + Duration::from_secs(30));
                }
                return Ok(format!(
                    "queued {} ({} bytes) with {sources} source(s)\n",
                    queued.name, queued.size
                ));
            }
        }

        if self.ed2k.is_some() && existing_index.is_none() {
            let initial = vec![search_source];
            let name = download.name.clone();
            let size = download.size;
            self.downloads.add(download.clone());
            self.download_origins
                .insert(download.file_hash, Network::Ed2k);
            self.persist_downloads()?;
            let attempts = transfer_attempts(&download);
            let sources = self.start_transfer(&download, initial, attempts)?;
            return Ok(format!(
                "queued {name} ({size} bytes) with {sources} source(s)\n"
            ));
        }

        let mut sources = vec![search_source];
        for result in &self.search_results {
            if result.hash == download.file_hash {
                let source = Source {
                    ip: result.ip,
                    port: result.port,
                    crypt_options: 0,
                    user_hash: None,
                };
                if !sources.contains(&source) {
                    sources.push(source);
                }
            }
        }

        let work_dir = self.temp_download_dir();
        fs::create_dir_all(&work_dir)
            .map_err(|error| format!("create {}: {error}", work_dir.display()))?;
        let path = self
            .downloads
            .store_path_for(&work_dir, &download)
            .map_err(|error| error.to_string())?;
        let mut store = PartFileStore::open(&path).map_err(|error| error.to_string())?;

        let mut fetched = None;
        let mut last_error = None;
        let mut looked_up_sources = false;
        let mut index = 0;
        let download_limiter = Arc::clone(&self.rate.edk_download_limiter);
        let upload_limiter = Arc::clone(&self.rate.edk_upload_limiter);
        while index < sources.len() {
            let source = sources[index];
            let address = SocketAddrV4::new(Ipv4Addr::from(source.ip.to_le_bytes()), source.port);
            let mut connect_failed = false;
            let result =
                match ServerConnection::connect_timeout(address, DIRECT_PEER_CONNECT_TIMEOUT) {
                    Ok(mut connection) => {
                        connection.set_rate_limiters(
                            Some(Arc::clone(&download_limiter)),
                            Some(Arc::clone(&upload_limiter)),
                        );
                        let _ = connection.set_read_timeout(Some(DIRECT_PEER_READ_TIMEOUT));
                        download_from_peer(&mut connection, &mut download, &mut store)
                    }
                    Err(error) => {
                        connect_failed = true;
                        Err(error)
                    }
                };
            match result {
                Ok(count) => {
                    fetched = Some((count, address));
                    break;
                }
                Err(error) => {
                    if error.kind() == io::ErrorKind::Interrupted {
                        return Err(error.to_string());
                    }
                    let retryable = connect_failed || is_retryable_peer_error(&error);
                    last_error = Some(format!("{address}: {error}"));
                    if !retryable {
                        return Err(last_error.expect("error message set"));
                    }
                }
            }
            index += 1;
            if index == sources.len() && !looked_up_sources {
                looked_up_sources = true;
                if let Some(connection) = self.connection.as_mut() {
                    if let Ok(extra) = connection
                        .request_sources(&download.file_hash, DIRECT_SOURCE_LOOKUP_TIMEOUT)
                    {
                        for source in extra {
                            if !sources.contains(&source) {
                                sources.push(source);
                            }
                        }
                    }
                }
            }
        }
        let (fetched, address) = match fetched {
            Some(result) => result,
            None => return Err(last_error.unwrap_or_else(|| "no sources".to_string())),
        };
        drop(store);
        self.credits.record_download(fetched as u64);
        let complete = download.is_complete();
        // The direct path allocated a bare `.part` before the download was
        // added to the queue. Write its `.part.met` beside it so both an
        // incomplete queue save and completion finalization reuse that stem.
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| format!("invalid part path {}", path.display()))?;
        write_part_met(&work_dir, stem, &download)?;
        let file_hash = download.file_hash;
        if let Some(existing_index) = existing_index {
            if let Some(slot) = self.downloads.get_mut(existing_index) {
                slot.gaps = download.gaps;
                slot.chunk_hashes = download.chunk_hashes;
                if complete {
                    slot.state = lphant_ed2k::download::STATE_COMPLETE;
                }
            }
        } else {
            self.downloads.add(download);
        }
        self.download_origins.insert(file_hash, Network::Ed2k);
        if complete {
            self.finalize_completed_hash(&file_hash);
        }
        self.persist_downloads()?;

        Ok(format!(
            "downloaded {fetched} chunk(s) from {address} (complete: {complete})\n"
        ))
    }

    /// Queues an eDonkey download discovered through a Kad keyword result and
    /// resolves its initial sources through the Kad DHT.
    pub fn download_kad(&mut self, index: usize) -> Result<String, String> {
        let keyword = self
            .kad_search_results
            .get(index)
            .cloned()
            .ok_or_else(|| "invalid Kad search result index".to_string())?;
        if self.downloads.find_by_hash(&keyword.file_hash).is_some() {
            return Err(format!("{} is already in the queue", keyword.name));
        }
        let Some(service) = &self.kad else {
            return Err("Kad is disabled".to_string());
        };
        let sources = service
            .lookup_sources(NodeId(keyword.file_hash), Duration::from_secs(5))
            .map_err(|error| error.to_string())?;
        let initial_sources: Vec<Source> = sources
            .into_iter()
            .filter_map(|source| {
                let port = if source.tcp_port != 0 {
                    source.tcp_port
                } else {
                    source.udp_port
                };
                (port != 0).then_some(Source {
                    ip: source.ip,
                    port,
                    crypt_options: 0,
                    user_hash: None,
                })
            })
            .collect();
        let chunk_hashes = if keyword.size > 0 && keyword.size <= lphant_core::ed2k::PART_SIZE {
            vec![keyword.file_hash]
        } else {
            Vec::new()
        };
        let mut download = Download::new(keyword.file_hash, keyword.size, chunk_hashes);
        download.name = keyword.name.clone();
        let file_hash = download.file_hash;
        let name = download.name.clone();
        let size = download.size;
        self.downloads.add(download.clone());
        self.download_origins.insert(file_hash, Network::Kad);
        self.persist_downloads()?;
        if self.ed2k.is_some() {
            let attempts = transfer_attempts(&download);
            let count = self.start_transfer(&download, initial_sources, attempts)?;
            Ok(format!(
                "queued {name} ({size} bytes) from Kad with {count} source(s)\n"
            ))
        } else {
            Ok(format!(
                "Added {name} ({size} bytes) from Kad to the download queue; eDonkey service disabled\n"
            ))
        }
    }

    pub fn render_files(&self, filter: FilesFilter) -> String {
        if self.downloads.is_empty() {
            return "No files to download yet.\n".to_string();
        }

        // 3.51 `CTelnetSession` files table: flags are the eDonkey (`E`, or
        // `#` when paused/stopped) and BitTorrent (`!` here, as downloads in
        // this queue are eDonkey-only) indicators, followed by the name
        // truncated to 28 chars.
        let mut out = String::new();
        out.push_str(FILES_TABLE_BORDER);
        out.push('\n');
        out.push_str(FILES_TABLE_HEADER);
        out.push('\n');
        out.push_str(FILES_TABLE_BORDER);
        out.push('\n');
        for (index, download) in self.downloads.iter().enumerate() {
            if filter.started_only && download.is_stopped() {
                continue;
            }
            if filter.stopped_only && !download.is_stopped() {
                continue;
            }
            if filter.downloading && (download.is_complete() || download.is_stopped()) {
                continue;
            }
            let ed_flag = if matches!(
                download.state,
                lphant_ed2k::download::STATE_PAUSE | lphant_ed2k::download::STATE_STOPPED
            ) {
                '#'
            } else {
                'E'
            };
            let percent = download
                .progress_bytes()
                .saturating_mul(100)
                .checked_div(download.size)
                .map(|value| value as u8)
                .unwrap_or(100);
            let _ = writeln!(
                out,
                "|{}{}! {}| {}| {} |{} |{}|",
                files_table_index(index),
                ed_flag,
                pad_right(&truncate_chars(&download.name, 28), 28),
                pad_left(&size_to_string(download.size), 9),
                pad_left(&format!("{percent}%"), 4),
                pad_left(
                    &format!(
                        "{}/{}/{}",
                        self.ed2k
                            .as_ref()
                            .map_or(0, |service| service.sources(&download.file_hash).len()),
                        self.ed2k
                            .as_ref()
                            .map_or(0, |service| service.peer_counts(&download.file_hash).0),
                        self.ed2k
                            .as_ref()
                            .map_or(0, |service| service.peer_counts(&download.file_hash).1)
                    ),
                    11
                ),
                pad_left(&speed_to_string(self.speed_for(&download.file_hash)), 11,),
            );
        }
        out
    }

    pub fn render_uploads(&self) -> String {
        // (user name, bytes granted) for active slots first, then waiting
        // peers with nothing granted yet. `UploadPeer` carries no file name
        // or speed, so those 3.51 columns render blank / `0KB/s`.
        let mut rows: Vec<(String, u64)> = Vec::new();
        if let Some(service) = &self.ed2k {
            let (waiting, active) = service.uploads();
            rows.extend(
                active
                    .iter()
                    .map(|slot| (slot.peer.user_name.clone(), slot.granted)),
            );
            rows.extend(waiting.iter().map(|peer| (peer.user_name.clone(), 0)));
        } else {
            rows.extend(
                self.uploads
                    .active()
                    .iter()
                    .map(|slot| (slot.peer.user_name.clone(), slot.granted)),
            );
            rows.extend(
                self.uploads
                    .waiting()
                    .iter()
                    .map(|peer| (peer.user_name.clone(), 0)),
            );
        }
        if rows.is_empty() {
            return "No uploads right now.\n".to_string();
        }

        let mut out = String::new();
        out.push_str(UPLOADS_TABLE_BORDER);
        out.push('\n');
        out.push_str(UPLOADS_TABLE_HEADER);
        out.push('\n');
        out.push_str(UPLOADS_TABLE_BORDER);
        out.push('\n');
        for (user_name, granted) in &rows {
            let _ = writeln!(
                out,
                "|{}| {}| {} |{}|",
                pad_right(&truncate_chars(user_name, 18), 18),
                pad_right("", 32),
                pad_left(&size_to_string(*granted), 10),
                pad_left("0KB/s", 11),
            );
        }
        out
    }

    pub fn render_shared(&self) -> String {
        if let Some(service) = &self.ed2k {
            let files = service.shared_files();
            if files.is_empty() {
                return "There is no shared files yet.\n".to_string();
            }
            let mut out = String::new();
            for (index, file) in files.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "{index:>4}: {} {} hash={}",
                    file.name,
                    file.size,
                    hex(&file.file_hash)
                );
            }
            return out;
        }

        let shared: Vec<&Download> = self
            .downloads
            .iter()
            .filter(|download| download.is_complete())
            .collect();
        if shared.is_empty() {
            return "There is no shared files yet.\n".to_string();
        }
        let mut out = String::new();
        for (index, download) in shared.iter().enumerate() {
            let _ = writeln!(
                out,
                "{index:>4}: {} {} priority={}",
                download.name,
                download.size,
                priority_name(download.up_priority)
            );
        }
        out
    }

    pub fn render_threads(&self) -> String {
        let available = std::thread::available_parallelism()
            .map(|value| value.get())
            .unwrap_or(0);
        format!(
            "threads: available={available} kad={} web={} uploads={} downloads={}\n",
            u8::from(self.kad.is_some()),
            u8::from(self.web_state.is_some()),
            self.uploads.active().len(),
            self.downloads.len()
        )
    }

    pub fn render_memory(&self) -> String {
        let kb = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|text| {
                text.lines().find_map(|line| {
                    line.strip_prefix("VmRSS:")
                        .map(str::trim)
                        .and_then(|value| value.split_whitespace().next())
                        .and_then(|value| value.parse::<u64>().ok())
                })
            })
            .unwrap_or(0);
        format!("mem usage: {kb} KB\n")
    }

    pub fn set_password(&mut self, password: String) -> String {
        let hash = lphant_core::md5::md5_hex(password.as_bytes());
        self.config
            .set("RemotePassword", "string", Value::String(hash.clone()));
        self.sync_web_password(&hash);
        if let Err(error) = self.save_config() {
            return format!("setpass: {error}\n");
        }
        format!("New password: {password}\n")
    }

    pub fn set_config_value(&mut self, key: &str, raw: &str) -> String {
        let ty = self
            .config
            .properties
            .iter()
            .find(|property| property.key == key)
            .map(|property| property.ty.clone())
            .unwrap_or_else(|| infer_config_type(raw));
        let mut value = match parse_config_value(&ty, raw) {
            Ok(value) => value,
            Err(error) => return format!("setconfig: {error}\n"),
        };
        // The kernel stores MD5 hashes for `RemotePassword` (1.01
        // `CKernel` property handler), never the clear password.
        if key == "RemotePassword" {
            let hash = lphant_core::md5::md5_hex(raw.as_bytes());
            value = Value::String(hash.clone());
            self.sync_web_password(&hash);
        }
        self.config.set(key, &ty, value.clone());
        if matches!(key, "MaxDownloadRate" | "MaxUploadRate") {
            self.refresh_rate_totals();
        }
        if let Err(error) = self.save_config() {
            return format!("setconfig: {error}\n");
        }
        format!("{key} = {}\n", format_value(&value))
    }

    fn sync_web_password(&self, hash: &str) {
        if let Some(state) = &self.web_state {
            let mut state = state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.password = Some(hash.to_string());
            state.sessions.clear();
        }
    }

    fn save_config(&self) -> Result<(), String> {
        match &self.config_path {
            Some(path) => self
                .config
                .write_file(path)
                .map_err(|error| format!("write {}: {error}", path.display())),
            None => Ok(()),
        }
    }

    /// Sets the upload priority of a shared file identified by its 32-hex
    /// eDonkey hash (used by the web Files tab).
    pub fn set_shared_priority_hash(&mut self, hash_text: &str, priority: u8) -> String {
        if priority > 3 && priority != 5 {
            return "Too high priority\n".to_string();
        }
        let Some(id) = NodeId::from_hex(hash_text) else {
            return "priority shared: hash must be 32 hex characters\n".to_string();
        };
        let hash = id.0;
        let mut found = false;
        let mut name = None;
        if let Some(index) = self.downloads.find_by_hash(&hash) {
            if let Some(download) = self.downloads.get_mut(index) {
                download.up_priority = priority;
                name = Some(download.name.clone());
            }
            let _ = self.persist_downloads();
            found = true;
        }
        if let Some(service) = &self.ed2k {
            if service.set_shared_priority(&hash, priority) {
                found = true;
            }
            if name.is_none() {
                name = service
                    .shared_files()
                    .into_iter()
                    .find(|file| file.file_hash == hash)
                    .map(|file| file.name);
            }
        }
        if !found {
            return "priority shared: file is not shared\n".to_string();
        }
        format!(
            "{}: upload priority = {}\n",
            name.unwrap_or_else(|| hash_text.to_ascii_uppercase()),
            priority_name(priority)
        )
    }

    pub fn set_priority(&mut self, target: PriorityTarget, priority: u8, index: usize) -> String {
        // 1.09 `m_SetPriority`: values above High are rejected except Auto.
        if priority > 3 && priority != 5 {
            return "Too high priority\n".to_string();
        }
        match target {
            PriorityTarget::Servers => {
                self.server_priorities.resize(self.servers.len(), 1);
                let Some(slot) = self.server_priorities.get_mut(index) else {
                    return "priority servers: invalid server index\n".to_string();
                };
                *slot = priority;
                format!("server {index} priority = {}\n", priority_name(priority))
            }
            PriorityTarget::Files => {
                let Some(download) = self.downloads.get_mut(index) else {
                    return "priority files: invalid file index\n".to_string();
                };
                download.down_priority = priority;
                let name = download.name.clone();
                let _ = self.persist_downloads();
                format!("{name}: download priority = {}\n", priority_name(priority))
            }
            PriorityTarget::Shared => {
                let hash = self
                    .downloads
                    .iter()
                    .filter(|download| download.is_complete())
                    .nth(index)
                    .map(|download| download.file_hash);
                let Some(hash) = hash else {
                    return "priority shared: invalid shared index\n".to_string();
                };
                let Some(queue_index) = self.downloads.find_by_hash(&hash) else {
                    return "priority shared: file is no longer in the queue\n".to_string();
                };
                let Some(download) = self.downloads.get_mut(queue_index) else {
                    return "priority shared: invalid shared index\n".to_string();
                };
                download.up_priority = priority;
                let name = download.name.clone();
                let _ = self.persist_downloads();
                if let Some(service) = &self.ed2k {
                    service.set_shared_priority(&hash, priority);
                }
                format!("{name}: upload priority = {}\n", priority_name(priority))
            }
        }
    }

    pub fn stop_downloads(&mut self, index: Option<usize>, all: bool) -> String {
        if !all && index.is_none() {
            return "stop: specify a file index or /all\n".to_string();
        }
        let mut stopped = 0;
        let mut hashes = Vec::new();
        for (position, download) in self.downloads.iter_mut().enumerate() {
            if all || index == Some(position) {
                download.stop();
                hashes.push(download.file_hash);
                stopped += 1;
            }
        }
        if stopped == 0 {
            return "stop: no matching file\n".to_string();
        }
        for hash in &hashes {
            self.pending_transfers.remove(hash);
        }
        if let Some(service) = &self.ed2k {
            for hash in &hashes {
                service.cancel_transfer(hash);
            }
        }
        let _ = self.persist_downloads();
        format!("stopped {stopped} file(s)\n")
    }

    pub fn resume_downloads(&mut self, index: Option<usize>, all: bool) -> String {
        if !all && index.is_none() {
            return "resume: specify a file index or /all\n".to_string();
        }
        let mut resumed = 0;
        let mut to_restart = Vec::new();
        for (position, download) in self.downloads.iter_mut().enumerate() {
            if all || index == Some(position) {
                download.resume();
                if !download.is_complete() {
                    to_restart.push(download.clone());
                }
                resumed += 1;
            }
        }
        if resumed == 0 {
            return "resume: no matching file\n".to_string();
        }
        for download in &to_restart {
            let file_hash = download.file_hash;
            self.pending_transfers.remove(&file_hash);
            self.kad_lookup_done.remove(&file_hash);
            self.kad_source_cache.remove(&file_hash);
            let attempts = transfer_attempts(download);
            match self.start_transfer(download, Vec::new(), attempts) {
                Ok(0) => {
                    self.transfer_errors
                        .insert(file_hash, "no sources yet".to_string());
                    self.pending_transfers
                        .insert(file_hash, Instant::now() + Duration::from_secs(30));
                }
                Ok(_) => {
                    self.transfer_errors.remove(&file_hash);
                }
                Err(error) => {
                    self.transfer_errors.insert(file_hash, error);
                    self.pending_transfers
                        .insert(file_hash, Instant::now() + Duration::from_secs(10));
                }
            }
        }
        let _ = self.persist_downloads();
        format!("resumed {resumed} file(s)\n")
    }

    pub fn cancel_download(&mut self, index: usize) -> String {
        let Some(download) = self.downloads.get(index).cloned() else {
            return "cancel: invalid file index\n".to_string();
        };
        let file_hash = download.file_hash;
        if let Some(service) = &self.ed2k {
            service.cancel_transfer(&file_hash);
        }
        if !download.is_complete() && self.has_download_workspace() {
            let work_dir = self.temp_download_dir();
            if let Ok(part_path) = self.downloads.store_path_for(&work_dir, &download) {
                let _ = fs::remove_file(&part_path);
                for path in part_sidecar_paths(&part_path) {
                    let _ = fs::remove_file(path);
                }
            }
        }
        if self.downloads.remove(index).is_none() {
            return "cancel: invalid file index\n".to_string();
        }
        self.download_origins.remove(&file_hash);
        self.pending_transfers.remove(&file_hash);
        self.kad_lookup_done.remove(&file_hash);
        self.kad_source_cache.remove(&file_hash);
        self.transfer_errors.remove(&file_hash);
        let _ = self.persist_downloads();
        format!("cancelled {}\n", download.name)
    }

    pub fn render_sources(&self, index: usize, only_downloading: bool) -> String {
        let Some(download) = self.downloads.get(index) else {
            return "sources: invalid file index\n".to_string();
        };
        if let Some(service) = &self.ed2k {
            let sources = if only_downloading {
                service
                    .active_source(&download.file_hash)
                    .into_iter()
                    .collect()
            } else {
                match service.request_sources(download.file_hash, Duration::from_secs(5)) {
                    Ok(sources) => sources,
                    Err(error) => return format!("sources: {error}\n"),
                }
            };
            if sources.is_empty() {
                return "No sources found\n".to_string();
            }
            let mut out = String::new();
            for (position, source) in sources.iter().enumerate() {
                let ip = Ipv4Addr::from(source.ip.to_le_bytes());
                if let Some(user_hash) = source.user_hash {
                    let _ = writeln!(
                        out,
                        "{position:>4}: {ip}:{} crypt=0x{:02x} userhash={}",
                        source.port,
                        source.crypt_options,
                        hex(&user_hash)
                    );
                } else {
                    let _ = writeln!(out, "{position:>4}: {ip}:{}", source.port);
                }
            }
            return out;
        }
        "No sources found\n".to_string()
    }

    pub fn render_file_info(&self, index: usize) -> String {
        let Some(download) = self.downloads.get(index) else {
            return "fileinfo: invalid file index\n".to_string();
        };
        let progress = download.progress_bytes();
        let percent = progress
            .saturating_mul(100)
            .checked_div(download.size)
            .map(|value| value as u8)
            .unwrap_or(100);
        let chunks: String = (0..download.chunk_count())
            .map(|chunk| {
                if download.chunk_complete(chunk) {
                    '#'
                } else {
                    'X'
                }
            })
            .collect();
        let mut out = String::new();
        let _ = writeln!(out, "File info :");
        let _ = writeln!(out, "Name : {}", download.name);
        let _ = writeln!(out, "CompleteName : {}", download.name);
        let _ = writeln!(out, "Category : 0");
        let _ = writeln!(
            out,
            "DownloadPriority : {}",
            priority_name(download.down_priority)
        );
        let _ = writeln!(
            out,
            "DownSpeed : {}",
            speed_to_string(self.speed_for(&download.file_hash))
        );
        let _ = writeln!(out, "MaxSources : 0");
        let _ = writeln!(
            out,
            "nSources : {}",
            self.ed2k
                .as_ref()
                .map_or(0, |service| service.sources(&download.file_hash).len())
        );
        let (download_peers, connected_peers) = self
            .ed2k
            .as_ref()
            .map_or((0, 0), |service| service.peer_counts(&download.file_hash));
        let _ = writeln!(out, "nTransferringSources : {download_peers}");
        let _ = writeln!(out, "nConnectedSources : {connected_peers}");
        let _ = writeln!(out, "PercentCompleted : {percent}");
        let _ = writeln!(out, "RemainingBytes : {}", download.size - progress);
        let _ = writeln!(out, "Size : {}", download.size);
        let _ = writeln!(out, "Status : {}", state_name(download.state));
        if let Some(error) = self.transfer_errors.get(&download.file_hash) {
            let _ = writeln!(out, "Error : {error}");
        }
        if let Some(service) = &self.ed2k {
            let _ = writeln!(
                out,
                "Transfer : {}",
                if service.is_transferring(&download.file_hash) {
                    "running"
                } else {
                    "idle"
                }
            );
        }
        let _ = writeln!(out, "Hash : {}", hex(&download.file_hash).to_uppercase());
        let _ = writeln!(
            out,
            "UploadPriority : {}",
            priority_name(download.up_priority)
        );
        let _ = writeln!(
            out,
            "ChunkStatus (# complete, O available, X unavailable: {chunks}"
        );
        let _ = writeln!(out, "Statistic :");
        let _ = writeln!(out, "AvgDownSpeed : 0");
        let _ = writeln!(out, "AvgUpSpeed : 0");
        let _ = writeln!(out, "CompletedTime : Not completed");
        let _ = writeln!(out, "SessionDownload : {progress}");
        let _ = writeln!(out, "SessionRequests : 0");
        let _ = writeln!(out, "SessionUpload : 0");
        out
    }

    pub fn render_file_names(&self, index: usize) -> String {
        match self.downloads.get(index) {
            Some(download) => format!("Names for file {}:\n  {}\n", download.name, download.name),
            None => "filenames: invalid file index\n".to_string(),
        }
    }

    pub fn render_file_comments(&self, index: usize) -> String {
        match self.downloads.get(index) {
            Some(download) => format!("Comments for file {}:\nNone\n", download.name),
            None => "filecomments: invalid file index\n".to_string(),
        }
    }

    pub fn display_search(
        &mut self,
        limit: Option<usize>,
        sort: Option<SearchSort>,
        descending: bool,
    ) -> String {
        match sort {
            Some(SearchSort::Size) => self
                .search_results
                .sort_by_key(|item| item.size64().unwrap_or(0)),
            Some(SearchSort::Availability) => self
                .search_results
                .sort_by_key(|item| item.sources().unwrap_or(0)),
            None => {}
        }
        if descending {
            self.search_results.reverse();
        }
        let limit = limit.unwrap_or(20).min(self.search_results.len());
        self.render_results(&self.search_results[..limit])
    }

    pub fn add_link(&mut self, link: &str) -> String {
        let (name, size, hash) = match lphant_core::ed2k::parse_link(link) {
            Ok(parsed) => parsed,
            Err(error) => return format!("addlink: {error}\n"),
        };
        if self.downloads.find_by_hash(&hash).is_some() {
            return format!("addlink: {name} is already in the queue\n");
        }
        let chunk_hashes = if size > 0 && size <= lphant_core::ed2k::PART_SIZE {
            vec![hash]
        } else {
            Vec::new()
        };
        let mut download = Download::new(hash, size, chunk_hashes);
        download.name = name.clone();
        self.downloads.add(download.clone());
        self.download_origins.insert(hash, Network::Ed2k);
        if let Err(error) = self.persist_downloads() {
            return format!("addlink: {error}\n");
        }
        if self.ed2k.is_some() {
            let attempts = transfer_attempts(&download);
            return match self.start_transfer(&download, Vec::new(), attempts) {
                Ok(0) => format!("Added {name} ({size} bytes); no sources yet\n"),
                Ok(sources) => {
                    format!("Added {name} ({size} bytes); downloading from {sources} source(s)\n")
                }
                Err(error) => format!("Added {name} ({size} bytes); transfer: {error}\n"),
            };
        }
        format!("Added {name} ({size} bytes) to the download queue\n")
    }

    pub fn attach_link(&mut self, torrent_id: usize, link: &str) -> String {
        let Some(session) = &self.bittorrent else {
            return "attach: BitTorrent is disabled\n".to_string();
        };
        if session.get(torrent_id).is_none() {
            return "attach: invalid torrent index\n".to_string();
        }
        if let Err(error) = lphant_core::ed2k::parse_link(link) {
            return format!("attach: {error}\n");
        }
        let links = self.bt_attachments.entry(torrent_id).or_default();
        if links.iter().any(|known| known == link) {
            return "attach: link already attached\n".to_string();
        }
        links.push(link.to_string());
        format!("attached {link} to torrent {torrent_id}\n")
    }

    pub fn detach_link(&mut self, torrent_id: usize) -> String {
        match self.bt_attachments.get_mut(&torrent_id) {
            Some(links) if !links.is_empty() => {
                links.clear();
                format!("detached links from torrent {torrent_id}\n")
            }
            _ => "detachelink: no links attached to that torrent\n".to_string(),
        }
    }

    fn shared_snapshot_rows(&self) -> Vec<SharedRow> {
        if let Some(service) = &self.ed2k {
            let (waiting, active) = service.uploads();
            return service
                .shared_files()
                .into_iter()
                .map(|file| SharedRow {
                    name: file.name,
                    size: file.size,
                    hash: hex(&file.file_hash),
                    priority: file.priority,
                    path: file.path.to_string_lossy().into_owned(),
                    uploading: active
                        .iter()
                        .filter(|slot| slot.peer.file_hash == Some(file.file_hash))
                        .count() as u32,
                    waiting: waiting
                        .iter()
                        .filter(|peer| peer.file_hash == Some(file.file_hash))
                        .count() as u32,
                    uploaded: service.uploaded_for_file(&file.file_hash),
                })
                .collect();
        }
        let waiting = self.uploads.waiting();
        let active = self.uploads.active();
        self.downloads
            .iter()
            .filter(|download| download.is_complete())
            .map(|download| {
                let file_hash = download.file_hash;
                let path = self
                    .completed_paths
                    .get(&file_hash)
                    .map(|path| path.to_string_lossy().into_owned())
                    .or_else(|| {
                        self.download_dir.as_ref().and_then(|dir| {
                            self.downloads
                                .store_path_for(dir, download)
                                .ok()
                                .map(|path| path.display().to_string())
                        })
                    })
                    .unwrap_or_default();
                SharedRow {
                    name: download.name.clone(),
                    size: download.size,
                    hash: hex(&file_hash),
                    priority: download.up_priority,
                    path,
                    uploading: active
                        .iter()
                        .filter(|slot| slot.peer.file_hash == Some(file_hash))
                        .count() as u32,
                    waiting: waiting
                        .iter()
                        .filter(|peer| peer.file_hash == Some(file_hash))
                        .count() as u32,
                    uploaded: 0,
                }
            })
            .collect()
    }

    /// Periodic idle work: drain transfer worker events and refresh the
    /// web snapshot so pages/API stay live without a CLI command. Called by
    /// the foreground loop and the daemon accept loop while idle.
    pub fn tick(&mut self) {
        self.drain_transfer_events();
        self.poll_kad_source_queries();
        self.retry_pending_transfers();
        self.sample_rate_usage();
        self.apply_rate_limits();
        self.refresh_web();
    }

    fn poll_kad_source_queries(&mut self) {
        if self.kad_source_queries.is_empty() {
            return;
        }
        let mut remaining = Vec::new();
        for (file_hash, receiver) in self.kad_source_queries.drain(..) {
            match receiver.try_recv() {
                Ok((hash, sources)) => {
                    self.kad_lookup_inflight.remove(&hash);
                    self.kad_lookup_done.insert(hash, Instant::now());
                    if !sources.is_empty() {
                        self.kad_source_cache.insert(hash, sources);
                    }
                    let active = self
                        .downloads
                        .find_by_hash(&hash)
                        .and_then(|index| self.downloads.get(index))
                        .is_some_and(|download| !download.is_complete() && !download.is_stopped());
                    let transferring = self
                        .ed2k
                        .as_ref()
                        .is_some_and(|service| service.is_transferring(&hash));
                    if active && !transferring {
                        self.pending_transfers.insert(hash, Instant::now());
                    }
                }
                Err(TryRecvError::Empty) => remaining.push((file_hash, receiver)),
                Err(TryRecvError::Disconnected) => {
                    self.kad_lookup_inflight.remove(&file_hash);
                    self.kad_lookup_done.insert(file_hash, Instant::now());
                }
            }
        }
        self.kad_source_queries = remaining;
    }

    fn kad_lookup_due(&self, file_hash: &[u8; 16], now: Instant) -> bool {
        match self.kad_lookup_done.get(file_hash) {
            Some(done) => now.saturating_duration_since(*done) >= KAD_SOURCE_LOOKUP_TTL,
            None => true,
        }
    }

    fn start_kad_source_lookup(&mut self, file_hash: [u8; 16]) -> bool {
        let Some(kad) = self.kad.clone() else {
            return false;
        };
        if self.kad_lookup_inflight.contains(&file_hash) {
            return true;
        }
        self.kad_lookup_inflight.insert(file_hash);
        let (sender, receiver) = mpsc::channel();
        self.kad_source_queries.push((file_hash, receiver));
        std::thread::spawn(move || {
            let sources = kad
                .lookup_sources(NodeId(file_hash), Duration::from_secs(3))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|source| {
                    let port = if source.tcp_port != 0 {
                        source.tcp_port
                    } else {
                        source.udp_port
                    };
                    (port != 0).then_some(Source {
                        ip: source.ip,
                        port,
                        crypt_options: 0,
                        user_hash: None,
                    })
                })
                .collect();
            let _ = sender.send((file_hash, sources));
        });
        true
    }

    fn retry_pending_transfers(&mut self) {
        if self.pending_transfers.is_empty() {
            return;
        }
        if !self
            .ed2k
            .as_ref()
            .is_some_and(|service| service.status().connected)
        {
            return;
        }
        let now = Instant::now();
        let mut due: Vec<[u8; 16]> = self
            .pending_transfers
            .iter()
            .filter(|(_, next_attempt)| **next_attempt <= now)
            .map(|(file_hash, _)| *file_hash)
            .collect();
        due.sort_unstable();
        let mut transfer_started = false;
        for file_hash in due {
            // Starting a transfer may wait on a server GetSources lookup;
            // process at most one per tick so control-socket commands stay
            // responsive while several files are waiting for sources.
            if transfer_started {
                break;
            }
            if self.kad.is_some() && self.kad_lookup_due(&file_hash, now) {
                if !self.kad_lookup_inflight.contains(&file_hash) {
                    self.start_kad_source_lookup(file_hash);
                }
                continue;
            }
            if self.kad_lookup_inflight.contains(&file_hash) {
                continue;
            }
            self.pending_transfers.remove(&file_hash);
            let Some(index) = self.downloads.find_by_hash(&file_hash) else {
                continue;
            };
            let Some(download) = self.downloads.get(index).cloned() else {
                continue;
            };
            if download.is_complete() || download.is_stopped() {
                continue;
            }
            let attempts = transfer_attempts(&download);
            let initial = self
                .kad_source_cache
                .get(&file_hash)
                .cloned()
                .unwrap_or_default();
            transfer_started = true;
            match self.start_transfer_with_sources(&download, initial, attempts) {
                Ok(0) => {
                    self.transfer_errors
                        .insert(file_hash, "no sources yet".to_string());
                    self.pending_transfers
                        .insert(file_hash, Instant::now() + Duration::from_secs(30));
                }
                Ok(_) => {
                    self.transfer_errors.remove(&file_hash);
                }
                Err(error) => {
                    self.transfer_errors.insert(file_hash, error);
                    self.pending_transfers
                        .insert(file_hash, Instant::now() + Duration::from_secs(10));
                }
            }
        }
    }

    fn sample_rate_usage(&mut self) {
        let elapsed = self.rate.last_sample_at.elapsed().as_secs_f64();
        if elapsed < 0.05 {
            return;
        }
        let edk_download = self.rate.edk_download_limiter.consumed_bytes();
        let edk_upload = self.rate.edk_upload_limiter.consumed_bytes();
        let (bt_download, bt_upload) = self
            .bittorrent
            .as_ref()
            .map(|session| session.traffic_totals())
            .unwrap_or((0, 0));
        let rate = |delta: u64| (delta as f64 / elapsed).round() as u64;
        self.rate.recent_edk_download_bps =
            rate(edk_download.saturating_sub(self.rate.last_edk_download_bytes));
        self.rate.recent_edk_upload_bps =
            rate(edk_upload.saturating_sub(self.rate.last_edk_upload_bytes));
        self.rate.recent_bt_download_bps =
            rate(bt_download.saturating_sub(self.rate.last_bt_download_bytes));
        self.rate.recent_bt_upload_bps =
            rate(bt_upload.saturating_sub(self.rate.last_bt_upload_bytes));
        self.rate.last_edk_download_bytes = edk_download;
        self.rate.last_edk_upload_bytes = edk_upload;
        self.rate.last_bt_download_bytes = bt_download;
        self.rate.last_bt_upload_bytes = bt_upload;
        self.rate.last_sample_at = Instant::now();
    }

    fn apply_rate_limits(&mut self) {
        let (edk_download_active, edk_upload_active) = self
            .ed2k
            .as_ref()
            .map(|service| {
                (
                    service.has_download_activity(),
                    service.has_upload_activity(),
                )
            })
            .unwrap_or((false, false));
        let (bt_download_active, bt_upload_active) = self
            .bittorrent
            .as_ref()
            .map(|session| session.transfer_activity())
            .unwrap_or((false, false));
        let (edk_download, bt_download) = allocate_rate_limits(
            self.rate.total_download_bps,
            edk_download_active,
            bt_download_active,
            self.rate.recent_edk_download_bps,
            self.rate.recent_bt_download_bps,
        );
        let (edk_upload, bt_upload) = allocate_rate_limits(
            self.rate.total_upload_bps,
            edk_upload_active,
            bt_upload_active,
            self.rate.recent_edk_upload_bps,
            self.rate.recent_bt_upload_bps,
        );
        // BitTorrent's limiter uses NonZeroU32 internally.
        let bt_download = bt_download.map(|value| value.max(1));
        let bt_upload = bt_upload.map(|value| value.max(1));
        self.rate.edk_download_limiter.set_limit(edk_download);
        self.rate.edk_upload_limiter.set_limit(edk_upload);
        if (bt_download, bt_upload) != (self.rate.bt_download_bps, self.rate.bt_upload_bps) {
            if let Some(bittorrent) = self.bittorrent.clone() {
                bittorrent.set_rate_limits(bt_download, bt_upload);
            }
            self.rate.bt_download_bps = bt_download;
            self.rate.bt_upload_bps = bt_upload;
        }
    }

    fn refresh_rate_totals(&mut self) {
        if self.rate.refresh_totals(&self.config) {
            self.apply_rate_limits();
        }
    }

    fn speed_for(&self, file_hash: &[u8; 16]) -> u64 {
        self.download_speeds
            .get(file_hash)
            .filter(|sample| sample.at.elapsed() < Duration::from_secs(3))
            .map(|sample| sample.per_sec)
            .unwrap_or(0)
    }

    fn download_speed(&self) -> u64 {
        self.downloads
            .iter()
            .map(|download| self.speed_for(&download.file_hash))
            .sum()
    }

    fn upload_speed(&self) -> u64 {
        let current = self
            .ed2k
            .as_ref()
            .map(Ed2kService::uploaded_bytes)
            .unwrap_or(self.credits.uploaded);
        let elapsed = self.last_upload_at.get().elapsed().as_secs_f64();
        if elapsed < 0.5 {
            return 0;
        }
        let rate = (current.saturating_sub(self.last_uploaded.get()) as f64 / elapsed) as u64;
        self.last_uploaded.set(current);
        self.last_upload_at.set(Instant::now());
        rate
    }

    fn part_path_for(&self, download: &Download) -> Result<PathBuf, String> {
        let dir = self.temp_download_dir();
        fs::create_dir_all(&dir).map_err(|error| format!("create {}: {error}", dir.display()))?;
        self.downloads
            .store_path_for(&dir, download)
            .map_err(|error| error.to_string())
    }

    fn start_transfer(
        &self,
        download: &Download,
        initial_sources: Vec<Source>,
        attempts: usize,
    ) -> Result<usize, String> {
        let Some(service) = &self.ed2k else {
            return Ok(0);
        };
        let path = self.part_path_for(download)?;
        service
            .download(download.clone(), path, initial_sources, attempts)
            .map_err(|error| error.to_string())
    }

    fn start_transfer_with_sources(
        &self,
        download: &Download,
        initial_sources: Vec<Source>,
        attempts: usize,
    ) -> Result<usize, String> {
        let Some(service) = &self.ed2k else {
            return Ok(0);
        };
        let path = self.part_path_for(download)?;
        service
            .download_with_server_sources(download.clone(), path, initial_sources, attempts)
            .map_err(|error| error.to_string())
    }

    fn drain_transfer_events(&mut self) {
        let Some(service) = &self.ed2k else {
            return;
        };
        for event in service.take_events() {
            match event {
                TransferEvent::Progress {
                    file_hash,
                    download,
                }
                | TransferEvent::Completed {
                    file_hash,
                    download,
                } => {
                    let complete = download.is_complete();
                    let now = Instant::now();
                    let progress = download.progress_bytes();
                    let sample = self
                        .download_speeds
                        .entry(file_hash)
                        .or_insert(SpeedSample {
                            bytes: progress,
                            at: now,
                            per_sec: 0,
                        });
                    let elapsed = now.duration_since(sample.at).as_secs_f64();
                    if elapsed >= 0.2 {
                        sample.per_sec =
                            (progress.saturating_sub(sample.bytes) as f64 / elapsed) as u64;
                        sample.bytes = progress;
                        sample.at = now;
                    }
                    if complete {
                        sample.per_sec = 0;
                    }
                    if let Some(index) = self.downloads.find_by_hash(&file_hash) {
                        if let Some(existing) = self.downloads.get_mut(index) {
                            existing.gaps = download.gaps;
                            existing.chunk_hashes = download.chunk_hashes;
                            if complete {
                                existing.state = STATE_COMPLETE;
                            }
                        }
                    }
                    if complete {
                        self.transfer_errors.remove(&file_hash);
                        self.pending_transfers.remove(&file_hash);
                        self.finalize_completed_hash(&file_hash);
                    }
                }
                TransferEvent::Failed { file_hash, error } => {
                    let should_retry = self
                        .downloads
                        .find_by_hash(&file_hash)
                        .and_then(|index| self.downloads.get(index))
                        .is_some_and(|download| !download.is_complete() && !download.is_stopped());
                    self.transfer_errors.insert(file_hash, error);
                    if should_retry {
                        self.pending_transfers
                            .insert(file_hash, Instant::now() + Duration::from_secs(10));
                    }
                }
                TransferEvent::Cancelled { file_hash } => {
                    self.pending_transfers.remove(&file_hash);
                    if let Some(index) = self.downloads.find_by_hash(&file_hash) {
                        if let Some(download) = self.downloads.get_mut(index) {
                            if !download.is_complete() {
                                download.stop();
                            }
                        }
                    }
                }
            }
        }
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
        let (server, high_id) = match &self.ed2k {
            Some(service) => {
                let status = service.status();
                if status.connected {
                    (
                        status
                            .server_name
                            .clone()
                            .or_else(|| status.server.map(|addr| addr.to_string()))
                            .unwrap_or_else(|| "Not Connected".to_string()),
                        status.high_id,
                    )
                } else {
                    ("Not Connected".to_string(), false)
                }
            }
            None => (
                self.connected_server
                    .clone()
                    .unwrap_or_else(|| "Not Connected".to_string()),
                false,
            ),
        };
        let high_id = if high_id { "True" } else { "False" };
        let edk_downloaded: u64 = self.downloads.iter().map(Download::progress_bytes).sum();
        let edk_uploaded = self
            .ed2k
            .as_ref()
            .map(Ed2kService::uploaded_bytes)
            .unwrap_or(self.credits.uploaded);
        let bt = self
            .bittorrent
            .as_ref()
            .map(|session| bt_metrics(&session.list()))
            .unwrap_or_default();
        let active = self.uploads.active().len();
        let edk_down = self.download_speed();
        let edk_up = self.upload_speed();
        let transfer_lines = format_transfer_status(
            edk_downloaded,
            bt.downloaded,
            edk_uploaded,
            bt.uploaded,
            edk_down,
            bt.down_rate,
            edk_up,
            bt.up_rate,
        );
        format!(
            "Connected to: {server} (Files: {} Users: 0)\n\
             HighID: {high_id}\n\
             {transfer_lines}\
             Connections:{active} (EDK: {active})(BT: 0)\n",
            self.downloads.len(),
        )
    }

    /// Drains commands queued by foreground web requests.
    pub fn take_web_commands(&self) -> Vec<String> {
        match &self.web_state {
            Some(state) => state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take_commands(),
            None => Vec::new(),
        }
    }

    /// Clears the combined-search pending flag once the foreground REPL
    /// drained the queued search commands (preserving it if new commands
    /// arrived meanwhile).
    pub fn finish_web_commands(&self) {
        if let Some(state) = &self.web_state {
            let mut guard = state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard.pending_commands.is_empty() {
                guard.search_pending = false;
            }
        }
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
            KadAction::Firewall => {
                let Some(service) = &self.kad else {
                    return self.render_kad();
                };
                let Some(contact) = service.closest_contact() else {
                    return "kad firewall: no known nodes\n".to_string();
                };
                match service.probe_firewall(&contact, Duration::from_secs(3)) {
                    Ok(Some(ip)) => format!(
                        "kad: UDP firewall open, external ip {}\n",
                        Ipv4Addr::from(ip.to_le_bytes())
                    ),
                    Ok(None) => "kad: no firewall response (firewalled or timeout)\n".to_string(),
                    Err(error) => format!("kad firewall: {error}\n"),
                }
            }
            KadAction::Refresh => {
                let Some(service) = &self.kad else {
                    return self.render_kad();
                };
                match service.refresh() {
                    Ok(count) => format!("kad: refreshed {count} node(s)\n"),
                    Err(error) => format!("kad refresh: {error}\n"),
                }
            }
            KadAction::Lookup(key) => {
                let Some(service) = &self.kad else {
                    return self.render_kad();
                };
                let Some(key) = NodeId::from_hex(&key) else {
                    return "kad search: key must be 32 hex characters\n".to_string();
                };
                match service.lookup_sources(key, Duration::from_secs(5)) {
                    Ok(sources) if sources.is_empty() => {
                        format!("kad: no sources found for {}\n", key.hex())
                    }
                    Ok(sources) => {
                        let mut out =
                            format!("kad: {} source(s) for {}\n", sources.len(), key.hex());
                        for source in sources {
                            let ip = Ipv4Addr::from(source.ip.to_le_bytes());
                            let _ =
                                writeln!(out, "  {ip}:{} tcp={}", source.udp_port, source.tcp_port);
                        }
                        out
                    }
                    Err(error) => format!("kad search: {error}\n"),
                }
            }
            KadAction::SearchKeyword(key) => {
                self.kad_search_results.clear();
                self.kad_search_error = None;
                let Some(key) = NodeId::from_hex(&key) else {
                    let message = "key must be 32 hex characters".to_string();
                    self.kad_search_error = Some(message.clone());
                    return format!("kad searchkey: {message}\n");
                };
                let Some(service) = &self.kad else {
                    let message = "Kad is disabled".to_string();
                    self.kad_search_error = Some(message.clone());
                    return format!("kad searchkey: {message}\n");
                };
                match service.lookup_keywords(key, Duration::from_secs(5)) {
                    Ok(keywords) if keywords.is_empty() => {
                        format!("kad: no keywords found for {}\n", key.hex())
                    }
                    Ok(keywords) => {
                        self.kad_search_results = keywords.clone();
                        let mut out = format!(
                            "kad: {} keyword result(s) for {}\n",
                            keywords.len(),
                            key.hex()
                        );
                        for keyword in keywords {
                            let _ = writeln!(
                                out,
                                "  {} size={} hash={}",
                                keyword.name,
                                keyword.size,
                                hex(&keyword.file_hash)
                            );
                        }
                        out
                    }
                    Err(error) => {
                        self.kad_search_error = Some(error.to_string());
                        format!("kad searchkey: {error}\n")
                    }
                }
            }
            KadAction::Download(index) => match self.download_kad(index) {
                Ok(message) => message,
                Err(error) => format!("kad download: {error}\n"),
            },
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
            (Some(session), _) => format_bt_torrents(&session.list()),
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
                let result = if target.starts_with("magnet:")
                    || target.starts_with("http://")
                    || target.starts_with("https://")
                {
                    session.add_url(&target)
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
        out.push_str(SERVERS_TABLE_BORDER);
        out.push('\n');
        out.push_str(SERVERS_TABLE_HEADER);
        out.push('\n');
        out.push_str(SERVERS_TABLE_BORDER);
        out.push('\n');
        for (index, server) in self.servers.iter().take(limit).enumerate() {
            let name = server.name().unwrap_or("(unnamed)");
            let first = truncate_chars(&format!("{index} {name}:{}", server.port), 34);
            let users = truncate_chars(&server.users().unwrap_or(0).to_string(), 10);
            let files = truncate_chars(&server.files().unwrap_or(0).to_string(), 14);
            let priority = truncate_chars(
                priority_name(self.server_priorities.get(index).copied().unwrap_or(1)),
                8,
            );
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                pad_right(&first, 34),
                pad_left(&users, 10),
                pad_left(&files, 14),
                pad_right(&priority, 8),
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
                item.size64().unwrap_or(0),
                item.sources().unwrap_or(0)
            );
        }
        out
    }

    pub fn last_search_results(&self) -> &[SearchResultItem] {
        &self.search_results
    }
}

fn infer_config_type(raw: &str) -> String {
    if raw.eq_ignore_ascii_case("true") || raw.eq_ignore_ascii_case("false") {
        return "bool".to_string();
    }
    if raw.parse::<i32>().is_ok() {
        return "int".to_string();
    }
    if raw.parse::<f32>().is_ok() && (raw.contains('.') || raw.contains('e') || raw.contains('E')) {
        return "float".to_string();
    }
    "string".to_string()
}

fn parse_config_value(ty: &str, raw: &str) -> Result<Value, String> {
    let invalid = || format!("invalid {ty}: {raw}");
    match ty {
        "bool" => match raw.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok(Value::Bool(true)),
            "false" | "0" => Ok(Value::Bool(false)),
            _ => Err(invalid()),
        },
        "int" => raw.parse().map(Value::Int).map_err(|_| invalid()),
        "uint" => raw.parse().map(Value::UInt).map_err(|_| invalid()),
        "short" => raw.parse().map(Value::Short).map_err(|_| invalid()),
        "ushort" => raw.parse().map(Value::UShort).map_err(|_| invalid()),
        "float" => raw.parse().map(Value::Float).map_err(|_| invalid()),
        "string[]" => Ok(Value::StringArray(
            raw.split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(str::to_string)
                .collect(),
        )),
        // `enum` is rendered as its name; everything else is a string.
        _ => Ok(Value::String(raw.to_string())),
    }
}

/// 3.51 `CTelnetSession.SizeToString`: `0`, `N B`, `N KB` (integer), or a
/// `###0.##`-style value in MB/GB (two decimals, trailing zeros trimmed).
fn speed_to_string(bytes_per_sec: u64) -> String {
    if bytes_per_sec == 0 {
        "0KB/s".to_string()
    } else {
        format!("{}KB/s", (bytes_per_sec / 1024).max(1))
    }
}

fn size_to_string(size: u64) -> String {
    if size == 0 {
        "0".to_string()
    } else if size < 1024 {
        format!("{size} B")
    } else if size < 1024 * 1024 {
        format!("{} KB", size / 1024)
    } else if size < 1024 * 1024 * 1024 {
        format!("{} MB", format_oracle_decimal(size as f32 / 1048576f32))
    } else {
        format!("{} GB", format_oracle_decimal(size as f32 / 1.0737418e9f32))
    }
}

fn format_oracle_decimal(value: f32) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0');
    text.trim_end_matches('.').to_string()
}

/// First `max` chars of `text` (the 3.51 code truncates by substring length).
fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn pad_right(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len < width {
        format!("{text}{}", " ".repeat(width - len))
    } else {
        text.to_string()
    }
}

fn pad_left(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len < width {
        format!("{}{text}", " ".repeat(width - len))
    } else {
        text.to_string()
    }
}

/// Index field of a files-table row: `" n "` under 10, `"nn "` under 100,
/// plain decimal from 100 on (3.51 `m_DisplayFilesList`).
fn files_table_index(index: usize) -> String {
    let text = index.to_string();
    if text.len() < 2 {
        format!(" {text} ")
    } else if text.len() < 3 {
        format!("{text} ")
    } else {
        text
    }
}

fn priority_name(priority: u8) -> &'static str {
    match priority {
        lphant_ed2k::download::PRIORITY_LOW => "Low",
        lphant_ed2k::download::PRIORITY_NORMAL => "Normal",
        lphant_ed2k::download::PRIORITY_HIGH => "High",
        lphant_ed2k::download::PRIORITY_VERY_HIGH => "VeryHigh",
        lphant_ed2k::download::PRIORITY_VERY_LOW => "VeryLow",
        lphant_ed2k::download::PRIORITY_AUTO => "Auto",
        _ => "Unknown",
    }
}

fn state_name(state: u8) -> &'static str {
    match state {
        lphant_ed2k::download::STATE_READY => "Ready",
        lphant_ed2k::download::STATE_PAUSE => "Paused",
        lphant_ed2k::download::STATE_STOPPED => "Stopped",
        lphant_ed2k::download::STATE_COMPLETING => "Completing",
        lphant_ed2k::download::STATE_COMPLETE => "Complete",
        _ => "Unknown",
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

fn is_retryable_peer_error(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::TimedOut
            | io::ErrorKind::WouldBlock
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::UnexpectedEof
            | io::ErrorKind::BrokenPipe
            | io::ErrorKind::NotFound
            | io::ErrorKind::NotConnected
    )
}

fn transfer_attempts(download: &Download) -> usize {
    match download.down_priority {
        lphant_ed2k::download::PRIORITY_HIGH => 2,
        lphant_ed2k::download::PRIORITY_VERY_HIGH => 3,
        lphant_ed2k::download::PRIORITY_AUTO => 2,
        _ => 1,
    }
}

fn register_completed_downloads(
    service: &Ed2kService,
    downloads: &lphant_ed2k::download::DownloadQueue,
    completed_paths: &HashMap<[u8; 16], PathBuf>,
) {
    for download in downloads.iter().filter(|download| download.is_complete()) {
        let Some(path) = completed_paths.get(&download.file_hash) else {
            continue;
        };
        if path.exists() {
            let _ = service.share_download(download, path.clone());
        }
    }
}

fn share_shared_folders(service: &Ed2kService, config: &Config) {
    let Some(folders) = config.get_string_array("SharedFolders") else {
        return;
    };
    for folder in folders {
        let folder = folder.trim();
        if folder.is_empty() {
            continue;
        }
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for path in files {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name.starts_with('.')
                || name.ends_with(".part")
                || name.ends_with(".part.met")
                || name.ends_with(".part.met.tmp")
                || name.ends_with(".part.met.backup")
            {
                continue;
            }
            let Ok(metadata) = fs::metadata(&path) else {
                continue;
            };
            if metadata.len() == 0 {
                continue;
            }
            let Ok(hash) = lphant_core::ed2k::hash_file(&path) else {
                continue;
            };
            let _ = service.share_file(hash, name.to_string(), metadata.len(), path);
        }
    }
}

fn write_part_met(dir: &Path, stem: &str, download: &Download) -> Result<(), String> {
    let tmp_path = dir.join(format!("{stem}.part.met.tmp"));
    let met_path = dir.join(format!("{stem}.part.met"));
    let mut file = fs::File::create(&tmp_path)
        .map_err(|error| format!("create {}: {error}", tmp_path.display()))?;
    download
        .to_part_file(now_secs(), Vec::new())
        .write(&mut file)
        .map_err(|error| format!("write {}: {error}", tmp_path.display()))?;
    file.flush()
        .map_err(|error| format!("write {}: {error}", tmp_path.display()))?;
    drop(file);
    fs::rename(&tmp_path, &met_path).map_err(|error| {
        let _ = fs::remove_file(&tmp_path);
        format!(
            "rename {} -> {}: {error}",
            tmp_path.display(),
            met_path.display()
        )
    })
}

fn part_sidecar_paths(part_path: &Path) -> Vec<PathBuf> {
    let Some(parent) = part_path.parent() else {
        return Vec::new();
    };
    let Some(stem) = part_path.file_stem().and_then(|stem| stem.to_str()) else {
        return Vec::new();
    };
    [".part.met", ".part.met.backup", ".part.met.tmp"]
        .into_iter()
        .map(|suffix| parent.join(format!("{stem}{suffix}")))
        .collect()
}

fn move_download_file(source: &Path, target: &Path) -> Result<(), String> {
    if source == target {
        return Ok(());
    }
    if target.exists() {
        return Err(format!("destination already exists: {}", target.display()));
    }
    match fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(source, target).map_err(|error| {
                format!("move {} -> {}: {error}", source.display(), target.display())
            })?;
            if let Err(error) = fs::remove_file(source) {
                let _ = fs::remove_file(target);
                return Err(format!("remove {}: {error}", source.display()));
            }
            Ok(())
        }
    }
}

fn sanitize_download_name(name: &str, file_hash: &[u8; 16]) -> String {
    let sanitized: String = name
        .chars()
        .map(|character| {
            if character == '/' || character == '\\' || character == '\0' || character.is_control()
            {
                '_'
            } else {
                character
            }
        })
        .collect();
    let trimmed = sanitized.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return format!("lphant-{}", hex(file_hash));
    }
    if trimmed.len() <= 200 {
        return trimmed.to_string();
    }
    let suffix = format!("-{}", &hex(file_hash)[..8]);
    let mut end = 0;
    for (index, character) in trimmed.char_indices() {
        let next = index + character.len_utf8();
        if next + suffix.len() > 200 {
            break;
        }
        end = next;
    }
    format!("{}{}", &trimmed[..end], suffix)
}

fn unique_download_path(dir: &Path, name: &str, file_hash: &[u8; 16]) -> PathBuf {
    let file_name = sanitize_download_name(name, file_hash);
    let candidate = dir.join(&file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(&file_name);
    let (stem, extension) = match (
        path.file_stem().and_then(|stem| stem.to_str()),
        path.extension().and_then(|extension| extension.to_str()),
    ) {
        (Some(stem), Some(extension)) if !stem.is_empty() => {
            (stem.to_string(), format!(".{extension}"))
        }
        _ => (file_name.clone(), String::new()),
    };
    let mut index = 1u32;
    loop {
        let alternate = dir.join(format!("{stem} ({index}){extension}"));
        if !alternate.exists() {
            return alternate;
        }
        index += 1;
    }
}

fn copy_snapshot(target: &mut WebState, snapshot: WebState) {
    target.version = snapshot.version;
    target.downloads = snapshot.downloads;
    target.servers = snapshot.servers;
    target.server_entries = snapshot.server_entries;
    target.ed2k_connection = snapshot.ed2k_connection;
    target.shared_files = snapshot.shared_files;
    target.uploads = snapshot.uploads;
    target.config = snapshot.config;
    target.config_types = snapshot.config_types;
    target.kad = snapshot.kad;
    target.bittorrent = snapshot.bittorrent;
    target.ed2k_search_results = snapshot.ed2k_search_results;
    target.ed2k_search_error = snapshot.ed2k_search_error;
    target.kad_search_results = snapshot.kad_search_results;
    target.kad_search_error = snapshot.kad_search_error;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct BtMetrics {
    downloaded: u64,
    uploaded: u64,
    down_rate: u64,
    up_rate: u64,
}

fn bt_metrics(torrents: &[BtTorrent]) -> BtMetrics {
    BtMetrics {
        downloaded: torrents.iter().map(|torrent| torrent.progress_bytes).sum(),
        uploaded: torrents.iter().map(|torrent| torrent.uploaded_bytes).sum(),
        down_rate: torrents
            .iter()
            .map(|torrent| torrent.download_bytes_per_sec)
            .sum(),
        up_rate: torrents
            .iter()
            .map(|torrent| torrent.upload_bytes_per_sec)
            .sum(),
    }
}

fn format_bt_torrents(torrents: &[BtTorrent]) -> String {
    if torrents.is_empty() {
        return "bt: 0 torrents\n".to_string();
    }
    let mut out = format!("bt: {} torrents\n", torrents.len());
    for torrent in torrents {
        let _ = writeln!(
            out,
            "  {:>3} {:<8} {:>6.1}% {}/{} uploaded={} {}",
            torrent.id,
            torrent.state,
            torrent.percent(),
            torrent.progress_bytes,
            torrent.total_bytes,
            torrent.uploaded_bytes,
            torrent.name.as_deref().unwrap_or(&torrent.info_hash)
        );
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn format_transfer_status(
    edk_downloaded: u64,
    bt_downloaded: u64,
    edk_uploaded: u64,
    bt_uploaded: u64,
    edk_down: u64,
    bt_down: u64,
    edk_up: u64,
    bt_up: u64,
) -> String {
    let downloaded = edk_downloaded.saturating_add(bt_downloaded);
    let uploaded = edk_uploaded.saturating_add(bt_uploaded);
    let down = edk_down.saturating_add(bt_down);
    let up = edk_up.saturating_add(bt_up);
    format!(
        "Downloaded:{downloaded} (EDK: {edk_downloaded})(BT: {bt_downloaded})(Webcache: 0)\n\
         Uploaded:{uploaded} (EDK: {edk_uploaded})(BT: {bt_uploaded})\n\
         Avg. Down speed:{edk_down}\n\
         Download Speed:{down} (EDK: {edk_down})(BT: {bt_down})\n\
         Upload Speed:{up} (EDK: {edk_up})(BT: {bt_up})\n"
    )
}

fn bt_row(torrent: BtTorrent) -> BtRow {
    BtRow {
        id: torrent.id,
        name: torrent.name.unwrap_or_else(|| torrent.info_hash.clone()),
        state: torrent.state,
        progress_bytes: torrent.progress_bytes,
        total_bytes: torrent.total_bytes,
        uploaded_bytes: torrent.uploaded_bytes,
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
    #![allow(clippy::while_let_loop)]

    use super::*;
    use lphant_core::md4::md4;
    use lphant_ed2k::{
        AcceptUploadRequest, BlockRequest, ClientCommand, ClientCommandExt, ClientHello,
        FileStatus, FileTag, Packet, ProtocolType, SendingPart, Tag, TagId, TagValue, UploadPeer,
    };
    use lphant_kad::KadKeyword;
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
    fn kad_source_lookup_is_repeated_after_ttl() {
        let mut session = Session::new(Config::new("0.02"), Vec::new());
        let hash = [0xAB; 16];
        let now = Instant::now();
        assert!(session.kad_lookup_due(&hash, now));
        session.kad_lookup_done.insert(hash, now);
        assert!(
            !session.kad_lookup_due(&hash, now + KAD_SOURCE_LOOKUP_TTL - Duration::from_secs(1))
        );
        assert!(session.kad_lookup_due(&hash, now + KAD_SOURCE_LOOKUP_TTL));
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
            download_bytes_per_sec: 0,
            upload_bytes_per_sec: 128,
            finished: true,
            error: None,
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

        let row = bt_row(torrent);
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
            response.contains("\"kad\":{\"addr\":\"0.0.0.0:"),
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

        let session = Session::load_with_services(
            Some(&config_path),
            None,
            None,
            &ServiceConfig {
                ed2k_server: Some("127.0.0.1:1".parse().unwrap()),
                ..ServiceConfig::default()
            },
        );
        let files = session.ed2k.as_ref().unwrap().shared_files();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].name, "folder.bin");
        assert_eq!(files[0].file_hash, md4(&data));
        assert_eq!(files[0].size, data.len() as u64);
        assert_eq!(files[0].path, shared.join("folder.bin"));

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
        session
            .web_state
            .as_ref()
            .unwrap()
            .write()
            .unwrap()
            .search_pending = true;
        session.finish_web_commands();
        assert!(
            !session
                .web_state
                .as_ref()
                .unwrap()
                .read()
                .unwrap()
                .search_pending
        );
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
            config_page.contains("<code>MaxConnections</code>"),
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
        assert!(session.servers.iter().any(|server| {
            server.ip == u32::from_le_bytes([10, 0, 0, 2]) && server.port == 4661
        }));
        assert!(session.servers.iter().any(|server| {
            server.ip == u32::from_le_bytes([10, 0, 0, 3]) && server.port == 4662
        }));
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

        queued.join().unwrap();
        let _ = std::fs::remove_dir_all(dir);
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
        assert_eq!(session.config.properties.len(), 41);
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

        session.start_web(0, None).unwrap();
        let snapshot = session.web_snapshot();
        assert_eq!(snapshot.config.len(), 41);
        assert_eq!(snapshot.config_types.len(), 41);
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
        assert_eq!(created.properties.len(), 41);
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
        for key in OBSOLETE_CONFIG_KEYS {
            assert!(migrated.get(key).is_none(), "obsolete key {key} kept");
        }
        let session = Session::load(Some(&path), None);
        assert_eq!(session.config_error, None);
        assert_eq!(session.config.get_int("MaxConnections"), Some(111));
        assert_eq!(session.config.get_ushort("BTListenPort"), Some(51413));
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
        assert_eq!(session.config.properties.len(), 41);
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
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "lphant-session-resume-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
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
        // Defaults: 55 KB/s down, 10 KB/s up; idle engines split 50/50.
        assert_eq!(session.rate.total_download_bps, Some(55 * 1024));
        assert_eq!(session.rate.total_upload_bps, Some(10 * 1024));
        assert_eq!(
            session.rate.edk_download_limiter.limit_bps(),
            Some(55 * 512)
        );
        assert_eq!(session.rate.edk_upload_limiter.limit_bps(), Some(10 * 512));

        let output = session.set_config_value("MaxDownloadRate", "100");
        assert!(output.starts_with("MaxDownloadRate = "), "{output}");
        assert_eq!(session.rate.total_download_bps, Some(100 * 1024));
        assert_eq!(
            session.rate.edk_download_limiter.limit_bps(),
            Some(100 * 512)
        );

        // 0 means unlimited in both directions.
        session.set_config_value("MaxDownloadRate", "0");
        session.set_config_value("MaxUploadRate", "0");
        assert_eq!(session.rate.total_download_bps, None);
        assert_eq!(session.rate.total_upload_bps, None);
        assert_eq!(session.rate.edk_download_limiter.limit_bps(), None);
        assert_eq!(session.rate.edk_upload_limiter.limit_bps(), None);
    }
}
