//! CLI session state and command rendering.
//!
//! Wires the parsed commands to the working pieces: `config.xml`,
//! `server.met`, server login and search (blocking TCP).

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::io::Write as _;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lphant_bittorrent::{BtConfig, BtSession, BtTorrent, BtTrackerProbe, TorrentInfo};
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
use lphant_ed2k::service::{Ed2kConfig, Ed2kService, SharedFile, TransferEvent};
use lphant_ed2k::{
    global_search_udp, global_sources_udp, merge_search_results, parse_server_list,
    CallbackResponse, CreditLedger, Download, GlobalSourceScheduler, IdChange, LoginRequest,
    SearchResultItem, ServerCommand, ServerConnection, ServerIdent, ServerListEntry, UploadQueue,
};
use lphant_hybrid::{
    format_ed2k_link, match_confidence, BtHybridWorker, HybridBtConfig, HybridFile, HybridSpec,
    MatchConfidence,
};
use lphant_ipfilter::{IpFilter, IpFilterHandle, DEFAULT_FILTER_LEVEL};
use lphant_kad::{KadKeyword, KadService, KadSource, KadValue, NodeId};
use lphant_portmap::{PortForwardService, PortForwardStatus, PortProtocol, PortRequest};
use lphant_web::{
    AutoMatchRow, BtDhtRow, BtPeerRow, BtRow, BtTrackerRow, DownloadRow, Ed2kConnectionRow, KadRow,
    MatchRow, Network, PortForwardRow, SearchRow, ServerRow, SharedRow, StartupDiagRow, UploadRow,
    WebServer, WebState,
};

use crate::command::{
    help_text, BtAction, Command, FilesFilter, IpFilterAction, KadAction, MatchEngine,
    MatchRequest, PriorityTarget, SearchSort,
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
const BT_PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const DIRECT_PEER_READ_TIMEOUT: Duration = Duration::from_secs(30);
const DIRECT_SOURCE_LOOKUP_TIMEOUT: Duration = Duration::from_secs(2);

/// Network services started by the engine.
#[derive(Debug, Clone, Default)]
pub struct ServiceConfig {
    /// Kademlia UDP port (`None` = decide from config).
    pub kad_port: Option<u16>,
    /// BitTorrent TCP listen port (`None` = decide from config).
    pub bt_port: Option<u16>,
    /// Incoming seeding listener port for hybrid downloads (`None` = decide
    /// from config `HybridListenPort`; `Some(0)` forces an ephemeral port).
    pub hybrid_port: Option<u16>,
    /// BitTorrent download folder (defaults to `--download-dir` or `.`).
    pub bt_dir: Option<PathBuf>,
    /// Web interface port (`None` = decide from config).
    pub web_port: Option<u16>,
    /// Web interface password (`None` = no login).
    pub web_password: Option<String>,
    /// eDonkey server kept alive by the background service.
    pub ed2k_server: Option<SocketAddr>,
    /// Start NAT-PMP/UPnP port forwarding when `UPNPEnabled` is true.
    pub enable_port_forwarding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileNote {
    comment: String,
    rating: u8,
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
    /// Last LowID callback error (cleared after a successful callback).
    pub callback_error: Option<String>,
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
    /// Hybrid attachments: torrent id -> attached ed2k links.
    bt_attachments: HashMap<usize, Vec<String>>,
    /// Hybrid downloads keyed by the eDonkey file hash.
    hybrids: HashMap<[u8; 16], HybridDownload>,
    /// Torrent id -> hybrid eDonkey file hash.
    bt_hybrids: HashMap<usize, [u8; 16]>,
    /// Attach requests waiting for librqbit to resolve magnet metadata.
    pending_hybrid_attachments: Vec<(usize, String)>,
    /// Resolved incoming seeding port for hybrid BitTorrent workers
    /// (`None` = bind an ephemeral port).
    hybrid_listen_port: Option<u16>,
    /// Directory holding librqbit persistence and the cumulative BitTorrent
    /// uploaded-bytes sidecar.
    bt_persistence_dir: Option<PathBuf>,
    /// Download directory used by the BitTorrent session.
    bt_download_dir: Option<PathBuf>,
    /// BitTorrent info hashes already copied to the incoming shared folder.
    bt_copied: HashSet<String>,
    /// Failed copy attempts keyed by info hash, with retry deadline.
    bt_copy_failed: HashMap<String, Instant>,
    /// Seeding idle tracker per info hash: last activity time and uploaded bytes.
    bt_seed_idle: HashMap<String, (Instant, u64)>,
    /// Completed torrents already seen for completion-script dispatch.
    bt_completed_seen: HashSet<String>,
    /// Cumulative uploaded bytes per BitTorrent info hash, surviving restart.
    bt_uploaded_totals: HashMap<String, BtUploadedTotal>,
    bt_uploaded_dirty: bool,
    bt_uploaded_last_save: Instant,
    /// Last cross-network candidate query and results.
    match_query: String,
    match_candidates: Vec<MatchCandidate>,
    match_error: Option<String>,
    /// Automatic cross-network matching state per managed torrent id.
    auto_matches: HashMap<usize, AutoMatchEntry>,
    auto_match_tx: Sender<AutoMatchResult>,
    auto_match_rx: Receiver<AutoMatchResult>,
    /// Last explicit tracker diagnostic results per managed torrent id.
    bt_tracker_probes: HashMap<usize, BtProbeCache>,
    pub kad: Option<Arc<KadService>>,
    pub kad_error: Option<String>,
    pub bittorrent: Option<Arc<BtSession>>,
    pub bt_error: Option<String>,
    pub web_state: Option<Arc<RwLock<WebState>>>,
    pub web_addr: Option<SocketAddr>,
    pub web_error: Option<String>,
    pub ed2k: Option<Ed2kService>,
    pub ed2k_error: Option<String>,
    port_forward: Option<PortForwardService>,
    ip_filter: IpFilterHandle,
    ip_filter_error: Option<String>,
    disk_free_bytes: Option<u64>,
    disk_checked_at: Option<Instant>,
    /// Persistent comment/rating notes keyed by eDonkey file hash.
    file_notes: HashMap<[u8; 16], FileNote>,
    /// Last `(mtime, len)` imported per `.torrent` path from `BTWatchDir`.
    bt_watch_seen: HashMap<PathBuf, (Option<SystemTime>, u64)>,
    bt_watch_checked_at: Instant,
    /// Adaptive polling fallback for `BTWatchDir`: 2 s growing to 30 s while
    /// the directory is unchanged, reset on additions/removals/modifications.
    bt_watch_backoff: WatchBackoff,
    kad_shared_publisher: KadSharedPublisher,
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
    /// Legacy UDP `GlobalGetSources` lookups across every known server, used
    /// when the connected server's TCP `GetSources` returns no sources.
    global_source_queries: Vec<GlobalSourceQuery>,
    global_lookup_inflight: HashSet<[u8; 16]>,
    global_lookup_done: HashMap<[u8; 16], Instant>,
    global_source_cache: HashMap<[u8; 16], Vec<Source>>,
    global_source_scheduler: GlobalSourceScheduler,
    /// Final paths of completed downloads (after `.part` -> real name).
    completed_paths: HashMap<[u8; 16], PathBuf>,
    /// Startup/shared-hash diagnostics exposed in `status` and `/metrics`
    /// to locate large rehashes and BitTorrent restore work. SharedFolders
    /// fields are frozen after the startup/first scan pass.
    startup_diag: StartupDiagnostics,
    /// Whether the startup SharedFolders diagnostic snapshot is closed.
    startup_shared_diag_frozen: bool,
    /// Suppresses repeated `shared cache:` journal lines on unchanged scans.
    shared_cache_log: SharedCacheLogState,
    /// Post-startup SharedFolders cache/hash activity counters.
    shared_cache_runtime: SharedCacheRuntimeStats,
    /// Start instant of a BitTorrent restore that still has initializing
    /// torrents; cleared once they settle or no restore is pending.
    bt_restore_started_at: Option<Instant>,
    /// Last observed paths/metadata of SharedFolders files used to trigger
    /// a live rescan when entries are added, moved or removed.
    shared_folders_stamp: Vec<(PathBuf, Option<(SystemTime, u64)>)>,
    /// Last time `shared_folders_stamp` was compared (throttles rescans).
    shared_folders_checked_at: Instant,
    /// Adaptive polling fallback for `SharedFolders`: 2 s growing to 30 s
    /// while the folder stamp is unchanged, reset on any entry change.
    shared_folders_backoff: WatchBackoff,
    /// Session start used to accept cached large-file hashes whose mtime was
    /// bumped by a torrent restart (same path/size, mtime near startup).
    shared_folders_started_at: SystemTime,
    /// Extra grace deadline set when BitTorrent restore settles so an mtime
    /// touched at the end of a slow fastresume/full check still reuses the
    /// cached SharedFolders hash instead of rehashing a huge file.
    shared_folders_restore_grace_until: Option<SystemTime>,
    /// Background SharedFolders scan in flight (hashing runs off the main loop).
    shared_folders_scan: Option<Receiver<SharedFolderScanResult>>,
    /// Background hash jobs for large stable SharedFolders files, so one huge
    /// file never blocks sharing other files in the same folder.
    shared_folder_hash_jobs: Vec<SharedFolderHashJob>,
    /// Hashes cached by path/metadata to avoid rehashing unchanged files.
    shared_folders_hashes: SharedFolderHashCache,
    /// Whether the last scan deferred unstable files (retry next interval).
    shared_folders_deferred: bool,
    /// Download speed samples per file hash (for `status`/`files`/web).
    download_speeds: HashMap<[u8; 16], SpeedSample>,
    /// Per-peer upload speed samples keyed by user hash (for Home Uploads).
    upload_speeds: HashMap<[u8; 16], SpeedSample>,
    /// Upload-byte counter sample for `status`.
    last_uploaded: Cell<u64>,
    last_upload_at: Cell<Instant>,
    rate: RateControl,
}

const WATCH_POLL_INITIAL: Duration = Duration::from_secs(2);
const WATCH_POLL_MAX: Duration = Duration::from_secs(30);

/// Adaptive polling fallback when no OS directory watch is available: scan at
/// 2 s, doubling the interval up to 30 s while entries stay unchanged and
/// returning to 2 s as soon as an add/remove/rename/modification is seen.
#[derive(Debug, Clone)]
struct WatchBackoff {
    interval: Duration,
}

impl Default for WatchBackoff {
    fn default() -> Self {
        Self {
            interval: WATCH_POLL_INITIAL,
        }
    }
}

impl WatchBackoff {
    fn interval(&self) -> Duration {
        self.interval
    }

    fn note_change(&mut self) {
        self.interval = WATCH_POLL_INITIAL;
    }

    fn note_unchanged(&mut self) {
        self.interval = self.interval.saturating_mul(2).min(WATCH_POLL_MAX);
    }
}

#[derive(Debug, Clone, Copy)]
struct SpeedSample {
    bytes: u64,
    at: Instant,
    per_sec: u64,
}

type KadSourceQuery = ([u8; 16], Receiver<([u8; 16], Vec<Source>)>);
type GlobalSourceQuery = ([u8; 16], Receiver<([u8; 16], Vec<Source>)>);
#[derive(Debug, Clone)]
struct SharedFolderFile {
    path: PathBuf,
    name: String,
    size: u64,
    hash: [u8; 16],
    part_hashes: Vec<[u8; 16]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SharedFolderHashEntry {
    modified: Option<SystemTime>,
    len: u64,
    hash: [u8; 16],
    part_hashes: Vec<[u8; 16]>,
}

type SharedFolderHashCache = HashMap<PathBuf, SharedFolderHashEntry>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct StartupDiagnostics {
    shared_cache_exact: u64,
    shared_cache_grace: u64,
    shared_cache_miss: u64,
    shared_cache_deferred: u64,
    shared_hash_bytes: u64,
    shared_hash_nanos: u64,
    bt_restore_nanos: u64,
    bt_restore_torrents: u64,
    bt_restore_state: String,
    bt_restore_settled_nanos: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SharedCacheDecisions {
    exact: u64,
    grace: u64,
    miss: u64,
    deferred: u64,
}

impl SharedCacheDecisions {
    fn total(self) -> u64 {
        self.exact
            .saturating_add(self.grace)
            .saturating_add(self.miss)
            .saturating_add(self.deferred)
    }

    fn add_to(self, diag: &mut StartupDiagnostics) {
        diag.shared_cache_exact = diag.shared_cache_exact.saturating_add(self.exact);
        diag.shared_cache_grace = diag.shared_cache_grace.saturating_add(self.grace);
        diag.shared_cache_miss = diag.shared_cache_miss.saturating_add(self.miss);
        diag.shared_cache_deferred = diag.shared_cache_deferred.saturating_add(self.deferred);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SharedCacheRuntimeStats {
    scans: u64,
    exact: u64,
    grace: u64,
    miss: u64,
    deferred: u64,
    hashed_bytes: u64,
    hashed_nanos: u64,
}

impl SharedCacheRuntimeStats {
    fn record_scan(&mut self, decisions: SharedCacheDecisions) {
        self.scans = self.scans.saturating_add(1);
        self.exact = self.exact.saturating_add(decisions.exact);
        self.grace = self.grace.saturating_add(decisions.grace);
        self.miss = self.miss.saturating_add(decisions.miss);
        self.deferred = self.deferred.saturating_add(decisions.deferred);
    }

    fn record_hash(&mut self, bytes: u64, nanos: u64) {
        self.hashed_bytes = self.hashed_bytes.saturating_add(bytes);
        self.hashed_nanos = self.hashed_nanos.saturating_add(nanos);
    }
}

#[derive(Debug, Default)]
struct SharedCacheLogState {
    last_decisions: Option<SharedCacheDecisions>,
    emitted: u64,
}

impl SharedCacheLogState {
    /// Returns a log line only on the first pass or when the cache decision
    /// summary actually changes; repeated scans with identical decisions are
    /// suppressed to avoid journal spam.
    fn observe(&mut self, decisions: SharedCacheDecisions) -> Option<String> {
        if self.last_decisions == Some(decisions) {
            return None;
        }
        self.last_decisions = Some(decisions);
        if decisions.total() == 0 {
            return None;
        }
        self.emitted = self.emitted.saturating_add(1);
        Some(format!(
            "shared cache: exact={} grace={} miss={} deferred={}",
            decisions.exact, decisions.grace, decisions.miss, decisions.deferred
        ))
    }
}

struct SharedFolderScanResult {
    files: Vec<SharedFolderFile>,
    hashes: SharedFolderHashCache,
    deferred: Vec<PathBuf>,
    hashed_bytes: u64,
    hash_nanos: u64,
}

struct SharedFolderHashOutcome {
    file_hash: [u8; 16],
    part_hashes: Vec<[u8; 16]>,
    bytes: u64,
    nanos: u64,
}

struct SharedFolderHashJob {
    path: PathBuf,
    modified: Option<SystemTime>,
    len: u64,
    receiver: Receiver<Option<SharedFolderHashOutcome>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BtSource {
    Url(String),
    File(Vec<u8>),
}

struct HybridDownload {
    file: Arc<HybridFile>,
    spec: HybridSpec,
    part_path: PathBuf,
    worker: Option<BtHybridWorker>,
    edk_active: bool,
    stopped: bool,
    finalized: bool,
}

#[derive(Debug, Clone)]
struct AutoMatchEntry {
    query: String,
    /// `pending`, `searching`, `done`, `error` or `skipped`.
    status: String,
    candidates: Vec<MatchCandidate>,
    error: Option<String>,
    attempts: u8,
    next_attempt: Option<Instant>,
    in_flight: bool,
}

struct AutoMatchResult {
    torrent_id: usize,
    ed2k: Result<Vec<SearchResultItem>, String>,
    kad: Result<Vec<KadKeyword>, String>,
}

#[derive(Debug, Clone, Copy, Default)]
struct BtUploadedTotal {
    cumulative: u64,
    last_raw: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchCandidate {
    pub source: String,
    pub name: String,
    pub size: u64,
    pub confidence: MatchConfidence,
    pub hash: String,
    pub torrent_id: Option<usize>,
    pub torrent_file: Option<PathBuf>,
    pub ed2k_link: Option<String>,
    pub attachable: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
struct BtProbeCache {
    checked_at: Instant,
    probes: Vec<BtTrackerProbe>,
}

const BT_STATE_MAGIC: &[u8] = b"LPHBT1\n";
const BT_STATE_MAX_ENTRY_BYTES: usize = 64 * 1024 * 1024;

/// Combined bandwidth budget shared by eDonkey and BitTorrent.
/// Local clock values needed by the alternative speed schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalClock {
    /// `0` = Monday .. `6` = Sunday.
    weekday: u8,
    minutes: u16,
}

/// Alternative speed schedule window parsed from config strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScheduleWindow {
    start_minutes: u16,
    end_minutes: u16,
    /// Bit 0 = Monday .. bit 6 = Sunday.
    days_mask: u8,
}

fn parse_schedule_minutes(raw: &str) -> Option<u16> {
    let (hour, minute) = raw.trim().split_once(':')?;
    let hour: u16 = hour.trim().parse().ok()?;
    let minute: u16 = minute.trim().parse().ok()?;
    if hour > 24 || minute > 59 || (hour == 24 && minute != 0) {
        return None;
    }
    Some(hour * 60 + minute)
}

fn parse_schedule_days(raw: &str) -> Option<u8> {
    let mut mask = 0u8;
    for token in raw.split(',') {
        let token = token.trim().to_ascii_lowercase();
        if token.is_empty() {
            continue;
        }
        let bit = match token.as_str() {
            "mon" | "monday" | "0" => 0,
            "tue" | "tuesday" | "1" => 1,
            "wed" | "wednesday" | "2" => 2,
            "thu" | "thursday" | "3" => 3,
            "fri" | "friday" | "4" => 4,
            "sat" | "saturday" | "5" => 5,
            "sun" | "sunday" | "6" => 6,
            "weekdays" => {
                mask |= 0b0001_1111;
                continue;
            }
            "weekends" => {
                mask |= 0b0110_0000;
                continue;
            }
            _ => return None,
        };
        mask |= 1 << bit;
    }
    (mask != 0).then_some(mask)
}

fn parse_schedule_window(start: &str, end: &str, days: &str) -> Option<ScheduleWindow> {
    let start_minutes = parse_schedule_minutes(start)?;
    let end_minutes = parse_schedule_minutes(end)?;
    let days_mask = parse_schedule_days(days)?;
    (start_minutes != end_minutes).then_some(ScheduleWindow {
        start_minutes,
        end_minutes,
        days_mask,
    })
}

fn schedule_window_active(window: ScheduleWindow, clock: LocalClock) -> bool {
    let day_bit = |weekday: u8| 1u8 << (weekday % 7);
    let minute = clock.minutes;
    if window.start_minutes < window.end_minutes {
        return window.days_mask & day_bit(clock.weekday) != 0
            && minute >= window.start_minutes
            && minute < window.end_minutes;
    }
    // Overnight window: after start belongs to today, before end to the
    // previous day's selected slot.
    if minute >= window.start_minutes {
        return window.days_mask & day_bit(clock.weekday) != 0;
    }
    if minute < window.end_minutes {
        return window.days_mask & day_bit((clock.weekday + 6) % 7) != 0;
    }
    false
}

fn local_clock_now() -> Option<LocalClock> {
    #[cfg(unix)]
    {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        // SAFETY: `tm` is valid writable storage and `localtime_r` is
        // thread-safe on Unix.
        if unsafe { libc::localtime_r(&seconds, &mut tm) }.is_null() {
            return None;
        }
        let weekday = match tm.tm_wday {
            0 => 6, // Sunday -> index 6
            1..=6 => (tm.tm_wday - 1) as u8,
            _ => return None,
        };
        let hour = u16::try_from(tm.tm_hour).ok()?;
        let minute = u16::try_from(tm.tm_min).ok()?;
        Some(LocalClock {
            weekday,
            minutes: hour * 60 + minute,
        })
    }
    #[cfg(not(unix))]
    {
        None
    }
}

struct RateControl {
    total_download_bps: Option<u64>,
    total_upload_bps: Option<u64>,
    total_write_bps: Option<u64>,
    alt_active: bool,
    edk_download_limiter: Arc<TokenBucket>,
    edk_upload_limiter: Arc<TokenBucket>,
    write_limiter: Arc<TokenBucket>,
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

    fn write_limit_bps(config: &Config) -> Option<u64> {
        Self::parse_bps(config, "MaxWriteRate")
    }

    fn limits_at(config: &Config, clock: Option<LocalClock>) -> (Option<u64>, Option<u64>, bool) {
        let base_download = Self::parse_bps(config, "MaxDownloadRate");
        let base_upload = Self::parse_bps(config, "MaxUploadRate");
        let alt_active = config.get_bool("AltSpeedEnabled").unwrap_or(false)
            && clock.is_some_and(|clock| {
                let start = config.get_string("AltScheduleStart").unwrap_or("00:00");
                let end = config.get_string("AltScheduleEnd").unwrap_or("07:00");
                let days = config
                    .get_string("AltScheduleDays")
                    .unwrap_or("Mon,Tue,Wed,Thu,Fri,Sat,Sun");
                parse_schedule_window(start, end, days)
                    .is_some_and(|window| schedule_window_active(window, clock))
            });
        if alt_active {
            (
                Self::parse_bps(config, "AltDownloadRate").or(base_download),
                Self::parse_bps(config, "AltUploadRate").or(base_upload),
                true,
            )
        } else {
            (base_download, base_upload, false)
        }
    }

    fn new(config: &Config) -> Self {
        let (total_download_bps, total_upload_bps, alt_active) =
            Self::limits_at(config, local_clock_now());
        let total_write_bps = Self::write_limit_bps(config);
        let (edk_down, bt_down) = allocate_rate_limits(total_download_bps, false, false, 0, 0);
        let (edk_up, bt_up) = allocate_rate_limits(total_upload_bps, false, false, 0, 0);
        Self {
            total_download_bps,
            total_upload_bps,
            total_write_bps,
            alt_active,
            edk_download_limiter: Arc::new(TokenBucket::new(edk_down)),
            edk_upload_limiter: Arc::new(TokenBucket::new(edk_up)),
            write_limiter: Arc::new(TokenBucket::new(total_write_bps)),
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

    fn refresh_totals(&mut self, config: &Config, clock: Option<LocalClock>) -> bool {
        let (download, upload, alt_active) = Self::limits_at(config, clock);
        let write = Self::write_limit_bps(config);
        let changed = download != self.total_download_bps
            || upload != self.total_upload_bps
            || write != self.total_write_bps
            || alt_active != self.alt_active;
        self.total_download_bps = download;
        self.total_upload_bps = upload;
        self.total_write_bps = write;
        self.alt_active = alt_active;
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
/// same file hash before retries query Kad again (aMule default 30 min).
const KAD_SOURCE_LOOKUP_TTL: Duration = Duration::from_secs(30 * 60);
/// eDonkey source re-ask interval for global UDP lookups (aMule default 15m).
const GLOBAL_SOURCE_LOOKUP_TTL: Duration = Duration::from_secs(15 * 60);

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
        if config.get("HybridListenPort").is_none() {
            config.set("HybridListenPort", "ushort", Value::UShort(0));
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

fn resolve_hybrid_listen_port(override_port: Option<u16>, configured: Option<u16>) -> Option<u16> {
    match override_port {
        Some(0) => None,
        Some(port) => Some(port),
        None => configured.filter(|port| *port != 0),
    }
}

/// Builds the port mappings requested from the gateway. Only ports with an
/// active listener are included; duplicates (for example a shared eDonkey/Kad
/// UDP port) are mapped once.
fn build_port_mapping_requests(
    config: &Config,
    ed2k_active: bool,
    kad_port: Option<u16>,
    bt_listen_port: Option<u16>,
    hybrid_listen_port: Option<u16>,
) -> Vec<PortRequest> {
    let mut requests = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |protocol: PortProtocol, port: u16, description: &str| {
        if port != 0 && seen.insert((protocol, port)) {
            requests.push(PortRequest::new(protocol, port, description));
        }
    };
    if ed2k_active {
        push(
            PortProtocol::Tcp,
            config.get_ushort("TCPPort").unwrap_or(4662),
            "lphant-ed2k",
        );
        push(
            PortProtocol::Udp,
            config.get_ushort("UDPPort").unwrap_or(4672),
            "lphant-ed2k",
        );
    }
    if let Some(port) = kad_port {
        push(PortProtocol::Udp, port, "lphant-kad");
    }
    if let Some(port) = bt_listen_port {
        push(PortProtocol::Tcp, port, "lphant-bt");
        push(PortProtocol::Udp, port, "lphant-bt");
    }
    if let Some(port) = hybrid_listen_port {
        push(PortProtocol::Tcp, port, "lphant-hybrid");
    }
    requests
}

const KAD_SHARE_REPUBLISH_INTERVAL: Duration = Duration::from_secs(5 * 60 * 60);
const KAD_SHARE_RETRY_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Default)]
struct KadSharedPublisher {
    source_next: HashMap<[u8; 16], Instant>,
    keyword_next: HashMap<([u8; 16], [u8; 16]), Instant>,
    note_next: HashMap<[u8; 16], Instant>,
    published_sources: HashSet<[u8; 16]>,
    published_keywords: HashSet<([u8; 16], [u8; 16])>,
    published_notes: HashSet<[u8; 16]>,
}

impl KadSharedPublisher {
    fn publish_if_due(
        &mut self,
        kad: &KadService,
        files: &[SharedFile],
        tcp_port: u16,
        udp_port: u16,
    ) {
        let now = Instant::now();
        let present: HashSet<[u8; 16]> = files.iter().map(|file| file.file_hash).collect();
        self.source_next.retain(|hash, _| present.contains(hash));
        self.keyword_next
            .retain(|(file_hash, _), _| present.contains(file_hash));
        self.note_next.retain(|hash, _| present.contains(hash));
        self.published_sources.retain(|hash| present.contains(hash));
        self.published_keywords
            .retain(|(file_hash, _)| present.contains(file_hash));
        self.published_notes.retain(|hash| present.contains(hash));
        for file in files {
            let source_due = self
                .source_next
                .get(&file.file_hash)
                .is_none_or(|next| now >= *next);
            if source_due {
                let source = KadSource::new(0, udp_port, tcp_port);
                let next = match kad.publish(NodeId(file.file_hash), KadValue::Source(source)) {
                    Ok(count) if count > 0 => {
                        self.published_sources.insert(file.file_hash);
                        now + KAD_SHARE_REPUBLISH_INTERVAL
                    }
                    _ => {
                        self.published_sources.remove(&file.file_hash);
                        now + KAD_SHARE_RETRY_INTERVAL
                    }
                };
                self.source_next.insert(file.file_hash, next);
            }
            if !file.comment.is_empty() || file.rating > 0 {
                let note_due = self
                    .note_next
                    .get(&file.file_hash)
                    .is_none_or(|next| now >= *next);
                if note_due {
                    let next = match kad.publish_note(
                        NodeId(file.file_hash),
                        &file.name,
                        &file.comment,
                        file.rating,
                        file.size,
                    ) {
                        Ok(count) if count > 0 => {
                            self.published_notes.insert(file.file_hash);
                            now + KAD_SHARE_REPUBLISH_INTERVAL
                        }
                        _ => {
                            self.published_notes.remove(&file.file_hash);
                            now + KAD_SHARE_RETRY_INTERVAL
                        }
                    };
                    self.note_next.insert(file.file_hash, next);
                }
            } else {
                self.note_next.remove(&file.file_hash);
                self.published_notes.remove(&file.file_hash);
            }
            for keyword in shared_file_keywords(&file.name) {
                let key = kad_keyword_node_id(&keyword);
                let map_key = (file.file_hash, key.0);
                let due = self
                    .keyword_next
                    .get(&map_key)
                    .is_none_or(|next| now >= *next);
                if !due {
                    continue;
                }
                let value = KadValue::Keyword(KadKeyword::new(
                    file.file_hash,
                    file.name.clone(),
                    file.size,
                ));
                let next = match kad.publish(key, value) {
                    Ok(count) if count > 0 => {
                        self.published_keywords.insert(map_key);
                        now + KAD_SHARE_REPUBLISH_INTERVAL
                    }
                    _ => {
                        self.published_keywords.remove(&map_key);
                        now + KAD_SHARE_RETRY_INTERVAL
                    }
                };
                self.keyword_next.insert(map_key, next);
            }
        }
    }
}

fn shared_file_keywords(name: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut keywords = Vec::new();
    for token in name
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
    {
        if token.len() >= 3 && seen.insert(token.to_string()) {
            keywords.push(token.to_string());
            if keywords.len() >= 8 {
                break;
            }
        }
    }
    keywords
}

fn kad_keyword_node_id(query: &str) -> NodeId {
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
    NodeId(bytes)
}

fn format_port_forward_status(status: &PortForwardStatus) -> String {
    let details = match (&status.backend, &status.last_error) {
        (Some(backend), error) => {
            let mut parts = vec![backend.as_str().to_string()];
            if let Some(gateway) = status.gateway {
                parts.push(format!("gateway {gateway}"));
            }
            if let Some(local) = status.local_ip {
                parts.push(format!("local {local}"));
            }
            if let Some(external) = status.external_ip {
                parts.push(format!("external {external}"));
            }
            if !status.mappings.is_empty() {
                let mappings = status
                    .mappings
                    .iter()
                    .map(|mapping| {
                        if mapping.external_port == mapping.internal_port {
                            format!("{} {}", mapping.protocol.as_str(), mapping.internal_port)
                        } else {
                            format!(
                                "{} {}→{}",
                                mapping.protocol.as_str(),
                                mapping.internal_port,
                                mapping.external_port
                            )
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                parts.push(mappings);
            }
            let mut line = parts.join(" · ");
            if let Some(error) = error {
                line.push_str(&format!(" ({error})"));
            }
            line
        }
        (None, Some(error)) => format!("Unavailable: {error}"),
        (None, None) => "Discovering...".to_string(),
    };
    format!("Port mapping: {details}\n")
}

/// Ensures `path` exists and parses, creating it with defaults when missing.
pub fn ensure_config_file(path: &Path) -> Result<(), String> {
    load_or_create_config(path).map(|_| ())
}

impl Session {
    pub fn new(config: Config, servers: Vec<ServerMetEntry>) -> Self {
        let rate = RateControl::new(&config);
        let (auto_match_tx, auto_match_rx) = mpsc::channel();
        Self {
            config,
            servers,
            downloads: DownloadQueue::new(),
            uploads: UploadQueue::new(4),
            credits: CreditLedger::default(),
            download_dir: None,
            connection: None,
            connected_server: None,
            callback_error: None,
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
            hybrids: HashMap::new(),
            bt_hybrids: HashMap::new(),
            pending_hybrid_attachments: Vec::new(),
            hybrid_listen_port: None,
            bt_persistence_dir: None,
            bt_download_dir: None,
            bt_copied: HashSet::new(),
            bt_copy_failed: HashMap::new(),
            bt_seed_idle: HashMap::new(),
            bt_completed_seen: HashSet::new(),
            bt_uploaded_totals: HashMap::new(),
            bt_uploaded_dirty: false,
            bt_uploaded_last_save: Instant::now(),
            match_query: String::new(),
            match_candidates: Vec::new(),
            match_error: None,
            auto_matches: HashMap::new(),
            auto_match_tx,
            auto_match_rx,
            bt_tracker_probes: HashMap::new(),
            kad: None,
            kad_error: None,
            bittorrent: None,
            bt_error: None,
            web_state: None,
            web_addr: None,
            web_error: None,
            ed2k: None,
            ed2k_error: None,
            port_forward: None,
            ip_filter: IpFilterHandle::default(),
            ip_filter_error: None,
            disk_free_bytes: None,
            disk_checked_at: None,
            file_notes: HashMap::new(),
            bt_watch_seen: HashMap::new(),
            bt_watch_checked_at: Instant::now(),
            bt_watch_backoff: WatchBackoff::default(),
            kad_shared_publisher: KadSharedPublisher::default(),
            transfer_errors: HashMap::new(),
            pending_transfers: HashMap::new(),
            kad_source_queries: Vec::new(),
            kad_lookup_inflight: HashSet::new(),
            kad_lookup_done: HashMap::new(),
            kad_source_cache: HashMap::new(),
            global_source_queries: Vec::new(),
            global_lookup_inflight: HashSet::new(),
            global_lookup_done: HashMap::new(),
            global_source_cache: HashMap::new(),
            global_source_scheduler: GlobalSourceScheduler::default(),
            completed_paths: HashMap::new(),
            startup_diag: StartupDiagnostics::default(),
            startup_shared_diag_frozen: false,
            shared_cache_log: SharedCacheLogState::default(),
            shared_cache_runtime: SharedCacheRuntimeStats::default(),
            bt_restore_started_at: None,
            shared_folders_stamp: Vec::new(),
            shared_folders_checked_at: Instant::now(),
            shared_folders_backoff: WatchBackoff::default(),
            shared_folders_started_at: SystemTime::now(),
            shared_folders_restore_grace_until: None,
            shared_folders_scan: None,
            shared_folder_hash_jobs: Vec::new(),
            shared_folders_hashes: HashMap::new(),
            shared_folders_deferred: false,
            download_speeds: HashMap::new(),
            upload_speeds: HashMap::new(),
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
        session.load_file_notes();
        session.load_persisted_downloads();
        session.apply_file_notes_to_downloads();
        session.start_services(services);
        session
    }

    /// Starts Kad and/or BitTorrent. Failures are recorded in
    /// `kad_error`/`bt_error` and reported by `kad status`/`bt list`
    /// instead of preventing the engine from running.
    pub fn start_services(&mut self, services: &ServiceConfig) {
        self.reload_ip_filter();
        self.startup_diag = StartupDiagnostics::default();
        self.startup_shared_diag_frozen = false;
        self.shared_cache_log = SharedCacheLogState::default();
        self.shared_cache_runtime = SharedCacheRuntimeStats::default();
        self.bt_restore_started_at = None;
        self.shared_folders_restore_grace_until = None;
        self.hybrid_listen_port = resolve_hybrid_listen_port(
            services.hybrid_port,
            self.config.get_ushort("HybridListenPort"),
        );
        let edk_download_limiter = Arc::clone(&self.rate.edk_download_limiter);
        let edk_upload_limiter = Arc::clone(&self.rate.edk_upload_limiter);
        let write_limiter = Arc::clone(&self.rate.write_limiter);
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
            if let Some(nick) = self
                .config
                .get_string("UserName")
                .map(str::trim)
                .filter(|nick| !nick.is_empty())
            {
                config.nick = nick.to_string();
            }
            config.tcp_port = self.config.get_ushort("TCPPort").unwrap_or(4662);
            config.udp_port = self.config.get_ushort("UDPPort").unwrap_or(4672);
            config.listen_port = Some(config.tcp_port);
            config.max_sources_per_file = self
                .config
                .get_int("MaxSourcesPerFile")
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or(20);
            config.download_limiter = Some(edk_download_limiter);
            config.upload_limiter = Some(edk_upload_limiter);
            config.write_limiter = Some(write_limiter);
            config.preallocate_files = self.preallocate_files();
            config.upload_stats_path = self
                .download_dir
                .as_ref()
                .map(|dir| dir.join("uploaded.stats"));
            config.ip_filter = Some(self.ip_filter.clone());
            match Ed2kService::start(config) {
                Ok(service) => {
                    register_completed_downloads(&service, &self.downloads, &self.completed_paths);
                    self.ed2k = Some(service);
                    self.shared_folders_stamp.clear();
                    self.shared_folders_scan = None;
                    self.shared_folder_hash_jobs.clear();
                    self.shared_folders_hashes = self.load_shared_hash_cache();
                    self.shared_folders_started_at = SystemTime::now();
                    self.shared_folders_restore_grace_until = None;
                    self.shared_folders_deferred = false;
                    self.shared_folders_checked_at = Instant::now() - Duration::from_secs(5);
                    self.shared_folders_backoff.note_change();
                }
                Err(error) => self.ed2k_error = Some(format!("start ed2k service: {error}")),
            }
        }

        let bt_enabled = services.bt_port.is_some()
            || services.bt_dir.is_some()
            || self.config.get_bool("BitTorrentEnabled").unwrap_or(false);
        let bt_listen_port = if bt_enabled {
            resolve_bt_listen_port(services.bt_port, self.config.get_ushort("BTListenPort"))
        } else {
            None
        };
        if bt_enabled {
            let dir = services
                .bt_dir
                .clone()
                .or_else(|| self.download_dir.clone())
                .unwrap_or_else(|| PathBuf::from("."));
            let persistence_dir = self.bt_persistence_dir(&dir);
            self.bt_download_dir = Some(dir.clone());
            let stats_path = persistence_dir.join("uploaded.stats");
            self.bt_uploaded_totals = load_bt_uploaded_stats(&stats_path);
            self.bt_uploaded_dirty = false;
            self.bt_uploaded_last_save = Instant::now();
            self.bt_persistence_dir = Some(persistence_dir.clone());
            let per_file_limit = self
                .config
                .get_int("BTMaxConnectionsPerFile")
                .and_then(|value| usize::try_from(value).ok())
                .filter(|value| *value > 0);
            let total_limit = self
                .config
                .get_int("BTMaxConnectionsTotal")
                .and_then(|value| usize::try_from(value).ok())
                .filter(|value| *value > 0);
            let peer_limit = match (per_file_limit, total_limit) {
                (Some(per_file), Some(total)) => Some(per_file.min(total)),
                (Some(per_file), None) => Some(per_file),
                (None, Some(total)) => Some(total),
                (None, None) => None,
            };
            let bt_worker_threads = self
                .config
                .get_int("BTWorkerThreads")
                .and_then(|value| usize::try_from(value).ok());
            let bt_config = BtConfig {
                download_dir: dir,
                listen_port: bt_listen_port,
                enable_dht: true,
                download_limit_bps: bt_download_bps,
                upload_limit_bps: bt_upload_bps,
                persistence_dir: Some(persistence_dir),
                fastresume: true,
                peer_limit,
                max_request_window: Some(500),
                worker_threads: bt_worker_threads,
                ..BtConfig::default()
            };
            let bt_started = Instant::now();
            match BtSession::new(bt_config) {
                Ok(session) => {
                    let restore_nanos = duration_nanos(bt_started.elapsed());
                    let session = Arc::new(session);
                    self.bittorrent = Some(Arc::clone(&session));
                    self.migrate_legacy_bittorrent_state(&session);
                    let initial = session.list();
                    let state_summary = bt_state_summary(&initial);
                    self.startup_diag.bt_restore_nanos = restore_nanos;
                    self.startup_diag.bt_restore_torrents = initial.len() as u64;
                    self.startup_diag.bt_restore_state = state_summary.clone();
                    if initial
                        .iter()
                        .any(|torrent| torrent.state == "initializing")
                    {
                        self.bt_restore_started_at = Some(bt_started);
                    } else {
                        self.startup_diag.bt_restore_settled_nanos = restore_nanos;
                        self.shared_folders_restore_grace_until =
                            Some(SystemTime::now() + SHARED_RESTORE_TOUCH_AFTER);
                    }
                    let fastresume = session.fastresume_report();
                    eprintln!(
                        "bt restore: {} ms, {} torrent(s) [{}]; fastresume bitv valid={} invalid={}",
                        restore_nanos / 1_000_000,
                        initial.len(),
                        state_summary,
                        fastresume.valid_bitv_files,
                        fastresume.invalid_bitv_files
                    );
                    self.bt_completed_seen = initial
                        .into_iter()
                        .filter(|torrent| torrent.finished)
                        .map(|torrent| torrent.info_hash)
                        .collect();
                }
                Err(error) => {
                    let restore_nanos = duration_nanos(bt_started.elapsed());
                    self.startup_diag.bt_restore_nanos = restore_nanos;
                    self.startup_diag.bt_restore_state = "error".to_string();
                    eprintln!(
                        "bt restore: failed after {} ms: {error}",
                        restore_nanos / 1_000_000
                    );
                    self.bt_error = Some(error.to_string());
                }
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
        self.start_pending_hybrids();
        self.apply_rate_limits();

        self.port_forward = None;
        if services.enable_port_forwarding && self.config.get_bool("UPNPEnabled").unwrap_or(true) {
            let kad_listen_port = self
                .kad
                .as_ref()
                .map(|kad| kad.status().addr.port())
                .filter(|port| *port != 0);
            let active_bt_port = if self.bittorrent.is_some() {
                bt_listen_port
            } else {
                None
            };
            let requests = build_port_mapping_requests(
                &self.config,
                self.ed2k.is_some(),
                kad_listen_port,
                active_bt_port,
                self.hybrid_listen_port,
            );
            if !requests.is_empty() {
                self.port_forward = Some(PortForwardService::start(requests));
            }
        }
    }

    /// Snapshot of the NAT-PMP/UPnP port-forwarding service, when enabled.
    pub fn port_forward_status(&self) -> Option<PortForwardStatus> {
        self.port_forward.as_ref().map(PortForwardService::status)
    }

    /// Reloads `ipfilter.dat` / `ipfilter_static.dat` from the config
    /// directory. Missing lists leave an empty filter; `IPFilterEnabled`
    /// decides whether the loaded ranges block peers.
    pub fn reload_ip_filter(&mut self) {
        if !self.config.get_bool("IPFilterEnabled").unwrap_or(false) {
            self.ip_filter.replace(IpFilter::empty());
            self.ip_filter_error = None;
            return;
        }
        let dir = self
            .config_path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or_else(|| Path::new("."));
        let paths = [
            dir.join("ipfilter.dat"),
            dir.join("ipfilter.dat.gz"),
            dir.join("ipfilter_static.dat"),
        ];
        match IpFilter::from_paths(&paths, DEFAULT_FILTER_LEVEL) {
            Ok(filter) => {
                self.ip_filter.replace(filter);
                self.ip_filter_error = None;
            }
            Err(error) => {
                self.ip_filter.replace(IpFilter::empty());
                self.ip_filter_error = Some(error);
            }
        }
    }

    pub fn render_ip_filter(&self) -> String {
        let enabled = self.config.get_bool("IPFilterEnabled").unwrap_or(false);
        let stats = self.ip_filter.stats();
        let mut out = format!(
            "IP filter: {} entries from {} file(s), {} blocked ranges (v4 {}, v6 {}){}\n",
            stats.entries,
            stats.files,
            stats.blocked_ranges_v4 + stats.blocked_ranges_v6,
            stats.blocked_ranges_v4,
            stats.blocked_ranges_v6,
            if enabled { "" } else { " [disabled]" },
        );
        if let Some(error) = &self.ip_filter_error {
            let _ = writeln!(out, "IP filter error: {error}");
        }
        out
    }

    fn sample_disk_space(&mut self) {
        const INTERVAL: Duration = Duration::from_secs(30);
        if self
            .disk_checked_at
            .is_some_and(|checked| checked.elapsed() < INTERVAL)
        {
            return;
        }
        let dir = self.temp_download_dir();
        let _ = fs::create_dir_all(&dir);
        self.disk_free_bytes = crate::disk::available_bytes(&dir);
        self.disk_checked_at = Some(Instant::now());
    }

    fn check_disk_for(&self, download: &Download, part_path: &Path) -> Result<(), String> {
        let needed = download.size.saturating_sub(download.progress_bytes());
        if needed == 0 {
            return Ok(());
        }
        let dir = part_path.parent().unwrap_or_else(|| Path::new("."));
        crate::disk::check_space(dir, needed)
    }

    fn source_allowed(&self, source: &Source) -> bool {
        !self
            .ip_filter
            .contains(IpAddr::V4(Ipv4Addr::from(source.ip.to_le_bytes())))
    }

    fn filter_allowed_sources(&self, mut sources: Vec<Source>) -> Vec<Source> {
        sources.retain(|source| self.source_allowed(source));
        sources
    }

    fn publish_shared_kad_if_due(&mut self) {
        let Some(kad) = self.kad.clone() else {
            return;
        };
        let files = self
            .ed2k
            .as_ref()
            .map(Ed2kService::shared_files)
            .unwrap_or_default();
        let tcp_port = self.config.get_ushort("TCPPort").unwrap_or(4662);
        let udp_port = self.config.get_ushort("UDPPort").unwrap_or(4672);
        self.kad_shared_publisher
            .publish_if_due(&kad, &files, tcp_port, udp_port);
    }

    fn start_pending_hybrids(&mut self) {
        let hashes: Vec<[u8; 16]> = self
            .hybrids
            .iter()
            .filter(|(_, entry)| entry.worker.is_none() && !entry.stopped)
            .map(|(hash, _)| *hash)
            .collect();
        for hash in hashes {
            let Some(download) = self
                .downloads
                .find_by_hash(&hash)
                .and_then(|index| self.downloads.get(index))
                .cloned()
            else {
                continue;
            };
            let Some(mut entry) = self.hybrids.remove(&hash) else {
                continue;
            };
            let result = self.start_hybrid_transfer(&download, &mut entry);
            self.hybrids.insert(hash, entry);
            match result {
                Ok(_) => {
                    self.transfer_errors.remove(&hash);
                }
                Err(error) => {
                    self.transfer_errors.insert(hash, error);
                }
            }
        }
    }

    /// Binds the web front-end, seeds it with the current state and starts
    /// its accept loop plus a one-second Kad/BitTorrent refresher.
    /// `password` is the MD5 hex stored in `RemotePassword` (the web crate
    /// hashes the submitted password before comparing).
    pub fn start_web(&mut self, port: u16, password: Option<String>) -> io::Result<()> {
        let server = WebServer::bind_dual_stack(port)?;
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
        let bt_torrents = self.bt_snapshot();
        self.web_snapshot_with_bt(&bt_torrents)
    }

    fn bt_snapshot(&self) -> Vec<BtTorrent> {
        self.bittorrent
            .as_ref()
            .map(|session| session.list())
            .unwrap_or_default()
    }

    fn web_snapshot_with_bt(&self, bt_torrents: &[BtTorrent]) -> WebState {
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
        state.shared_files = self.shared_snapshot_rows_from(bt_torrents);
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
                speed: 0,
                status: "waiting".to_string(),
                network: self.upload_network(peer.file_hash),
            });
        }
        for slot in active {
            let speed = self.upload_speed_for(&slot.peer.user_hash);
            state.uploads.push(UploadRow {
                peer_name: slot.peer.user_name.clone(),
                requested: slot.peer.requested,
                granted: slot.granted,
                speed,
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
        let ip_filter_enabled = self.config.get_bool("IPFilterEnabled").unwrap_or(false);
        if ip_filter_enabled || self.ip_filter_error.is_some() {
            let stats = self.ip_filter.stats();
            let mut summary = format!(
                "{} entries from {} file(s), {} blocked ranges{}",
                stats.entries,
                stats.files,
                stats.blocked_ranges_v4 + stats.blocked_ranges_v6,
                if ip_filter_enabled { "" } else { " [disabled]" }
            );
            if let Some(error) = &self.ip_filter_error {
                summary.push_str(&format!(" ({error})"));
            }
            state.ip_filter = Some(summary);
        }
        state.port_forward = self.port_forward_status().map(|status| PortForwardRow {
            backend: status.backend.map(|backend| backend.as_str().to_string()),
            gateway: status.gateway.map(|ip| ip.to_string()),
            local_ip: status.local_ip.map(|ip| ip.to_string()),
            external_ip: status.external_ip.map(|ip| ip.to_string()),
            mappings: status
                .mappings
                .iter()
                .map(|mapping| {
                    if mapping.external_port == mapping.internal_port {
                        format!("{} {}", mapping.protocol.as_str(), mapping.internal_port)
                    } else {
                        format!(
                            "{} {}→{}",
                            mapping.protocol.as_str(),
                            mapping.internal_port,
                            mapping.external_port
                        )
                    }
                })
                .collect(),
            error: status.last_error,
        });
        state.disk_free_bytes = self.disk_free_bytes;
        state.write_limit_bps = self.rate.total_write_bps;
        state.write_bytes = self.rate.write_limiter.consumed_bytes();
        state.reputation = self
            .ed2k
            .as_ref()
            .map(Ed2kService::reputation_stats)
            .filter(|stats| stats.corrupt_bytes > 0 || stats.banned_peers > 0)
            .map(|stats| lphant_web::ReputationRow {
                corrupt_bytes: stats.corrupt_bytes,
                banned_peers: stats.banned_peers,
                tracked_peers: stats.tracked_peers,
            });
        state.startup_diag = StartupDiagRow {
            shared_cache_exact: self.startup_diag.shared_cache_exact,
            shared_cache_grace: self.startup_diag.shared_cache_grace,
            shared_cache_miss: self.startup_diag.shared_cache_miss,
            shared_cache_deferred: self.startup_diag.shared_cache_deferred,
            shared_hash_bytes: self.startup_diag.shared_hash_bytes,
            shared_hash_nanos: self.startup_diag.shared_hash_nanos,
            bt_restore_nanos: self.startup_diag.bt_restore_nanos,
            bt_restore_torrents: self.startup_diag.bt_restore_torrents,
            bt_restore_state: self.startup_diag.bt_restore_state.clone(),
            bt_restore_settled_nanos: self.startup_diag.bt_restore_settled_nanos,
        };
        state.bittorrent = self
            .bittorrent
            .as_ref()
            .map(|session| bt_rows(session, bt_torrents))
            .unwrap_or_default();
        state.bt_trackers_enabled = self
            .bittorrent
            .as_ref()
            .is_some_and(|session| session.trackers_enabled());
        state.bt_dht = self.bittorrent.as_ref().map(|session| {
            session
                .dht_stats()
                .map(|stats| BtDhtRow {
                    enabled: true,
                    listen_addr: stats.listen_addr,
                    id: stats.id,
                    ipv4_nodes: stats.ipv4_nodes,
                    ipv6_nodes: stats.ipv6_nodes,
                    outstanding_requests: stats.outstanding_requests,
                })
                .unwrap_or_default()
        });
        state.bt_trackers = self.bt_tracker_rows(bt_torrents);
        state.hybrid_listeners = self
            .hybrids
            .iter()
            .filter_map(|(hash, entry)| {
                let worker = entry.worker.as_ref()?;
                let name = self
                    .downloads
                    .find_by_hash(hash)
                    .and_then(|index| self.downloads.get(index))
                    .map(|download| download.name.clone())
                    .unwrap_or_else(|| entry.spec.name.clone());
                Some(lphant_web::HybridListenerRow {
                    name,
                    address: worker
                        .listen_addr()
                        .map(|addr| addr.to_string())
                        .unwrap_or_default(),
                    error: worker.listen_error().map(str::to_string),
                })
            })
            .collect();
        state
            .hybrid_listeners
            .sort_by(|left, right| left.name.cmp(&right.name));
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
        state.match_query = self.match_query.clone();
        state.match_candidates = self
            .match_candidates
            .iter()
            .enumerate()
            .map(|(index, candidate)| match_row(index, candidate))
            .collect();
        state.match_error = self.match_error.clone();
        state.auto_matches = self.auto_match_rows();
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

    fn refresh_web_with_bt(&self, bt_torrents: &[BtTorrent]) {
        let Some(shared) = &self.web_state else {
            return;
        };
        let snapshot = self.web_snapshot_with_bt(bt_torrents);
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

    fn preallocate_files(&self) -> bool {
        self.config.get_bool("PreallocateFiles").unwrap_or(false)
    }

    fn file_notes_path(&self) -> Option<PathBuf> {
        let config_path = self.config_path.as_ref()?;
        Some(
            config_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join("file_notes.state"),
        )
    }

    fn load_file_notes(&mut self) {
        let Some(path) = self.file_notes_path() else {
            return;
        };
        let Ok(bytes) = fs::read(&path) else {
            return;
        };
        if let Some(notes) = decode_file_notes(&bytes) {
            self.file_notes = notes;
        }
    }

    fn save_file_notes(&self) -> Result<(), String> {
        let Some(path) = self.file_notes_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("create {}: {error}", parent.display()))?;
        }
        fs::write(&path, encode_file_notes(&self.file_notes))
            .map_err(|error| format!("write {}: {error}", path.display()))
    }

    fn apply_file_notes_to_downloads(&mut self) {
        for (hash, note) in &self.file_notes {
            let Some(index) = self.downloads.find_by_hash(hash) else {
                continue;
            };
            if let Some(download) = self.downloads.get_mut(index) {
                if download.comment.is_empty() {
                    download.comment = note.comment.clone();
                }
                if download.rating == 0 {
                    download.rating = note.rating;
                }
            }
        }
    }

    fn remember_file_note(&mut self, hash: [u8; 16], comment: &str, rating: u8) {
        if comment.is_empty() && rating == 0 {
            if self.file_notes.remove(&hash).is_some() {
                let _ = self.save_file_notes();
            }
            return;
        }
        let note = FileNote {
            comment: comment.to_string(),
            rating: rating.min(5),
        };
        if self.file_notes.get(&hash) != Some(&note) {
            self.file_notes.insert(hash, note);
            let _ = self.save_file_notes();
        }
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
            .save_pending_to_dir_with_preallocate(&dir, now_secs(), self.preallocate_files())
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
        prune_orphan_parts(&work_dir);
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
        self.restore_hybrids();
        let hybrid_hashes: HashSet<[u8; 16]> = self.hybrids.keys().copied().collect();
        self.pending_transfers
            .retain(|hash, _| !hybrid_hashes.contains(hash));
    }

    fn restore_hybrids(&mut self) {
        let work_dir = self.temp_download_dir();
        let Ok(entries) = fs::read_dir(&work_dir) else {
            return;
        };
        let mut states = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".hybrid.state") else {
                continue;
            };
            let part_path = work_dir.join(stem);
            if !part_path.exists() {
                continue;
            }
            if let Some(spec) = HybridFile::load_spec(&part_path) {
                states.push((spec, part_path));
            }
        }
        states.sort_by(|left, right| left.1.cmp(&right.1));
        for (spec, part_path) in states {
            let hash = spec.ed2k_hash;
            if self.downloads.find_by_hash(&hash).is_none() {
                let chunk_hashes = if spec.size <= lphant_core::ed2k::PART_SIZE {
                    vec![hash]
                } else {
                    Vec::new()
                };
                let mut download = Download::new(hash, spec.size, chunk_hashes);
                download.name = spec.name.clone();
                self.downloads.add(download);
                self.download_origins.insert(hash, Network::Torrent);
            } else {
                self.download_origins
                    .entry(hash)
                    .or_insert(Network::Torrent);
            }
            let preallocate = self.preallocate_files();
            let Ok(file) = HybridFile::open_with_preallocate(spec.clone(), &part_path, preallocate)
            else {
                continue;
            };
            file.set_write_limiter(Arc::clone(&self.rate.write_limiter));
            self.hybrids.insert(
                hash,
                HybridDownload {
                    file,
                    spec,
                    part_path,
                    worker: None,
                    edk_active: false,
                    stopped: false,
                    finalized: false,
                },
            );
        }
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

    /// Requests a LowID callback address from the connected server via the
    /// background eDonkey service or the direct foreground connection.
    pub fn request_callback(&mut self, client_id: u32) -> Result<CallbackResponse, String> {
        let result = if let Some(service) = &self.ed2k {
            service
                .request_callback(client_id, Duration::from_secs(5))
                .map_err(|error| error.to_string())
        } else if let Some(connection) = self.connection.as_mut() {
            connection
                .request_callback_response(client_id, Duration::from_secs(5))
                .map_err(|error| error.to_string())
        } else {
            Err("not connected".to_string())
        };
        match &result {
            Ok(_) => self.callback_error = None,
            Err(error) => self.callback_error = Some(error.clone()),
        }
        result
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
            Command::Callback { client_id } => match self.request_callback(client_id) {
                Ok(response) => format!(
                    "callback: {} (client 0x{client_id:08x})\n",
                    response.socket_addr()
                ),
                Err(error) => format!("callback: {error}\n"),
            },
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
            Command::StopHybrid { index, all, bt } => self.stop_hybrid(index, all, bt),
            Command::ResumeHybrid { index, all, bt } => self.resume_hybrid(index, all, bt),
            Command::Cancel { index } => self.cancel_download(index),
            Command::Sources {
                index,
                only_downloading,
            } => self.render_sources(index, only_downloading),
            Command::FileInfo { index } => self.render_file_info(index),
            Command::FileNames { index } => self.render_file_names(index),
            Command::FileComments { index } => self.render_file_comments(index),
            Command::SetFileComment { index, comment } => self.set_file_comment(index, comment),
            Command::SetFileRating { index, rating } => self.set_file_rating(index, rating),
            Command::DisplaySearch {
                limit,
                sort,
                descending,
            } => self.display_search(limit, sort, descending),
            Command::AddLink { link } => self.add_link(&link),
            Command::Attach { index, link } => self.attach_link(index, &link),
            Command::DetachLink { index } => self.detach_link(index),
            Command::MatchTorrent(request) => match request {
                MatchRequest::Torrent { torrent_id, query } => {
                    self.match_torrent_for_torrent(torrent_id, query.as_deref())
                }
                MatchRequest::Result {
                    engine,
                    index,
                    torrent_file,
                } => self.match_search_result_for_torrents(engine, index, torrent_file.as_deref()),
            },
            Command::MatchAttach { torrent_id, index } => self.match_attach(torrent_id, index),
            Command::Kad(action) => self.handle_kad(action),
            Command::BitTorrent(action) => self.handle_bt(action),
            Command::IpFilter(action) => {
                if action == IpFilterAction::Reload {
                    self.reload_ip_filter();
                }
                self.render_ip_filter()
            }
            other => format!("not implemented yet: {other:?}\n"),
        };
        let bt_torrents = self.bt_snapshot();
        self.poll_auto_matches_from(&bt_torrents);
        self.update_bt_uploaded_totals_from(&bt_torrents);
        self.persist_bt_uploaded_totals_if_due(false);
        self.refresh_web_with_bt(&bt_torrents);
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
        if self.ip_filter.contains(IpAddr::V4(*address.ip())) {
            return Err(format!("server {address} blocked by IP filter"));
        }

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
                let sources =
                    self.start_transfer_with_sources(&queued, vec![search_source], attempts)?;
                if sources == 0 {
                    self.note_sources_exhausted(queued.file_hash);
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
            let sources = self.start_transfer_with_sources(&download, initial, attempts)?;
            if sources == 0 {
                self.note_sources_exhausted(download.file_hash);
            }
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
        let existed_before = path.exists();
        let preallocate = self.preallocate_files();
        let mut store = match PartFileStore::open_with_preallocate(&path, preallocate) {
            Ok(store) => store,
            Err(error) => {
                if !existed_before {
                    remove_part_files(&path);
                }
                return Err(error.to_string());
            }
        };
        let created_path = store.created();
        if created_path && preallocate {
            if let Err(error) = store.set_len(download.size) {
                remove_part_files(&path);
                return Err(error.to_string());
            }
        }

        let fetch_result = (|| -> Result<(usize, SocketAddrV4), String> {
            let mut fetched = None;
            let mut last_error = None;
            let mut looked_up_sources = false;
            let mut index = 0;
            let download_limiter = Arc::clone(&self.rate.edk_download_limiter);
            let upload_limiter = Arc::clone(&self.rate.edk_upload_limiter);
            while index < sources.len() {
                let source = sources[index];
                let address =
                    SocketAddrV4::new(Ipv4Addr::from(source.ip.to_le_bytes()), source.port);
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
            fetched.ok_or_else(|| last_error.unwrap_or_else(|| "no sources".to_string()))
        })();
        drop(store);
        let (fetched, address) = match fetch_result {
            Ok(result) => result,
            Err(error) => {
                if created_path {
                    remove_part_files(&path);
                }
                return Err(error);
            }
        };
        self.credits.record_download(fetched as u64);
        let complete = download.is_complete();
        // The direct path allocated a bare `.part` before the download was
        // added to the queue. Write its `.part.met` beside it so both an
        // incomplete queue save and completion finalization reuse that stem.
        let stem = match path.file_stem().and_then(|stem| stem.to_str()) {
            Some(stem) => stem,
            None => {
                if created_path {
                    remove_part_files(&path);
                }
                return Err(format!("invalid part path {}", path.display()));
            }
        };
        if let Err(error) = write_part_met(&work_dir, stem, &download) {
            if created_path {
                remove_part_files(&path);
            }
            return Err(error);
        }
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
        if matches!(
            key,
            "MaxDownloadRate"
                | "MaxUploadRate"
                | "MaxWriteRate"
                | "AltSpeedEnabled"
                | "AltDownloadRate"
                | "AltUploadRate"
                | "AltScheduleStart"
                | "AltScheduleEnd"
                | "AltScheduleDays"
        ) {
            self.refresh_rate_totals();
        }
        if key == "SharedFolders" {
            // Reconcile asynchronously on the next tick; drop any stale scan
            // result computed with the previous folder list.
            self.shared_folders_scan = None;
            self.shared_folder_hash_jobs.clear();
            self.shared_folders_started_at = SystemTime::now();
            self.shared_folders_restore_grace_until = None;
            self.shared_folders_deferred = false;
            self.shared_folders_checked_at = Instant::now() - Duration::from_secs(5);
            self.shared_folders_backoff.note_change();
        }
        if matches!(key, "BTWatchDir" | "BTAutoaddTorrents") {
            self.bt_watch_backoff.note_change();
            self.bt_watch_checked_at = Instant::now() - Duration::from_secs(5);
        }
        if key == "IPFilterEnabled" {
            self.reload_ip_filter();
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

    pub fn stop_hybrid(&mut self, index: Option<usize>, all: bool, bt: bool) -> String {
        if !all && index.is_none() {
            return "stop: specify a file index or /all\n".to_string();
        }
        let targets: Vec<[u8; 16]> = self
            .downloads
            .iter()
            .enumerate()
            .filter(|(position, download)| {
                (all || index == Some(*position)) && self.hybrids.contains_key(&download.file_hash)
            })
            .map(|(_, download)| download.file_hash)
            .collect();
        if targets.is_empty() {
            return "stop: no matching hybrid file\n".to_string();
        }
        let count = targets.len();
        for hash in targets {
            let Some(entry) = self.hybrids.get_mut(&hash) else {
                continue;
            };
            if bt {
                if let Some(worker) = &entry.worker {
                    worker.pause();
                }
            } else if entry.edk_active {
                if let Some(service) = &self.ed2k {
                    service.cancel_transfer(&hash);
                }
                entry.edk_active = false;
            }
        }
        format!(
            "stopped {} {} source(s)\n",
            count,
            if bt { "BitTorrent" } else { "eDonkey" }
        )
    }

    pub fn resume_hybrid(&mut self, index: Option<usize>, all: bool, bt: bool) -> String {
        if !all && index.is_none() {
            return "resume: specify a file index or /all\n".to_string();
        }
        let targets: Vec<[u8; 16]> = self
            .downloads
            .iter()
            .enumerate()
            .filter(|(position, download)| {
                (all || index == Some(*position)) && self.hybrids.contains_key(&download.file_hash)
            })
            .map(|(_, download)| download.file_hash)
            .collect();
        if targets.is_empty() {
            return "resume: no matching hybrid file\n".to_string();
        }
        let count = targets.len();
        for hash in targets {
            if bt {
                if let Some(worker) = self
                    .hybrids
                    .get(&hash)
                    .and_then(|entry| entry.worker.as_ref())
                {
                    worker.resume();
                }
                continue;
            }
            let Some(download) = self
                .downloads
                .find_by_hash(&hash)
                .and_then(|position| self.downloads.get(position))
                .cloned()
            else {
                continue;
            };
            let Some(mut entry) = self.hybrids.remove(&hash) else {
                continue;
            };
            if !entry.stopped && !entry.edk_active {
                let result = self.start_hybrid_edk(&download, &mut entry);
                match result {
                    Ok(_) => {
                        self.transfer_errors.remove(&hash);
                    }
                    Err(error) => {
                        self.transfer_errors.insert(hash, error);
                    }
                }
            }
            self.hybrids.insert(hash, entry);
        }
        format!(
            "resumed {} {} source(s)\n",
            count,
            if bt { "BitTorrent" } else { "eDonkey" }
        )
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
            if let Some(entry) = self.hybrids.get_mut(hash) {
                entry.stopped = true;
                entry.edk_active = false;
                if let Some(worker) = &entry.worker {
                    worker.cancel();
                }
                entry.worker = None;
            }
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
            if self.hybrids.contains_key(&file_hash) {
                let mut entry = self.hybrids.remove(&file_hash).expect("checked");
                entry.stopped = false;
                let result = self.start_hybrid_transfer(download, &mut entry);
                self.hybrids.insert(file_hash, entry);
                match result {
                    Ok(_) => {
                        self.transfer_errors.remove(&file_hash);
                    }
                    Err(error) => {
                        self.transfer_errors.insert(file_hash, error);
                    }
                }
                continue;
            }
            let attempts = transfer_attempts(download);
            match self.start_transfer(download, Vec::new(), attempts) {
                Ok(0) => self.note_sources_exhausted(file_hash),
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
        if let Some(mut entry) = self.hybrids.remove(&file_hash) {
            if let Some(worker) = &entry.worker {
                worker.cancel();
            }
            entry.worker = None;
            let _ = std::fs::remove_file(entry.file.state_path());
            remove_part_files(&entry.part_path);
            self.remove_hybrid_mappings(&file_hash);
        }
        if let Some(service) = &self.ed2k {
            service.cancel_transfer(&file_hash);
        }
        if !download.is_complete() && self.has_download_workspace() {
            let work_dir = self.temp_download_dir();
            if let Ok(part_path) = self.downloads.store_path_for(&work_dir, &download) {
                remove_part_files(&part_path);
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
        let Some(download) = self.downloads.get(index) else {
            return "filenames: invalid file index\n".to_string();
        };
        let mut names = vec![download.name.clone()];
        for item in &self.search_results {
            if item.hash == download.file_hash {
                if let Some(name) = item.name() {
                    if !names.iter().any(|known| known == name) {
                        names.push(name.to_string());
                    }
                }
            }
        }
        for keyword in &self.kad_search_results {
            if keyword.file_hash == download.file_hash
                && !names.iter().any(|known| known == &keyword.name)
            {
                names.push(keyword.name.clone());
            }
        }
        let mut out = format!("Names for file {}:\n", download.name);
        for name in names {
            let _ = writeln!(out, "  {name}");
        }
        out
    }

    pub fn render_file_comments(&self, index: usize) -> String {
        let Some(download) = self.downloads.get(index) else {
            return "filecomments: invalid file index\n".to_string();
        };
        if download.comment.is_empty() && download.rating == 0 {
            return format!("Comments for file {}:\nNone\n", download.name);
        }
        let mut out = format!("Comments for file {}:\n", download.name);
        if download.rating > 0 {
            let _ = writeln!(out, "  Rating: {}/5", download.rating);
        }
        if !download.comment.is_empty() {
            let _ = writeln!(out, "  Comment: {}", download.comment);
        }
        out
    }

    pub fn set_file_comment(&mut self, index: usize, comment: String) -> String {
        let Some(download) = self.downloads.get_mut(index) else {
            return "setcomment: invalid file index\n".to_string();
        };
        download.comment = comment.trim().to_string();
        let hash = download.file_hash;
        let name = download.name.clone();
        let comment = download.comment.clone();
        let rating = download.rating;
        if let Some(service) = &self.ed2k {
            service.set_shared_note(&hash, &comment, rating);
        }
        self.remember_file_note(hash, &comment, rating);
        if let Err(error) = self.persist_downloads() {
            return format!("setcomment: {error}\n");
        }
        let shown = if comment.is_empty() {
            "None"
        } else {
            comment.as_str()
        };
        format!("Comment for file {name}: {shown}\n")
    }

    pub fn set_file_rating(&mut self, index: usize, rating: u8) -> String {
        if rating > 5 {
            return "setrating: rating must be between 0 and 5\n".to_string();
        }
        let Some(download) = self.downloads.get_mut(index) else {
            return "setrating: invalid file index\n".to_string();
        };
        download.rating = rating;
        let hash = download.file_hash;
        let name = download.name.clone();
        let comment = download.comment.clone();
        if let Some(service) = &self.ed2k {
            service.set_shared_note(&hash, &comment, rating);
        }
        self.remember_file_note(hash, &comment, rating);
        if let Err(error) = self.persist_downloads() {
            return format!("setrating: {error}\n");
        }
        format!("Rating for file {name}: {rating}/5\n")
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
        let Some(session) = self.bittorrent.clone() else {
            return "attach: BitTorrent is disabled\n".to_string();
        };
        if session.get(torrent_id).is_none() {
            return "attach: invalid torrent index\n".to_string();
        }
        if self
            .bt_attachments
            .get(&torrent_id)
            .is_some_and(|links| links.iter().any(|known| known == link))
        {
            return "attach: link already attached\n".to_string();
        }
        if self.bt_hybrids.contains_key(&torrent_id) {
            return "attach: torrent already attached\n".to_string();
        }
        let Some(bytes) = session.torrent_bytes(torrent_id) else {
            if let Err(error) = lphant_core::ed2k::parse_link(link) {
                return format!("attach: {error}\n");
            }
            if !self
                .pending_hybrid_attachments
                .iter()
                .any(|(id, pending)| *id == torrent_id && pending == link)
            {
                self.pending_hybrid_attachments
                    .push((torrent_id, link.to_string()));
            }
            return format!(
                "attach: waiting for torrent {torrent_id} metadata; hybrid will start automatically\n"
            );
        };
        self.attach_link_bytes(&session, torrent_id, link, &bytes)
    }

    /// Starts the hybrid download for a torrent whose metadata bytes are
    /// already known, removing the managed torrent once the shared part is
    /// initialized.
    fn attach_link_bytes(
        &mut self,
        session: &Arc<BtSession>,
        torrent_id: usize,
        link: &str,
        bytes: &[u8],
    ) -> String {
        let torrent = match TorrentInfo::parse(bytes) {
            Ok(torrent) => torrent,
            Err(error) => return format!("attach: {error}\n"),
        };
        let spec = match HybridSpec::from_link_and_torrent(link, &torrent) {
            Ok(spec) => spec,
            Err(error) => return format!("attach: {error}\n"),
        };
        let hash = spec.ed2k_hash;
        if self.downloads.find_by_hash(&hash).is_some() {
            return "attach: file already in download queue\n".to_string();
        }
        let chunk_hashes = if spec.size <= lphant_core::ed2k::PART_SIZE {
            vec![hash]
        } else {
            Vec::new()
        };
        let mut download = Download::new(hash, spec.size, chunk_hashes);
        download.name = spec.name.clone();
        if let Err(error) = session.remove(torrent_id, false) {
            return format!("attach: remove managed torrent: {error}\n");
        }
        self.downloads.add(download.clone());
        self.download_origins.insert(hash, Network::Torrent);
        self.pending_transfers.remove(&hash);
        if let Err(error) = self.persist_downloads() {
            if let Some(index) = self.downloads.find_by_hash(&hash) {
                self.downloads.remove(index);
            }
            self.download_origins.remove(&hash);
            return format!("attach: persist download: {error}\n");
        }
        let part_path = match self.part_path_for(&download) {
            Ok(path) => path,
            Err(error) => {
                if let Some(index) = self.downloads.find_by_hash(&hash) {
                    self.downloads.remove(index);
                }
                self.download_origins.remove(&hash);
                return format!("attach: {error}\n");
            }
        };
        let preallocate = self.preallocate_files();
        let file = match HybridFile::open_with_preallocate(spec.clone(), &part_path, preallocate) {
            Ok(file) => {
                file.set_write_limiter(Arc::clone(&self.rate.write_limiter));
                file
            }
            Err(error) => {
                remove_part_files(&part_path);
                if let Some(index) = self.downloads.find_by_hash(&hash) {
                    self.downloads.remove(index);
                }
                self.download_origins.remove(&hash);
                let _ = self.persist_downloads();
                return format!("attach: create shared part: {error}\n");
            }
        };
        let mut entry = HybridDownload {
            file,
            spec,
            part_path,
            worker: None,
            edk_active: false,
            stopped: false,
            finalized: false,
        };
        match self.start_hybrid_transfer(&download, &mut entry) {
            Ok(_) => {
                self.transfer_errors.remove(&hash);
            }
            Err(error) => {
                self.transfer_errors.insert(hash, error);
            }
        }
        let listen_note = entry
            .worker
            .as_ref()
            .map(
                |worker| match (worker.listen_addr(), worker.listen_error()) {
                    (Some(addr), _) => format!("hybrid bt listener: {addr}\n"),
                    (None, Some(error)) => {
                        format!("hybrid bt listener disabled: {error}\n")
                    }
                    (None, None) => "hybrid bt listener: disabled\n".to_string(),
                },
            )
            .unwrap_or_default();
        self.hybrids.insert(hash, entry);
        self.bt_attachments
            .entry(torrent_id)
            .or_default()
            .push(link.to_string());
        self.bt_hybrids.insert(torrent_id, hash);
        format!("attached {link} to torrent {torrent_id} (hybrid)\n{listen_note}")
    }

    pub fn detach_link(&mut self, torrent_id: usize) -> String {
        if let Some(hash) = self.bt_hybrids.remove(&torrent_id) {
            let had_links = self
                .bt_attachments
                .remove(&torrent_id)
                .is_some_and(|links| !links.is_empty());
            let mut remove_entry = false;
            if let Some(entry) = self.hybrids.get_mut(&hash) {
                if let Some(worker) = &entry.worker {
                    worker.cancel();
                }
                entry.worker = None;
                remove_entry = entry.finalized;
            }
            if remove_entry {
                self.hybrids.remove(&hash);
            }
            return if had_links {
                format!("detached links from torrent {torrent_id}\n")
            } else {
                "detachelink: no links attached to that torrent\n".to_string()
            };
        }
        if self
            .pending_hybrid_attachments
            .iter()
            .any(|(id, _)| *id == torrent_id)
        {
            self.pending_hybrid_attachments
                .retain(|(id, _)| *id != torrent_id);
            return format!("detached pending links from torrent {torrent_id}\n");
        }
        match self.bt_attachments.get_mut(&torrent_id) {
            Some(links) if !links.is_empty() => {
                links.clear();
                format!("detached links from torrent {torrent_id}\n")
            }
            _ => "detachelink: no links attached to that torrent\n".to_string(),
        }
    }

    fn poll_pending_hybrid_attachments_from(&mut self, bt_torrents: &[BtTorrent]) {
        if self.pending_hybrid_attachments.is_empty() {
            return;
        }
        let Some(bittorrent) = self.bittorrent.clone() else {
            self.pending_hybrid_attachments.clear();
            return;
        };
        let pending = std::mem::take(&mut self.pending_hybrid_attachments);
        let mut remaining = Vec::new();
        for (torrent_id, link) in pending {
            if !bt_torrents.iter().any(|torrent| torrent.id == torrent_id) {
                continue;
            }
            if bittorrent.torrent_bytes(torrent_id).is_some() {
                let _ = self.attach_link(torrent_id, &link);
            } else {
                remaining.push((torrent_id, link));
            }
        }
        self.pending_hybrid_attachments = remaining;
    }

    fn start_hybrid_transfer(
        &self,
        download: &Download,
        entry: &mut HybridDownload,
    ) -> Result<usize, String> {
        let mut config =
            HybridBtConfig::new(entry.spec.bt_info_hash, hybrid_peer_id(&download.file_hash));
        config.listen_port = self.hybrid_listen_port;
        config.trackers = entry.spec.trackers.clone();
        if let Some(bittorrent) = self.bittorrent.clone() {
            config.dht_lookup = Some(Arc::new(move |info_hash, timeout| {
                bittorrent.dht_lookup_peers(info_hash, timeout)
            }));
        }
        entry.worker = Some(BtHybridWorker::spawn(Arc::clone(&entry.file), config));
        self.start_hybrid_edk(download, entry)
    }

    fn start_hybrid_edk(
        &self,
        download: &Download,
        entry: &mut HybridDownload,
    ) -> Result<usize, String> {
        self.check_disk_for(download, &entry.part_path)?;
        entry.edk_active = false;
        if let Some(service) = &self.ed2k {
            let shared: Arc<dyn lphant_ed2k::SharedDownload> = entry.file.clone();
            let count = service
                .download_hybrid_with_server_sources(
                    download.clone(),
                    entry.part_path.clone(),
                    Vec::new(),
                    transfer_attempts(download),
                    shared,
                )
                .map_err(|error| error.to_string())?;
            entry.edk_active = count > 0;
            Ok(count)
        } else {
            Ok(0)
        }
    }

    fn remove_hybrid_mappings(&mut self, hash: &[u8; 16]) {
        let torrent_ids: Vec<usize> = self
            .bt_hybrids
            .iter()
            .filter(|(_, mapped)| *mapped == hash)
            .map(|(torrent_id, _)| *torrent_id)
            .collect();
        for torrent_id in torrent_ids {
            self.bt_hybrids.remove(&torrent_id);
            self.bt_attachments.remove(&torrent_id);
        }
    }

    fn abort_hybrid(&mut self, hash: &[u8; 16], error: String) {
        let Some(mut entry) = self.hybrids.remove(hash) else {
            return;
        };
        if let Some(worker) = &entry.worker {
            worker.cancel();
        }
        entry.worker = None;
        if let Some(service) = &self.ed2k {
            service.cancel_transfer(hash);
        }
        self.transfer_errors.insert(*hash, error);
        self.pending_transfers.remove(hash);
        if let Some(index) = self.downloads.find_by_hash(hash) {
            if let Some(download) = self.downloads.get_mut(index) {
                download.stop();
            }
        }
        self.remove_hybrid_mappings(hash);
    }

    fn finish_hybrid(&mut self, hash: &[u8; 16]) {
        let Some(entry) = self.hybrids.get(hash) else {
            return;
        };
        if entry.finalized {
            return;
        }
        let part_path = entry.part_path.clone();
        let state_path = entry.file.state_path();
        if let Some(entry) = self.hybrids.get_mut(hash) {
            entry.finalized = true;
            entry.edk_active = false;
        }
        if let Some(service) = &self.ed2k {
            service.cancel_transfer(hash);
        }
        let Some(mut download) = self
            .downloads
            .find_by_hash(hash)
            .and_then(|index| self.downloads.get(index))
            .cloned()
        else {
            return;
        };
        if let Some(entry) = self.hybrids.get(hash) {
            entry.file.sync_download_state(&mut download);
        }
        download.state = STATE_COMPLETE;
        if let Some(index) = self.downloads.find_by_hash(hash) {
            if let Some(existing) = self.downloads.get_mut(index) {
                existing.gaps = download.gaps.clone();
                existing.chunk_hashes = download.chunk_hashes.clone();
                existing.state = STATE_COMPLETE;
            }
        }
        if let Ok(final_path) = self.finalize_part_file(&download, &part_path) {
            self.completed_paths.insert(*hash, final_path.clone());
            if let Some(service) = &self.ed2k {
                let _ = service.share_download(&download, final_path);
            }
        }
        let _ = std::fs::remove_file(state_path);
        self.transfer_errors.remove(hash);
        self.pending_transfers.remove(hash);
        self.download_speeds.remove(hash);
    }

    fn poll_hybrids(&mut self) {
        if self.hybrids.is_empty() {
            return;
        }
        let hashes: Vec<[u8; 16]> = self.hybrids.keys().copied().collect();
        for hash in hashes {
            let (complete, error) = match self.hybrids.get(&hash) {
                Some(entry) => (entry.file.is_complete(), entry.file.error()),
                None => continue,
            };
            if let Some(index) = self.downloads.find_by_hash(&hash) {
                if let Some(entry) = self.hybrids.get(&hash) {
                    if let Some(download) = self.downloads.get_mut(index) {
                        entry.file.sync_download_state(download);
                        if complete {
                            download.state = STATE_COMPLETE;
                        }
                    }
                }
            }
            if let Some(error) = error {
                self.abort_hybrid(&hash, error);
                continue;
            }
            if complete {
                let finalized = self.hybrids.get(&hash).is_some_and(|entry| entry.finalized);
                if !finalized {
                    self.finish_hybrid(&hash);
                }
            }
        }
    }

    fn auto_match_rows(&self) -> Vec<AutoMatchRow> {
        let mut rows: Vec<AutoMatchRow> = self
            .auto_matches
            .iter()
            .map(|(&torrent_id, entry)| AutoMatchRow {
                torrent_id,
                query: entry.query.clone(),
                status: entry.status.clone(),
                error: entry.error.clone(),
                candidates: entry
                    .candidates
                    .iter()
                    .enumerate()
                    .map(|(index, candidate)| match_row(index, candidate))
                    .collect(),
            })
            .collect();
        rows.sort_by_key(|row| row.torrent_id);
        rows
    }

    fn refresh_local_auto_matches(&mut self, torrents: &[BtTorrent]) {
        if self.search_results.is_empty() && self.kad_search_results.is_empty() {
            return;
        }
        let Some(bittorrent) = self.bittorrent.clone() else {
            return;
        };
        for torrent in torrents {
            if self.bt_hybrids.contains_key(&torrent.id) {
                continue;
            }
            let Some(bytes) = bittorrent.torrent_bytes(torrent.id) else {
                continue;
            };
            let Ok(info) = TorrentInfo::parse(&bytes) else {
                continue;
            };
            if !info.single_file || info.files.len() != 1 {
                continue;
            }
            let candidates = candidates_for_torrent(
                torrent.id,
                &info,
                &self.search_results,
                &self.kad_search_results,
            );
            if candidates.is_empty() {
                continue;
            }
            let entry = self
                .auto_matches
                .entry(torrent.id)
                .or_insert_with(|| AutoMatchEntry {
                    query: info.name.clone(),
                    status: "done".to_string(),
                    candidates: Vec::new(),
                    error: None,
                    attempts: 0,
                    next_attempt: None,
                    in_flight: false,
                });
            merge_auto_match_candidates(&mut entry.candidates, candidates);
            entry.query = info.name;
            if !entry.in_flight {
                entry.status = "done".to_string();
                entry.error = None;
                entry.next_attempt = None;
            }
        }
    }

    fn apply_auto_match_result(&mut self, result: AutoMatchResult) {
        let Some(entry) = self.auto_matches.get_mut(&result.torrent_id) else {
            return;
        };
        entry.in_flight = false;
        let edk_ok = result.ed2k.is_ok();
        let kad_ok = result.kad.is_ok();
        let edk_results: &[SearchResultItem] = result.ed2k.as_deref().unwrap_or(&[]);
        let kad_results: &[KadKeyword] = result.kad.as_deref().unwrap_or(&[]);
        let parsed = self
            .bittorrent
            .as_ref()
            .and_then(|bt| bt.torrent_bytes(result.torrent_id))
            .and_then(|bytes| TorrentInfo::parse(&bytes).ok())
            .filter(|info| info.single_file && info.files.len() == 1);
        if let Some(info) = parsed {
            let candidates =
                candidates_for_torrent(result.torrent_id, &info, edk_results, kad_results);
            merge_auto_match_candidates(&mut entry.candidates, candidates);
            entry.query = info.name;
        }
        let mut errors = Vec::new();
        if let Err(error) = &result.ed2k {
            errors.push(format!("eDonkey: {error}"));
        }
        if let Err(error) = &result.kad {
            errors.push(format!("Kad: {error}"));
        }
        if (edk_ok || kad_ok) && !(errors.len() == 2 && entry.candidates.is_empty()) {
            entry.status = "done".to_string();
            entry.error = (!errors.is_empty()).then(|| errors.join("; "));
            if !errors.is_empty() && entry.candidates.is_empty() {
                entry.status = "done".to_string();
            }
        } else if entry.candidates.is_empty() {
            entry.status = "error".to_string();
            entry.error = Some(errors.join("; "));
            if entry.attempts < 3 {
                entry.next_attempt = Some(Instant::now() + Duration::from_secs(30));
            }
        } else {
            entry.status = "done".to_string();
            entry.error = Some(errors.join("; "));
        }
    }

    fn poll_auto_matches_from(&mut self, torrents: &[BtTorrent]) {
        while let Ok(result) = self.auto_match_rx.try_recv() {
            self.apply_auto_match_result(result);
        }
        if self.web_state.is_none() {
            return;
        }
        let Some(bittorrent) = self.bittorrent.clone() else {
            self.auto_matches.clear();
            return;
        };
        let active_ids: HashSet<usize> = torrents.iter().map(|torrent| torrent.id).collect();
        self.auto_matches
            .retain(|id, _| active_ids.contains(id) && !self.bt_hybrids.contains_key(id));
        for torrent in torrents {
            if self.bt_hybrids.contains_key(&torrent.id) {
                continue;
            }
            let Some(bytes) = bittorrent.torrent_bytes(torrent.id) else {
                continue;
            };
            let Ok(info) = TorrentInfo::parse(&bytes) else {
                let entry = self
                    .auto_matches
                    .entry(torrent.id)
                    .or_insert_with(|| AutoMatchEntry {
                        query: format!("torrent {}", torrent.id),
                        status: "error".to_string(),
                        candidates: Vec::new(),
                        error: None,
                        attempts: 0,
                        next_attempt: None,
                        in_flight: false,
                    });
                entry.status = "error".to_string();
                entry.error = Some("invalid torrent metadata".to_string());
                entry.next_attempt = None;
                continue;
            };
            let single = info.single_file && info.files.len() == 1;
            let entry = self
                .auto_matches
                .entry(torrent.id)
                .or_insert_with(|| AutoMatchEntry {
                    query: info.name.clone(),
                    status: if single {
                        "pending".to_string()
                    } else {
                        "skipped".to_string()
                    },
                    candidates: Vec::new(),
                    error: (!single)
                        .then(|| "only single-file torrents are matched automatically".to_string()),
                    attempts: 0,
                    next_attempt: single.then(Instant::now),
                    in_flight: false,
                });
            if entry.attempts == 0 && !entry.in_flight {
                entry.query = info.name.clone();
            }
            if !single {
                entry.status = "skipped".to_string();
                entry.error =
                    Some("only single-file torrents are matched automatically".to_string());
                entry.next_attempt = None;
            } else if entry.status == "skipped" {
                entry.status = "pending".to_string();
                entry.error = None;
                entry.next_attempt = Some(Instant::now());
            }
        }
        self.refresh_local_auto_matches(torrents);
        let now = Instant::now();
        let active = self
            .auto_matches
            .values()
            .filter(|entry| entry.in_flight)
            .count();
        let mut slots = 2usize.saturating_sub(active);
        let mut ready: Vec<usize> = self
            .auto_matches
            .iter()
            .filter(|(_, entry)| {
                !entry.in_flight
                    && entry.attempts < 3
                    && matches!(entry.status.as_str(), "pending" | "error")
                    && entry.next_attempt.is_some_and(|at| at <= now)
            })
            .map(|(&id, _)| id)
            .collect();
        ready.sort_unstable();
        for id in ready {
            if slots == 0 {
                break;
            }
            let Some(query) = self.auto_matches.get(&id).map(|entry| entry.query.clone()) else {
                continue;
            };
            let edk_handle = self.ed2k.as_ref().map(Ed2kService::search_handle);
            let kad = self.kad.clone();
            let targets = self.global_search_targets();
            let sender = self.auto_match_tx.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("lphant-match-{id}"))
                .spawn(move || {
                    let global_handle = (!targets.is_empty()).then(|| {
                        let query = query.clone();
                        std::thread::spawn(move || {
                            global_search_udp(&targets, &query, Duration::from_secs(3))
                        })
                    });
                    let local = match &edk_handle {
                        Some(handle) => handle.search(&query, Duration::from_secs(5)),
                        None => Err(io::Error::new(
                            io::ErrorKind::NotConnected,
                            "eDonkey service disabled",
                        )),
                    };
                    let global = global_handle
                        .and_then(|handle| handle.join().ok())
                        .unwrap_or_default();
                    let ed2k = combine_auto_ed2k_results(local, global);
                    let kad_key = kad_keyword_key(&query);
                    let kad = match (&kad, NodeId::from_hex(&kad_key)) {
                        (Some(service), Some(key)) => service
                            .lookup_keywords(key, Duration::from_secs(5))
                            .map_err(|error| error.to_string()),
                        (Some(_), None) => Err("invalid Kad keyword key".to_string()),
                        (None, _) => Err("Kad is disabled".to_string()),
                    };
                    let _ = sender.send(AutoMatchResult {
                        torrent_id: id,
                        ed2k,
                        kad,
                    });
                });
            match spawned {
                Ok(_) => {
                    if let Some(entry) = self.auto_matches.get_mut(&id) {
                        entry.in_flight = true;
                        entry.status = "searching".to_string();
                        entry.attempts = entry.attempts.saturating_add(1);
                        entry.next_attempt = None;
                    }
                    slots = slots.saturating_sub(1);
                }
                Err(error) => {
                    if let Some(entry) = self.auto_matches.get_mut(&id) {
                        entry.status = "error".to_string();
                        entry.error = Some(format!("auto match worker: {error}"));
                        entry.next_attempt = Some(Instant::now() + Duration::from_secs(30));
                    }
                }
            }
        }
    }

    fn begin_match(&mut self, query: String) {
        self.match_query = query;
        self.match_candidates.clear();
        self.match_error = None;
    }

    fn format_match_output(&self, title: &str) -> String {
        if self.match_candidates.is_empty() {
            let suffix = self
                .match_error
                .as_ref()
                .map(|error| format!(": {error}"))
                .unwrap_or_default();
            return format!("match-torrent: no compatible candidates for {title}{suffix}\n");
        }
        let mut out = format!(
            "match-torrent: {} candidate(s) for {title}\n",
            self.match_candidates.len()
        );
        for (index, candidate) in self.match_candidates.iter().enumerate() {
            let target = if let Some(id) = candidate.torrent_id {
                format!("torrent {id}")
            } else if let Some(path) = &candidate.torrent_file {
                path.display().to_string()
            } else {
                "-".to_string()
            };
            let note = candidate
                .note
                .as_ref()
                .map(|note| format!(" [{note}]"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "  {index}: {} {} {} ({} bytes) target={}{}",
                candidate.source,
                candidate.confidence.label(),
                candidate.name,
                candidate.size,
                target,
                note
            );
        }
        if let Some(error) = &self.match_error {
            let _ = writeln!(out, "match-torrent: {error}");
        }
        out.push_str("use 'match-attach <index>' to attach a compatible candidate\n");
        out
    }

    pub fn match_torrent_for_torrent(&mut self, torrent_id: usize, query: Option<&str>) -> String {
        let Some(bittorrent) = self.bittorrent.clone() else {
            self.begin_match(format!("torrent {torrent_id}"));
            let error = "BitTorrent is disabled".to_string();
            self.match_error = Some(error.clone());
            return format!("match-torrent: {error}\n");
        };
        let Some(bytes) = bittorrent.torrent_bytes(torrent_id) else {
            let title = bittorrent
                .get(torrent_id)
                .and_then(|torrent| torrent.name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("torrent {torrent_id}"));
            self.begin_match(title);
            let error = "torrent metadata is not resolved yet".to_string();
            self.match_error = Some(error.clone());
            return format!("match-torrent: {error}\n");
        };
        let torrent = match TorrentInfo::parse(&bytes) {
            Ok(torrent) => torrent,
            Err(error) => {
                self.begin_match(format!("torrent {torrent_id}"));
                let message = error.to_string();
                self.match_error = Some(message.clone());
                return format!("match-torrent: {message}\n");
            }
        };
        if !torrent.single_file || torrent.files.len() != 1 {
            self.begin_match(torrent.name.clone());
            self.match_error = Some("only single-file torrents can be matched".to_string());
            return self.format_match_output(&torrent.name);
        }
        let query = query
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| torrent.name.clone());
        self.begin_match(query.clone());
        self.search_results.clear();
        self.ed2k_search_error = None;
        if let Err(error) = self.search(&query) {
            self.ed2k_search_error = Some(error);
        }
        self.kad_search_results.clear();
        self.kad_search_error = None;
        let kad_key = kad_keyword_key(&query);
        let _ = self.handle_kad(KadAction::SearchKeyword(kad_key));

        self.match_candidates = candidates_for_torrent(
            torrent_id,
            &torrent,
            &self.search_results,
            &self.kad_search_results,
        );
        if self.match_candidates.is_empty() {
            let mut errors = Vec::new();
            if let Some(error) = &self.ed2k_search_error {
                errors.push(format!("eDonkey: {error}"));
            }
            if let Some(error) = &self.kad_search_error {
                errors.push(format!("Kad: {error}"));
            }
            if !errors.is_empty() {
                self.match_error = Some(errors.join("; "));
            }
        }
        self.format_match_output(&format!(
            "{} ({} bytes)",
            torrent.name, torrent.total_length
        ))
    }

    pub fn match_search_result_for_torrents(
        &mut self,
        engine: MatchEngine,
        index: usize,
        torrent_file: Option<&str>,
    ) -> String {
        let (name, size, hash, source) = match engine {
            MatchEngine::Ed2k => {
                let Some(item) = self.search_results.get(index) else {
                    self.begin_match(format!("eDonkey result {index}"));
                    let error = "invalid eDonkey result index".to_string();
                    self.match_error = Some(error.clone());
                    return format!("match-torrent: {error}\n");
                };
                let Some(size) = item.size64() else {
                    self.begin_match(format!("eDonkey result {index}"));
                    let error = "eDonkey result has no size".to_string();
                    self.match_error = Some(error.clone());
                    return format!("match-torrent: {error}\n");
                };
                (
                    item.name().unwrap_or("(unnamed)").to_string(),
                    size,
                    item.hash,
                    "eDonkey",
                )
            }
            MatchEngine::Kad => {
                let Some(keyword) = self.kad_search_results.get(index) else {
                    self.begin_match(format!("Kad result {index}"));
                    let error = "invalid Kad result index".to_string();
                    self.match_error = Some(error.clone());
                    return format!("match-torrent: {error}\n");
                };
                (keyword.name.clone(), keyword.size, keyword.file_hash, "Kad")
            }
        };
        if size == 0 || name.trim().is_empty() {
            self.begin_match(name.clone());
            let error = "search result has no usable name/size".to_string();
            self.match_error = Some(error.clone());
            return format!("match-torrent: {error}\n");
        }
        let ed2k_link = format_ed2k_link(&name, size, &hash);
        self.begin_match(name.clone());
        let mut seen = HashSet::new();
        if let Some(bittorrent) = self.bittorrent.clone() {
            for entry in bittorrent.list() {
                let Some(bytes) = bittorrent.torrent_bytes(entry.id) else {
                    continue;
                };
                let Ok(info) = TorrentInfo::parse(&bytes) else {
                    continue;
                };
                let Some(confidence) = match_confidence(&name, size, &info.name, info.total_length)
                else {
                    continue;
                };
                let hash_hex = hex(&info.info_hash);
                if !seen.insert(hash_hex.clone()) {
                    continue;
                }
                let single = info.single_file && info.files.len() == 1;
                self.match_candidates.push(MatchCandidate {
                    source: "Torrent".to_string(),
                    name: info.name.clone(),
                    size: info.total_length,
                    confidence,
                    hash: hash_hex,
                    torrent_id: Some(entry.id),
                    torrent_file: None,
                    ed2k_link: Some(ed2k_link.clone()),
                    attachable: single,
                    note: (!single).then(|| "multi-file torrent not supported yet".to_string()),
                });
            }
        }
        if let Some(path) = torrent_file.map(str::trim).filter(|path| !path.is_empty()) {
            let bytes = match fs::read(path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.match_error = Some(format!("read {path}: {error}"));
                    return format!("match-torrent: read {path}: {error}\n");
                }
            };
            let info = match TorrentInfo::parse(&bytes) {
                Ok(info) => info,
                Err(error) => {
                    self.match_error = Some(error.to_string());
                    return format!("match-torrent: {path}: {error}\n");
                }
            };
            let Some(confidence) = match_confidence(&name, size, &info.name, info.total_length)
            else {
                self.match_error = Some(format!("{path}: size/name does not match"));
                return format!("match-torrent: {path} does not match {name} ({size} bytes)\n");
            };
            let hash_hex = hex(&info.info_hash);
            if seen.insert(hash_hex.clone()) {
                let single = info.single_file && info.files.len() == 1;
                self.match_candidates.push(MatchCandidate {
                    source: "Torrent file".to_string(),
                    name: info.name.clone(),
                    size: info.total_length,
                    confidence,
                    hash: hash_hex,
                    torrent_id: None,
                    torrent_file: Some(PathBuf::from(path)),
                    ed2k_link: Some(ed2k_link.clone()),
                    attachable: single,
                    note: (!single).then(|| "multi-file torrent not supported yet".to_string()),
                });
            }
        }
        self.match_candidates.sort_by(|left, right| {
            right
                .attachable
                .cmp(&left.attachable)
                .then(right.confidence.cmp(&left.confidence))
                .then(left.name.cmp(&right.name))
                .then(left.size.cmp(&right.size))
        });
        self.match_candidates.truncate(50);
        self.format_match_output(&format!("{source} result {name} ({size} bytes)"))
    }

    pub fn match_attach(&mut self, torrent_id: Option<usize>, index: usize) -> String {
        self.match_error = None;
        let auto_candidate = torrent_id.and_then(|expected_id| {
            self.auto_matches
                .get(&expected_id)
                .and_then(|entry| entry.candidates.get(index))
                .cloned()
        });
        let Some(candidate) = auto_candidate.or_else(|| self.match_candidates.get(index).cloned())
        else {
            let error = "invalid candidate index".to_string();
            self.match_error = Some(error.clone());
            return format!("match-attach: {error}\n");
        };
        if let Some(expected_id) = torrent_id {
            match candidate.torrent_id {
                Some(actual_id) if actual_id == expected_id => {}
                Some(actual_id) => {
                    let error =
                        format!("candidate {index} targets torrent {actual_id}, not {expected_id}");
                    self.match_error = Some(error.clone());
                    return format!("match-attach: {error}\n");
                }
                None => {
                    let error = format!(
                        "candidate {index} is a local torrent file, not torrent {expected_id}"
                    );
                    self.match_error = Some(error.clone());
                    return format!("match-attach: {error}\n");
                }
            }
        }
        if !candidate.attachable {
            let note = candidate.note.as_deref().unwrap_or("not attachable");
            let error = format!("candidate {index} is not attachable ({note})");
            self.match_error = Some(error.clone());
            return format!("match-attach: {error}\n");
        }
        let Some(link) = candidate.ed2k_link else {
            let error = format!("candidate {index} has no eDonkey link");
            self.match_error = Some(error.clone());
            return format!("match-attach: {error}\n");
        };
        let torrent_id = if let Some(id) = candidate.torrent_id {
            id
        } else if let Some(path) = &candidate.torrent_file {
            let Some(bittorrent) = self.bittorrent.clone() else {
                let error = "BitTorrent is disabled".to_string();
                self.match_error = Some(error.clone());
                return format!("match-attach: {error}\n");
            };
            let bytes = match fs::read(path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    let message = format!("read {}: {error}", path.display());
                    self.match_error = Some(message.clone());
                    return format!("match-attach: {message}\n");
                }
            };
            let added = match bittorrent.add_torrent_file(bytes.clone()) {
                Ok(id) => id,
                Err(error) => {
                    let message = format!("add torrent: {error}");
                    self.match_error = Some(message.clone());
                    return format!("match-attach: {message}\n");
                }
            };
            let output = self.attach_link_bytes(&bittorrent, added, &link, &bytes);
            if output.starts_with("attach:") {
                let _ = bittorrent.remove(added, false);
                self.match_error = Some(output.trim().to_string());
            }
            return output;
        } else {
            let error = format!("candidate {index} has no torrent target");
            self.match_error = Some(error.clone());
            return format!("match-attach: {error}\n");
        };
        let output = self.attach_link(torrent_id, &link);
        if output.starts_with("attach:") {
            self.match_error = Some(output.trim().to_string());
        }
        output
    }

    #[cfg(test)]
    fn shared_snapshot_rows(&self) -> Vec<SharedRow> {
        let bt_torrents = self.bt_snapshot();
        self.shared_snapshot_rows_from(&bt_torrents)
    }

    fn shared_snapshot_rows_from(&self, bt_torrents: &[BtTorrent]) -> Vec<SharedRow> {
        if let Some(service) = &self.ed2k {
            let (waiting, active) = service.uploads();
            return service
                .shared_files()
                .into_iter()
                .map(|file| {
                    let edk_uploaded = service.uploaded_for_file(&file.file_hash);
                    let bt_uploaded =
                        self.bt_uploaded_for_shared(&file.name, file.size, bt_torrents);
                    SharedRow {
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
                        uploaded: edk_uploaded.saturating_add(bt_uploaded),
                        edk_uploaded,
                        bt_uploaded,
                    }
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
                let bt_uploaded =
                    self.bt_uploaded_for_shared(&download.name, download.size, bt_torrents);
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
                    uploaded: bt_uploaded,
                    edk_uploaded: 0,
                    bt_uploaded,
                }
            })
            .collect()
    }

    fn bt_uploaded_for_shared(&self, name: &str, size: u64, bt_torrents: &[BtTorrent]) -> u64 {
        let Some(bittorrent) = &self.bittorrent else {
            return 0;
        };
        let mut total = 0u64;
        for torrent in bt_torrents {
            let cumulative = self
                .bt_uploaded_totals
                .get(&torrent.info_hash)
                .map(|entry| entry.cumulative)
                .unwrap_or(torrent.uploaded_bytes);
            if cumulative == 0 {
                continue;
            }
            let Some(bytes) = bittorrent.torrent_bytes(torrent.id) else {
                continue;
            };
            let Ok(info) = TorrentInfo::parse(&bytes) else {
                continue;
            };
            if bt_info_matches_shared_file(&info, name, size) {
                total = total.saturating_add(cumulative);
            }
        }
        total
    }

    fn poll_bt_watch_dir(&mut self) {
        if self.bt_watch_checked_at.elapsed() < self.bt_watch_backoff.interval() {
            return;
        }
        if !self.config.get_bool("BTAutoaddTorrents").unwrap_or(true) {
            return;
        }
        let Some(session) = self.bittorrent.clone() else {
            return;
        };
        let Some(dir) = self
            .config
            .get_string("BTWatchDir")
            .map(str::trim)
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
        else {
            return;
        };
        self.bt_watch_checked_at = Instant::now();
        let Ok(entries) = fs::read_dir(&dir) else {
            // A temporarily missing/unreadable watch directory keeps the
            // fast polling fallback so it is picked up promptly once created.
            self.bt_watch_backoff.note_change();
            return;
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("torrent"))
            })
            .collect();
        paths.sort();
        let autostart = self.config.get_bool("BTAutostartTorrents").unwrap_or(true);
        let mut changed = false;
        for path in paths {
            let stamp = match fs::metadata(&path) {
                Ok(metadata) => (metadata.modified().ok(), metadata.len()),
                Err(_) => {
                    changed = true;
                    continue;
                }
            };
            if self.bt_watch_seen.get(&path) == Some(&stamp) {
                continue;
            }
            changed = true;
            self.bt_watch_seen.insert(path.clone(), stamp);
            let result = fs::read(&path)
                .map_err(|error| error.to_string())
                .and_then(|bytes| {
                    if autostart {
                        session.add_torrent_file(bytes)
                    } else {
                        session.add_torrent_file_paused(bytes)
                    }
                    .map_err(|error| error.to_string())
                });
            match result {
                Ok(id) => eprintln!("bt watch: added torrent {id} from {}", path.display()),
                Err(error) => eprintln!("bt watch: {}: {error}", path.display()),
            }
        }
        let seen_before = self.bt_watch_seen.len();
        self.bt_watch_seen.retain(|path, _| path.exists());
        if self.bt_watch_seen.len() != seen_before {
            changed = true;
        }
        if changed {
            self.bt_watch_backoff.note_change();
        } else {
            self.bt_watch_backoff.note_unchanged();
        }
    }

    #[cfg(test)]
    fn enforce_bt_seed_idle(&mut self) {
        let bt_torrents = self.bt_snapshot();
        self.enforce_bt_seed_idle_from(&bt_torrents);
    }

    fn enforce_bt_seed_idle_from(&mut self, torrents: &[BtTorrent]) {
        let minutes = self.config.get_int("BTSeedIdleTimeout").unwrap_or(0);
        if minutes <= 0 {
            self.bt_seed_idle.clear();
            return;
        }
        let timeout = Duration::from_secs(minutes as u64 * 60);
        let Some(bittorrent) = self.bittorrent.clone() else {
            self.bt_seed_idle.clear();
            return;
        };
        let now = Instant::now();
        let mut active = HashSet::new();
        for torrent in torrents {
            if !torrent.finished || torrent.state != "live" {
                continue;
            }
            active.insert(torrent.info_hash.clone());
            let last_activity = match self.bt_seed_idle.get(&torrent.info_hash) {
                Some((since, uploaded))
                    if *uploaded == torrent.uploaded_bytes && torrent.upload_bytes_per_sec == 0 =>
                {
                    *since
                }
                _ => {
                    self.bt_seed_idle
                        .insert(torrent.info_hash.clone(), (now, torrent.uploaded_bytes));
                    now
                }
            };
            if now.duration_since(last_activity) >= timeout && bittorrent.pause(torrent.id).is_ok()
            {
                eprintln!(
                    "bt: paused torrent {} after {} min seed idle timeout",
                    torrent.id, minutes
                );
                self.bt_seed_idle.remove(&torrent.info_hash);
            }
        }
        self.bt_seed_idle
            .retain(|info_hash, _| active.contains(info_hash));
    }

    #[cfg(test)]
    fn poll_bt_completed_scripts(&mut self) {
        let bt_torrents = self.bt_snapshot();
        self.poll_bt_completed_scripts_from(&bt_torrents);
    }

    fn poll_bt_completed_scripts_from(&mut self, torrents: &[BtTorrent]) {
        let script = self
            .config
            .get_string("BTCompletedScript")
            .unwrap_or_default()
            .trim()
            .to_string();
        if self.bittorrent.is_none() {
            return;
        }
        let download_dir = self
            .bt_download_dir
            .clone()
            .or_else(|| self.download_dir.clone())
            .unwrap_or_else(|| PathBuf::from("."));
        let mut active = HashSet::new();
        for torrent in torrents {
            if !torrent.finished {
                continue;
            }
            active.insert(torrent.info_hash.clone());
            if script.is_empty() || !self.bt_completed_seen.insert(torrent.info_hash.clone()) {
                continue;
            }
            let name = torrent
                .name
                .clone()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| torrent.info_hash.clone());
            let path = download_dir.join(&name).display().to_string();
            let dir = download_dir.display().to_string();
            let hash = torrent.info_hash.clone();
            let script = script.clone();
            eprintln!(
                "bt script: running {script} for {name} (torrent {})",
                torrent.id
            );
            std::thread::spawn(move || {
                match std::process::Command::new(&script)
                    .arg(&path)
                    .arg(&hash)
                    .arg(&dir)
                    .status()
                {
                    Ok(status) if status.success() => {
                        eprintln!("bt script: {script} exited successfully");
                    }
                    Ok(status) => eprintln!("bt script: {script} exited with {status}"),
                    Err(error) => eprintln!("bt script: {script}: {error}"),
                }
            });
        }
        self.bt_completed_seen
            .retain(|info_hash| active.contains(info_hash));
    }

    #[cfg(test)]
    fn poll_bt_copy_to_incoming(&mut self) {
        let bt_torrents = self.bt_snapshot();
        self.poll_bt_copy_to_incoming_from(&bt_torrents);
    }

    fn poll_bt_copy_to_incoming_from(&mut self, torrents: &[BtTorrent]) {
        if !self.config.get_bool("BTCopyToIncoming").unwrap_or(false) {
            return;
        }
        if self.bittorrent.is_none() {
            return;
        }
        let Some(incoming) = self.first_config_path("SharedFolders") else {
            return;
        };
        let Some(download_dir) = self
            .bt_download_dir
            .clone()
            .or_else(|| self.download_dir.clone())
        else {
            return;
        };
        let now = Instant::now();
        for torrent in torrents {
            if !torrent.finished || self.bt_copied.contains(&torrent.info_hash) {
                continue;
            }
            if self
                .bt_copy_failed
                .get(&torrent.info_hash)
                .is_some_and(|retry| now < *retry)
            {
                continue;
            }
            let Some(name) = torrent.name.clone().filter(|name| !name.trim().is_empty()) else {
                continue;
            };
            let source = download_dir.join(&name);
            if !source.exists() {
                self.bt_copy_failed
                    .insert(torrent.info_hash.clone(), now + Duration::from_secs(60));
                continue;
            }
            if let Err(error) = copy_to_shared(&source, &incoming) {
                eprintln!("bt copy: {}: {error}", source.display());
                self.bt_copy_failed
                    .insert(torrent.info_hash.clone(), now + Duration::from_secs(60));
                continue;
            }
            self.bt_copy_failed.remove(&torrent.info_hash);
            self.bt_copied.insert(torrent.info_hash.clone());
            eprintln!(
                "bt copy: copied {} to {}",
                source.display(),
                incoming.display()
            );
        }
    }

    fn enforce_bt_seed_ratio_from(&mut self, torrents: &[BtTorrent]) {
        let Some(bittorrent) = self.bittorrent.clone() else {
            return;
        };
        let ratio = self
            .config
            .get_int("BTSeedRatio")
            .unwrap_or(200)
            .clamp(0, i32::MAX) as u32;
        for id in bittorrent.enforce_seed_ratio_from(torrents, ratio) {
            eprintln!("bt: paused torrent {id} after reaching {ratio}% seed ratio");
        }
    }

    fn update_bt_uploaded_totals_from(&mut self, torrents: &[BtTorrent]) {
        if self.bittorrent.is_none() {
            return;
        }
        for torrent in torrents {
            let entry = self
                .bt_uploaded_totals
                .entry(torrent.info_hash.clone())
                .or_default();
            if update_bt_uploaded_entry(entry, torrent.uploaded_bytes) {
                self.bt_uploaded_dirty = true;
            }
        }
    }

    fn persist_bt_uploaded_totals_if_due(&mut self, force: bool) {
        if !self.bt_uploaded_dirty {
            return;
        }
        if !force && self.bt_uploaded_last_save.elapsed() < Duration::from_secs(2) {
            return;
        }
        if let Some(dir) = &self.bt_persistence_dir {
            let path = dir.join("uploaded.stats");
            let _ = save_bt_uploaded_stats(&path, &self.bt_uploaded_totals);
        }
        self.bt_uploaded_dirty = false;
        self.bt_uploaded_last_save = Instant::now();
    }

    /// Periodic idle work: drain transfer worker events and refresh the
    /// web snapshot so pages/API stay live without a CLI command. Called by
    /// the foreground loop and the daemon accept loop while idle.
    pub fn tick(&mut self) {
        // One BitTorrent view per tick, shared by every subsystem and the web
        // snapshot so a busy tick does not lock/walk librqbit repeatedly.
        let bt_torrents = self.bt_snapshot();
        self.observe_bt_restore(&bt_torrents);
        self.poll_pending_hybrid_attachments_from(&bt_torrents);
        self.poll_hybrids();
        self.poll_auto_matches_from(&bt_torrents);
        self.drain_transfer_events();
        self.poll_kad_source_queries();
        self.poll_global_source_queries();
        self.retry_pending_transfers();
        self.refresh_shared_folders_if_changed();
        self.publish_shared_kad_if_due();
        self.sample_disk_space();
        self.sample_rate_usage();
        self.sample_upload_speeds();
        self.refresh_rate_totals();
        self.apply_rate_limits_from(&bt_torrents);
        self.enforce_bt_seed_ratio_from(&bt_torrents);
        self.enforce_bt_seed_idle_from(&bt_torrents);
        self.poll_bt_watch_dir();
        self.poll_bt_copy_to_incoming_from(&bt_torrents);
        self.poll_bt_completed_scripts_from(&bt_torrents);
        self.update_bt_uploaded_totals_from(&bt_torrents);
        self.persist_bt_uploaded_totals_if_due(false);
        self.refresh_web_with_bt(&bt_torrents);
    }

    fn observe_bt_restore(&mut self, torrents: &[BtTorrent]) {
        let Some(started) = self.bt_restore_started_at else {
            return;
        };
        if self.bittorrent.is_none() {
            self.bt_restore_started_at = None;
            return;
        }
        if torrents
            .iter()
            .any(|torrent| torrent.state == "initializing")
        {
            return;
        }
        let elapsed = duration_nanos(started.elapsed());
        self.startup_diag.bt_restore_settled_nanos = elapsed;
        self.bt_restore_started_at = None;
        self.shared_folders_restore_grace_until =
            Some(SystemTime::now() + SHARED_RESTORE_TOUCH_AFTER);
        eprintln!(
            "bt restore: settled in {} ms [{}]",
            elapsed / 1_000_000,
            bt_state_summary(torrents)
        );
    }

    fn poll_shared_folder_scan(&mut self) {
        match self.shared_folders_scan.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => {
                self.shared_folders_scan = None;
                self.shared_folders_hashes = result.hashes;
                let _ = self.persist_shared_hash_cache();
                self.shared_cache_runtime
                    .record_hash(result.hashed_bytes, result.hash_nanos);
                if !self.startup_shared_diag_frozen {
                    self.startup_diag.shared_hash_bytes = self
                        .startup_diag
                        .shared_hash_bytes
                        .saturating_add(result.hashed_bytes);
                    self.startup_diag.shared_hash_nanos = self
                        .startup_diag
                        .shared_hash_nanos
                        .saturating_add(result.hash_nanos);
                    self.startup_shared_diag_frozen = true;
                }
                if result.hashed_bytes > 0 {
                    eprintln!(
                        "shared hash: {} bytes in {} ms",
                        result.hashed_bytes,
                        result.hash_nanos / 1_000_000
                    );
                }
                self.shared_folders_deferred = !result.deferred.is_empty();
                if let Some(service) = &self.ed2k {
                    sync_shared_folders(
                        service,
                        &self.config,
                        &self.completed_paths,
                        &self.downloads,
                        &self.file_notes,
                        &result.files,
                        &result.deferred,
                    );
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.shared_folders_scan = None;
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn poll_shared_folder_hash_jobs(&mut self) {
        let mut remaining = Vec::new();
        let mut completed = Vec::new();
        for job in std::mem::take(&mut self.shared_folder_hash_jobs) {
            match job.receiver.try_recv() {
                Ok(Some(outcome)) => {
                    self.shared_cache_runtime
                        .record_hash(outcome.bytes, outcome.nanos);
                    if !self.startup_shared_diag_frozen {
                        self.startup_diag.shared_hash_bytes = self
                            .startup_diag
                            .shared_hash_bytes
                            .saturating_add(outcome.bytes);
                        self.startup_diag.shared_hash_nanos = self
                            .startup_diag
                            .shared_hash_nanos
                            .saturating_add(outcome.nanos);
                    }
                    eprintln!(
                        "shared hash: {} bytes in {} ms ({})",
                        outcome.bytes,
                        outcome.nanos / 1_000_000,
                        job.path.display()
                    );
                    let current = fs::metadata(&job.path).ok();
                    let modified = current
                        .as_ref()
                        .and_then(|metadata| metadata.modified().ok());
                    let len = current.as_ref().map_or(0, |metadata| metadata.len());
                    if modified == job.modified && len == job.len {
                        completed.push((
                            job.path,
                            job.modified,
                            job.len,
                            outcome.file_hash,
                            outcome.part_hashes,
                        ));
                    }
                }
                Ok(None) | Err(TryRecvError::Disconnected) => {}
                Err(TryRecvError::Empty) => remaining.push(job),
            }
        }
        self.shared_folder_hash_jobs = remaining;
        if !completed.is_empty() {
            for (path, modified, len, hash, part_hashes) in completed {
                self.shared_folders_hashes.insert(
                    path,
                    SharedFolderHashEntry {
                        modified,
                        len,
                        hash,
                        part_hashes,
                    },
                );
            }
            let _ = self.persist_shared_hash_cache();
            self.shared_folders_deferred = true;
        }
    }

    fn refresh_shared_folders_if_changed(&mut self) {
        self.poll_shared_folder_scan();
        self.poll_shared_folder_hash_jobs();
        if self.shared_folders_scan.is_some()
            || self.ed2k.is_none()
            || self.shared_folders_checked_at.elapsed() < self.shared_folders_backoff.interval()
        {
            return;
        }
        self.shared_folders_checked_at = Instant::now();
        let stamp = shared_folders_stamp(&self.config);
        if stamp == self.shared_folders_stamp && !self.shared_folders_deferred {
            self.shared_folders_backoff.note_unchanged();
            // No files or no changes on the first pass: close the startup
            // snapshot so later live additions don't leak into it.
            if !self.startup_shared_diag_frozen {
                self.startup_shared_diag_frozen = true;
            }
            return;
        }
        self.shared_folders_backoff.note_change();
        let previous: HashMap<PathBuf, Option<(SystemTime, u64)>> =
            self.shared_folders_stamp.iter().cloned().collect();
        let mut target: HashMap<PathBuf, (SystemTime, u64)> = HashMap::new();
        let mut deferred = Vec::new();
        let mut scan_exact = 0u64;
        let mut scan_grace = 0u64;
        let mut scan_miss = 0u64;
        let mut scan_deferred = 0u64;
        for (path, metadata) in &stamp {
            let Some(metadata) = *metadata else {
                continue;
            };
            let stable = previous.get(path) == Some(&Some(metadata));
            let mut cached = false;
            match self.shared_folders_hashes.get(path).cloned() {
                Some(entry) if entry.len == metadata.1 && entry.modified == Some(metadata.0) => {
                    cached = true;
                    scan_exact += 1;
                }
                Some(entry)
                    if entry.len == metadata.1
                        && shared_mtime_within_startup_grace(
                            metadata.0,
                            self.shared_folders_started_at,
                            self.bt_restore_started_at.is_some(),
                            self.shared_folders_restore_grace_until,
                        ) =>
                {
                    self.shared_folders_hashes.insert(
                        path.clone(),
                        SharedFolderHashEntry {
                            modified: Some(metadata.0),
                            ..entry
                        },
                    );
                    cached = true;
                    scan_grace += 1;
                }
                _ => {}
            }
            if stable || cached || metadata.1 <= SHARED_HASH_IMMEDIATE_MAX_BYTES {
                if metadata.1 > SHARED_HASH_IMMEDIATE_MAX_BYTES && !cached {
                    let hashable = fs::metadata(path)
                        .ok()
                        .is_some_and(|metadata| !is_incomplete_sparse_file(&metadata));
                    if stable
                        && hashable
                        && !self
                            .shared_folder_hash_jobs
                            .iter()
                            .any(|job| job.path == *path)
                    {
                        scan_miss += 1;
                        let (sender, receiver) = mpsc::channel();
                        let hash_path = path.clone();
                        let hash_len = metadata.1;
                        std::thread::spawn(move || {
                            let started = Instant::now();
                            let hashes = lphant_core::ed2k::hash_file_parts(&hash_path).ok();
                            let nanos = duration_nanos(started.elapsed());
                            let _ = sender.send(hashes.map(|hashes| SharedFolderHashOutcome {
                                file_hash: hashes.file_hash,
                                part_hashes: hashes.part_hashes,
                                bytes: hash_len,
                                nanos,
                            }));
                        });
                        self.shared_folder_hash_jobs.push(SharedFolderHashJob {
                            path: path.clone(),
                            modified: Some(metadata.0),
                            len: metadata.1,
                            receiver,
                        });
                    }
                    scan_deferred += 1;
                    deferred.push(path.clone());
                    continue;
                }
                if !cached && metadata.1 <= SHARED_HASH_IMMEDIATE_MAX_BYTES {
                    scan_miss += 1;
                }
                target.insert(path.clone(), metadata);
            } else {
                // Large files being written (e.g. an active BitTorrent
                // download) are hashed only once their size/mtime is stable
                // across two scans, in a separate job so other files in the
                // folder can still be shared meanwhile.
                scan_deferred += 1;
                deferred.push(path.clone());
            }
        }
        let decisions = SharedCacheDecisions {
            exact: scan_exact,
            grace: scan_grace,
            miss: scan_miss,
            deferred: scan_deferred,
        };
        self.shared_cache_runtime.record_scan(decisions);
        if !self.startup_shared_diag_frozen {
            decisions.add_to(&mut self.startup_diag);
        }
        if let Some(line) = self.shared_cache_log.observe(decisions) {
            eprintln!("{line}");
        }
        let folders = configured_shared_folders(&self.config);
        let cache = std::mem::take(&mut self.shared_folders_hashes);
        let (sender, receiver) = mpsc::channel();
        self.shared_folders_scan = Some(receiver);
        self.shared_folders_stamp = stamp;
        std::thread::spawn(move || {
            let result = scan_shared_folders(&folders, &target, cache, deferred);
            let _ = sender.send(result);
        });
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

    fn source_udp_targets(&self) -> Vec<SocketAddr> {
        let connected = self.ed2k.as_ref().and_then(|service| {
            let status = service.status();
            (status.connected).then_some(status.server).flatten()
        });
        self.servers
            .iter()
            .filter_map(|server| {
                let udp_port = server.port.checked_add(4)?;
                let ip = Ipv4Addr::from(server.ip.to_le_bytes());
                if self.ip_filter.contains(IpAddr::V4(ip)) {
                    return None;
                }
                let tcp = SocketAddr::V4(SocketAddrV4::new(ip, server.port));
                if connected == Some(tcp) {
                    return None;
                }
                Some(SocketAddr::V4(SocketAddrV4::new(ip, udp_port)))
            })
            .collect()
    }

    fn poll_global_source_queries(&mut self) {
        if self.global_source_queries.is_empty() {
            return;
        }
        let mut remaining = Vec::new();
        for (file_hash, receiver) in self.global_source_queries.drain(..) {
            match receiver.try_recv() {
                Ok((hash, sources)) => {
                    self.global_lookup_inflight.remove(&hash);
                    self.global_lookup_done.insert(hash, Instant::now());
                    if !sources.is_empty() {
                        self.global_source_cache.insert(hash, sources);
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
                    self.global_lookup_inflight.remove(&file_hash);
                    self.global_lookup_done.insert(file_hash, Instant::now());
                }
            }
        }
        self.global_source_queries = remaining;
    }

    fn global_lookup_due(&self, file_hash: &[u8; 16], now: Instant) -> bool {
        match self.global_lookup_done.get(file_hash) {
            Some(done) => now.saturating_duration_since(*done) >= GLOBAL_SOURCE_LOOKUP_TTL,
            None => true,
        }
    }

    fn start_global_source_lookup(&mut self, file_hash: [u8; 16]) -> bool {
        let targets = self.source_udp_targets();
        if targets.is_empty() {
            return false;
        }
        if self.global_lookup_inflight.contains(&file_hash) {
            return true;
        }
        if !self.global_lookup_done.contains_key(&file_hash) {
            self.global_source_scheduler.note_new(file_hash);
        }
        let now = Instant::now();
        let targets = self
            .global_source_scheduler
            .select_targets(now, &targets, file_hash);
        if targets.is_empty() {
            return false;
        }
        self.global_lookup_inflight.insert(file_hash);
        let (sender, receiver) = mpsc::channel();
        self.global_source_queries.push((file_hash, receiver));
        std::thread::spawn(move || {
            let sources = global_sources_udp(&targets, &file_hash, Duration::from_secs(2));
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
            let mut initial = self
                .kad_source_cache
                .get(&file_hash)
                .cloned()
                .unwrap_or_default();
            if let Some(extra) = self.global_source_cache.get(&file_hash) {
                initial.extend(extra.iter().copied());
            }
            let has_cached_sources = !initial.is_empty();
            if !has_cached_sources
                && self.global_lookup_due(&file_hash, now)
                && self.start_global_source_lookup(file_hash)
            {
                continue;
            }
            if self.global_lookup_inflight.contains(&file_hash) {
                continue;
            }
            transfer_started = true;
            match self.start_transfer_with_sources(&download, initial, attempts) {
                Ok(0) => self.note_sources_exhausted(file_hash),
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
        let bt_torrents = self.bt_snapshot();
        self.apply_rate_limits_from(&bt_torrents);
    }

    fn apply_rate_limits_from(&mut self, bt_torrents: &[BtTorrent]) {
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
        let (bt_download_active, bt_upload_active) = if self.bittorrent.is_some() {
            BtSession::transfer_activity_from(bt_torrents)
        } else {
            (false, false)
        };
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
        if self.rate.write_limiter.limit_bps() != self.rate.total_write_bps {
            self.rate.write_limiter.set_limit(self.rate.total_write_bps);
        }
        if (bt_download, bt_upload) != (self.rate.bt_download_bps, self.rate.bt_upload_bps) {
            if let Some(bittorrent) = self.bittorrent.clone() {
                bittorrent.set_rate_limits(bt_download, bt_upload);
            }
            self.rate.bt_download_bps = bt_download;
            self.rate.bt_upload_bps = bt_upload;
        }
    }

    fn refresh_rate_totals(&mut self) {
        if self.rate.refresh_totals(&self.config, local_clock_now()) {
            self.apply_rate_limits();
        }
    }

    fn sample_upload_speeds(&mut self) {
        let active = match &self.ed2k {
            Some(service) => service.uploads().1,
            None => self.uploads.active().to_vec(),
        };
        if active.is_empty() {
            self.upload_speeds.clear();
            return;
        }
        let now = Instant::now();
        let mut next = HashMap::with_capacity(active.len());
        for slot in active {
            let user_hash = slot.peer.user_hash;
            let granted = slot.granted;
            let sample = match self.upload_speeds.get(&user_hash).copied() {
                Some(previous) => {
                    let elapsed = now.duration_since(previous.at);
                    if elapsed >= Duration::from_millis(500) {
                        let per_sec = if granted >= previous.bytes {
                            ((granted - previous.bytes) as f64 / elapsed.as_secs_f64()).round()
                                as u64
                        } else {
                            0
                        };
                        SpeedSample {
                            bytes: granted,
                            at: now,
                            per_sec,
                        }
                    } else if granted >= previous.bytes {
                        previous
                    } else {
                        SpeedSample {
                            bytes: granted,
                            at: now,
                            per_sec: 0,
                        }
                    }
                }
                None => SpeedSample {
                    bytes: granted,
                    at: now,
                    per_sec: 0,
                },
            };
            next.insert(user_hash, sample);
        }
        self.upload_speeds = next;
    }

    fn upload_speed_for(&self, user_hash: &[u8; 16]) -> u64 {
        self.upload_speeds
            .get(user_hash)
            .filter(|sample| sample.at.elapsed() < Duration::from_secs(3))
            .map(|sample| sample.per_sec)
            .unwrap_or(0)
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

    /// Records why no peer could be started and schedules the next retry.
    /// Preserves a specific peer failure (e.g. connection timeout) while its
    /// source is still quarantined instead of replacing it with a generic
    /// "no sources yet", and waits at least until that quarantine expires.
    fn note_sources_exhausted(&mut self, file_hash: [u8; 16]) {
        let now = Instant::now();
        if self.kad.is_some()
            && self.kad_lookup_due(&file_hash, now)
            && !self.kad_lookup_inflight.contains(&file_hash)
        {
            self.start_kad_source_lookup(file_hash);
        }
        if self.global_lookup_due(&file_hash, now)
            && !self.global_lookup_inflight.contains(&file_hash)
        {
            self.start_global_source_lookup(file_hash);
        }
        let quarantine = self
            .ed2k
            .as_ref()
            .and_then(|service| service.next_source_retry(&file_hash));
        match quarantine {
            Some(wait) => {
                let existing = self.transfer_errors.get(&file_hash).map(String::as_str);
                if existing.is_none() || existing == Some("no sources yet") {
                    self.transfer_errors.insert(
                        file_hash,
                        format!(
                            "all known sources are temporarily quarantined (retrying in {}s)",
                            wait.as_secs().max(1)
                        ),
                    );
                }
            }
            None => {
                self.transfer_errors
                    .insert(file_hash, "no sources yet".to_string());
            }
        }
        let delay = quarantine.unwrap_or_default().max(Duration::from_secs(30));
        self.pending_transfers
            .insert(file_hash, Instant::now() + delay);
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
        self.check_disk_for(download, &path)?;
        let initial_sources = self.filter_allowed_sources(initial_sources);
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
        self.check_disk_for(download, &path)?;
        let initial_sources = self.filter_allowed_sources(initial_sources);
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
                    let mut learned_note = false;
                    if let Some(index) = self.downloads.find_by_hash(&file_hash) {
                        if let Some(existing) = self.downloads.get_mut(index) {
                            existing.gaps = download.gaps;
                            existing.chunk_hashes = download.chunk_hashes;
                            if existing.comment.is_empty() && !download.comment.is_empty() {
                                existing.comment = download.comment.clone();
                                learned_note = true;
                            }
                            if existing.rating == 0 && download.rating > 0 {
                                existing.rating = download.rating;
                                learned_note = true;
                            }
                            if complete {
                                existing.state = STATE_COMPLETE;
                            }
                        }
                    }
                    if learned_note {
                        self.remember_file_note(file_hash, &download.comment, download.rating);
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
                        let quarantine_wait = self
                            .ed2k
                            .as_ref()
                            .and_then(|service| service.next_source_retry(&file_hash))
                            .unwrap_or_default();
                        let delay = quarantine_wait.max(Duration::from_secs(10));
                        self.pending_transfers
                            .insert(file_hash, Instant::now() + delay);
                    }
                }
                TransferEvent::Cancelled { file_hash } => {
                    self.pending_transfers.remove(&file_hash);
                    if !self.hybrids.contains_key(&file_hash) {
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
        let port_forward = self
            .port_forward_status()
            .map(|status| format_port_forward_status(&status))
            .unwrap_or_default();
        let disk = self
            .disk_free_bytes
            .map(|free| format!("Disk free: {}\n", size_to_string(free)))
            .unwrap_or_default();
        let write_limit = self
            .rate
            .total_write_bps
            .map(|bps| format!("{} KB/s", format_oracle_decimal(bps as f32 / 1024.0)))
            .unwrap_or_else(|| "unlimited".to_string());
        let write = format!("Write limit: {write_limit}\n");
        let alt_speed = if self.config.get_bool("AltSpeedEnabled").unwrap_or(false) {
            format!(
                "Alt speeds: {} ({}–{}, {})\n",
                if self.rate.alt_active {
                    "active"
                } else {
                    "inactive"
                },
                self.config
                    .get_string("AltScheduleStart")
                    .unwrap_or("00:00"),
                self.config.get_string("AltScheduleEnd").unwrap_or("07:00"),
                self.config
                    .get_string("AltScheduleDays")
                    .unwrap_or("Mon,Tue,Wed,Thu,Fri,Sat,Sun")
            )
        } else {
            String::new()
        };
        let shared_offered = self
            .ed2k
            .as_ref()
            .map(Ed2kService::status)
            .filter(|status| status.connected && status.offered_files > 0)
            .map(|status| format!("Shared offered: {}\n", status.offered_files))
            .unwrap_or_default();
        let kad_published = if self.kad.is_some()
            && (!self.kad_shared_publisher.published_sources.is_empty()
                || !self.kad_shared_publisher.published_keywords.is_empty())
        {
            format!(
                "Kad shared: {} source(s), {} keyword(s)\n",
                self.kad_shared_publisher.published_sources.len(),
                self.kad_shared_publisher.published_keywords.len()
            )
        } else {
            String::new()
        };
        let reputation = self
            .ed2k
            .as_ref()
            .map(Ed2kService::reputation_stats)
            .filter(|stats| stats.corrupt_bytes > 0 || stats.banned_peers > 0)
            .map(|stats| {
                format!(
                    "Peer reputation: {} banned, {} corrupt bytes ({} tracked)\n",
                    stats.banned_peers, stats.corrupt_bytes, stats.tracked_peers
                )
            })
            .unwrap_or_default();
        let ip_filter = if self.config.get_bool("IPFilterEnabled").unwrap_or(false) {
            let stats = self.ip_filter.stats();
            let mut line = format!(
                "IP filter: {} entries from {} file(s), {} blocked ranges (v4 {}, v6 {})",
                stats.entries,
                stats.files,
                stats.blocked_ranges_v4 + stats.blocked_ranges_v6,
                stats.blocked_ranges_v4,
                stats.blocked_ranges_v6,
            );
            if let Some(error) = &self.ip_filter_error {
                line.push_str(&format!(" (error: {error})"));
            }
            format!("{line}\n")
        } else if let Some(error) = &self.ip_filter_error {
            format!("IP filter: disabled ({error})\n")
        } else {
            String::new()
        };
        let startup = format_startup_diag(&self.startup_diag);
        format!(
            "Connected to: {server} (Files: {} Users: 0)\n\
             HighID: {high_id}\n\
             {transfer_lines}\
             Connections:{active} (EDK: {active})(BT: 0)\n\
             {port_forward}{shared_offered}{kad_published}{reputation}{disk}{write}{alt_speed}{ip_filter}{startup}",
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

    /// Clears the combined-search and match pending flags once the
    /// foreground REPL drained the queued commands (preserving them if new
    /// commands arrived meanwhile).
    pub fn finish_web_commands(&self) {
        if let Some(state) = &self.web_state {
            let mut guard = state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard.pending_commands.is_empty() {
                guard.search_pending = false;
                guard.match_pending = false;
                guard.bt_probe_pending = false;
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
            KadAction::Notes(key) => {
                let Some(key) = NodeId::from_hex(&key) else {
                    return "kad notes: key must be 32 hex characters\n".to_string();
                };
                let Some(service) = &self.kad else {
                    return self.render_kad();
                };
                match service.lookup_notes(key, Duration::from_secs(5)) {
                    Ok(notes) if notes.is_empty() => {
                        format!("kad: no notes found for {}\n", key.hex())
                    }
                    Ok(notes) => {
                        let mut out = format!("kad: {} note(s) for {}\n", notes.len(), key.hex());
                        for note in notes {
                            let _ = writeln!(
                                out,
                                "  {} rating={}/5 comment={} source={}",
                                note.name,
                                note.rating,
                                note.comment,
                                hex(&note.source_id)
                            );
                        }
                        out
                    }
                    Err(error) => format!("kad notes: {error}\n"),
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

    fn render_bt_dht(&self) -> String {
        let Some(session) = &self.bittorrent else {
            return self.render_bt();
        };
        let mut out = String::new();
        match session.dht_stats() {
            Some(stats) => {
                let _ = writeln!(
                    out,
                    "bt dht: enabled listen={} id={} ipv4_nodes={} ipv6_nodes={} outstanding={}",
                    stats.listen_addr,
                    stats.id,
                    stats.ipv4_nodes,
                    stats.ipv6_nodes,
                    stats.outstanding_requests
                );
            }
            None => out.push_str("bt dht: disabled\n"),
        }
        let _ = writeln!(
            out,
            "bt trackers: {}",
            if session.trackers_enabled() {
                "enabled"
            } else {
                "disabled"
            }
        );
        out
    }

    fn render_bt_trackers(&self, id: usize) -> String {
        let Some(session) = &self.bittorrent else {
            return self.render_bt();
        };
        let trackers = match session.trackers(id) {
            Ok(trackers) => trackers,
            Err(error) => return format!("bt trackers: {error}\n"),
        };
        if trackers.is_empty() {
            return format!("bt trackers: no trackers configured for torrent {id}\n");
        }
        let name = session
            .get(id)
            .and_then(|torrent| torrent.name)
            .unwrap_or_else(|| format!("torrent {id}"));
        let cache = self.bt_tracker_probes.get(&id);
        let mut out = format!(
            "bt trackers: {} tracker(s) for torrent {id} {name}\n",
            trackers.len()
        );
        for url in trackers {
            if let Some(probe) =
                cache.and_then(|cache| cache.probes.iter().find(|probe| probe.url == url))
            {
                out.push_str(&format_tracker_probe_line(probe));
            } else {
                let _ = writeln!(out, "  {url}: configured (not probed)");
            }
        }
        out
    }

    fn probe_bt_trackers(&mut self, id: usize) -> String {
        let Some(session) = self.bittorrent.clone() else {
            return self.render_bt();
        };
        match session.probe_trackers(id, BT_PROBE_TIMEOUT) {
            Ok(probes) => {
                self.bt_tracker_probes.insert(
                    id,
                    BtProbeCache {
                        checked_at: Instant::now(),
                        probes: probes.clone(),
                    },
                );
                if probes.is_empty() {
                    return format!("bt probe: no trackers configured for torrent {id}\n");
                }
                let mut out = format!("bt probe: {} tracker(s) for torrent {id}\n", probes.len());
                for probe in &probes {
                    out.push_str(&format_tracker_probe_line(probe));
                }
                out
            }
            Err(error) => format!("bt probe: {error}\n"),
        }
    }

    fn bt_tracker_rows(&self, bt_torrents: &[BtTorrent]) -> Vec<BtTrackerRow> {
        let Some(session) = &self.bittorrent else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for torrent in bt_torrents {
            let name = torrent
                .name
                .clone()
                .unwrap_or_else(|| torrent.info_hash.clone());
            let configured = session.trackers(torrent.id).unwrap_or_default();
            let cache = self.bt_tracker_probes.get(&torrent.id);
            for url in configured {
                let probe =
                    cache.and_then(|cache| cache.probes.iter().find(|probe| probe.url == url));
                let checked_secs_ago =
                    probe.and_then(|_| cache.map(|cache| cache.checked_at.elapsed().as_secs()));
                let (status, error, latency_ms, interval_secs, seeders, leechers, peers) =
                    match probe {
                        Some(probe) if probe.ok => (
                            "ok".to_string(),
                            None,
                            Some(probe.latency_ms),
                            probe.interval_secs,
                            probe.seeders,
                            probe.leechers,
                            probe.peers,
                        ),
                        Some(probe) => (
                            "error".to_string(),
                            probe.error.clone(),
                            Some(probe.latency_ms),
                            None,
                            None,
                            None,
                            None,
                        ),
                        None => ("configured".to_string(), None, None, None, None, None, None),
                    };
                rows.push(BtTrackerRow {
                    torrent_id: torrent.id,
                    torrent_name: name.clone(),
                    url,
                    status,
                    error,
                    latency_ms,
                    interval_secs,
                    seeders,
                    leechers,
                    peers,
                    checked_secs_ago,
                });
            }
        }
        rows.sort_by(|left, right| {
            left.torrent_id
                .cmp(&right.torrent_id)
                .then(left.url.cmp(&right.url))
        });
        rows
    }

    fn bt_state_path(&self) -> Option<PathBuf> {
        if let Some(config_path) = &self.config_path {
            return config_path.parent().map(|dir| dir.join("bittorrent.state"));
        }
        self.download_dir
            .as_ref()
            .map(|dir| dir.join(".lphant-bittorrent.state"))
    }

    fn shared_hashes_path(&self) -> Option<PathBuf> {
        if let Some(config_path) = &self.config_path {
            return config_path
                .parent()
                .map(|dir| dir.join("shared_hashes.state"));
        }
        self.download_dir
            .as_ref()
            .map(|dir| dir.join(".lphant-shared-hashes.state"))
    }

    fn load_shared_hash_cache(&self) -> SharedFolderHashCache {
        let Some(path) = self.shared_hashes_path() else {
            return HashMap::new();
        };
        let Ok(metadata) = fs::metadata(&path) else {
            return HashMap::new();
        };
        if metadata.len() > SHARED_HASH_STATE_MAX_BYTES {
            return HashMap::new();
        }
        let Ok(bytes) = fs::read(&path) else {
            return HashMap::new();
        };
        decode_shared_hash_cache(&bytes).unwrap_or_default()
    }

    fn persist_shared_hash_cache(&self) -> Result<(), String> {
        let Some(path) = self.shared_hashes_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("create {}: {error}", parent.display()))?;
            }
        }
        let bytes = encode_shared_hash_cache(&self.shared_folders_hashes);
        let tmp = path.with_extension("state.tmp");
        fs::write(&tmp, &bytes).map_err(|error| format!("write {}: {error}", tmp.display()))?;
        fs::rename(&tmp, &path)
            .map_err(|error| format!("rename {} -> {}: {error}", tmp.display(), path.display()))
    }

    fn bt_persistence_dir(&self, download_dir: &Path) -> PathBuf {
        if let Some(config_path) = &self.config_path {
            if let Some(parent) = config_path.parent() {
                if !parent.as_os_str().is_empty() {
                    return parent.join("bittorrent");
                }
            }
        }
        download_dir.join(".lphant-bittorrent")
    }

    /// One-time migration from the old `bittorrent.state` list to librqbit's
    /// session persistence (which also stores piece bitfields for fastresume).
    fn migrate_legacy_bittorrent_state(&mut self, session: &Arc<BtSession>) {
        let Some(path) = self.bt_state_path() else {
            return;
        };
        let Ok(bytes) = fs::read(&path) else {
            return;
        };
        let Some(sources) = decode_bittorrent_sources(&bytes) else {
            eprintln!("bt migrate: ignoring malformed {}", path.display());
            return;
        };
        if !session.list().is_empty() {
            let _ = fs::remove_file(&path);
            return;
        }
        for source in sources {
            let result = match &source {
                BtSource::Url(url) => session.add_url(url),
                BtSource::File(bytes) => session.add_torrent_file(bytes.clone()),
            };
            if let Err(error) = result {
                eprintln!("bt migrate: {error}");
            }
        }
        let _ = fs::remove_file(&path);
    }

    pub fn handle_bt(&mut self, action: BtAction) -> String {
        match action {
            BtAction::List => self.render_bt(),
            BtAction::Dht => self.render_bt_dht(),
            BtAction::Trackers(id) => self.render_bt_trackers(id),
            BtAction::Probe(id) => self.probe_bt_trackers(id),
            BtAction::Add(target) => {
                let Some(session) = self.bittorrent.clone() else {
                    return self.render_bt();
                };
                let is_url = target.starts_with("magnet:")
                    || target.starts_with("http://")
                    || target.starts_with("https://");
                let source = if is_url {
                    BtSource::Url(target.clone())
                } else {
                    match std::fs::read(&target) {
                        Ok(bytes) => BtSource::File(bytes),
                        Err(error) => {
                            return format!("bt add: cannot read {target}: {error}\n");
                        }
                    }
                };
                let autostart = self.config.get_bool("BTAutostartTorrents").unwrap_or(true);
                let result = match &source {
                    BtSource::Url(url) if autostart => session.add_url(url),
                    BtSource::Url(url) => session.add_url_paused(url),
                    BtSource::File(bytes) if !autostart => {
                        session.add_torrent_file_paused(bytes.clone())
                    }
                    BtSource::File(bytes) => session.add_torrent_file(bytes.clone()),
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
            BtAction::Remove { id, delete_files } => {
                let Some(session) = self.bittorrent.clone() else {
                    return self.render_bt();
                };
                match session.remove(id, delete_files) {
                    Ok(()) => {
                        self.bt_attachments.remove(&id);
                        self.bt_tracker_probes.remove(&id);
                        self.auto_matches.remove(&id);
                        self.pending_hybrid_attachments
                            .retain(|(pending, _)| *pending != id);
                        if let Some(hash) = self.bt_hybrids.remove(&id) {
                            if let Some(entry) = self.hybrids.get_mut(&hash) {
                                if let Some(worker) = &entry.worker {
                                    worker.cancel();
                                }
                                entry.worker = None;
                            }
                        }
                        if delete_files {
                            if let Some(service) = &self.ed2k {
                                prune_missing_shared_files(service);
                            }
                        }
                        format!("bt: removed {id}\n")
                    }
                    Err(error) => format!("bt remove: {error}\n"),
                }
            }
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
            let rating = item
                .rating()
                .filter(|rating| *rating > 0)
                .map(|rating| format!(" rating={rating}/5"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{index:>4}: {} ({} bytes) sources={}{rating}",
                item.name().unwrap_or("(unnamed)"),
                item.size64().unwrap_or(0),
                item.sources().unwrap_or(0),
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

/// Filters eDonkey and Kad search results down to exact-size candidates for
/// one single-file torrent, deduplicating by MD4 and keeping only High/Medium
/// normalized-name matches.
fn bt_info_matches_shared_file(info: &TorrentInfo, name: &str, size: u64) -> bool {
    if info.files.is_empty() {
        return info.single_file
            && info.total_length == size
            && match_confidence(name, size, &info.name, info.total_length).is_some();
    }
    info.files.iter().any(|file| {
        if file.length != size {
            return false;
        }
        let basename = file
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(file.path.as_str());
        match_confidence(name, size, basename, file.length).is_some()
    })
}

fn update_bt_uploaded_entry(entry: &mut BtUploadedTotal, raw: u64) -> bool {
    if raw == entry.last_raw {
        return false;
    }
    let delta = if raw >= entry.last_raw {
        raw - entry.last_raw
    } else {
        // librqbit counters can restart from zero after a service restart.
        raw
    };
    entry.cumulative = entry.cumulative.saturating_add(delta);
    entry.last_raw = raw;
    true
}

fn load_bt_uploaded_stats(path: &Path) -> HashMap<String, BtUploadedTotal> {
    let Ok(text) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut totals = HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(info_hash), Some(cumulative), Some(last_raw)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(cumulative), Ok(last_raw)) = (cumulative.parse::<u64>(), last_raw.parse::<u64>())
        else {
            continue;
        };
        totals.insert(
            info_hash.to_string(),
            BtUploadedTotal {
                cumulative,
                last_raw,
            },
        );
    }
    totals
}

fn save_bt_uploaded_stats(
    path: &Path,
    totals: &HashMap<String, BtUploadedTotal>,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut lines: Vec<String> = totals
        .iter()
        .map(|(info_hash, entry)| format!("{info_hash} {} {}", entry.cumulative, entry.last_raw))
        .collect();
    lines.sort();
    let mut body = lines.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    let tmp = path.with_extension("stats.tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)
}

fn match_row(index: usize, candidate: &MatchCandidate) -> MatchRow {
    MatchRow {
        index,
        source: candidate.source.clone(),
        name: candidate.name.clone(),
        size: candidate.size,
        confidence: candidate.confidence.label().to_string(),
        hash: candidate.hash.clone(),
        torrent_id: candidate.torrent_id,
        ed2k_link: candidate.ed2k_link.clone(),
        attachable: candidate.attachable,
        note: candidate.note.clone(),
    }
}

fn merge_auto_match_candidates(existing: &mut Vec<MatchCandidate>, incoming: Vec<MatchCandidate>) {
    for candidate in incoming {
        if let Some(slot) = existing
            .iter_mut()
            .find(|current| current.hash == candidate.hash)
        {
            if candidate.confidence > slot.confidence {
                *slot = candidate;
            }
        } else {
            existing.push(candidate);
        }
    }
    existing.sort_by(|left, right| {
        right
            .confidence
            .cmp(&left.confidence)
            .then(left.source.cmp(&right.source))
            .then(left.name.cmp(&right.name))
            .then(left.size.cmp(&right.size))
    });
    existing.truncate(50);
}

fn combine_auto_ed2k_results(
    local: io::Result<Vec<SearchResultItem>>,
    global: Vec<SearchResultItem>,
) -> Result<Vec<SearchResultItem>, String> {
    let mut results = Vec::new();
    let local_error = match local {
        Ok(local) => {
            merge_search_results(&mut results, local);
            None
        }
        Err(error) => Some(error.to_string()),
    };
    merge_search_results(&mut results, global);
    if results.is_empty() {
        if let Some(error) = local_error {
            return Err(error);
        }
    }
    Ok(results)
}

fn candidates_for_torrent(
    torrent_id: usize,
    torrent: &TorrentInfo,
    ed2k_results: &[SearchResultItem],
    kad_results: &[KadKeyword],
) -> Vec<MatchCandidate> {
    let mut candidates = Vec::new();
    let mut seen_hashes = HashSet::new();
    for item in ed2k_results {
        let Some(name) = item.name() else {
            continue;
        };
        let Some(size) = item.size64() else {
            continue;
        };
        let Some(confidence) = match_confidence(&torrent.name, torrent.total_length, name, size)
        else {
            continue;
        };
        let hash = hex(&item.hash);
        if !seen_hashes.insert(hash.clone()) {
            continue;
        }
        candidates.push(MatchCandidate {
            source: "eDonkey".to_string(),
            name: name.to_string(),
            size,
            confidence,
            hash,
            torrent_id: Some(torrent_id),
            torrent_file: None,
            ed2k_link: Some(format_ed2k_link(name, size, &item.hash)),
            attachable: true,
            note: None,
        });
    }
    for keyword in kad_results {
        let Some(confidence) = match_confidence(
            &torrent.name,
            torrent.total_length,
            &keyword.name,
            keyword.size,
        ) else {
            continue;
        };
        let hash = hex(&keyword.file_hash);
        if !seen_hashes.insert(hash.clone()) {
            continue;
        }
        candidates.push(MatchCandidate {
            source: "Kad".to_string(),
            name: keyword.name.clone(),
            size: keyword.size,
            confidence,
            hash,
            torrent_id: Some(torrent_id),
            torrent_file: None,
            ed2k_link: Some(format_ed2k_link(
                &keyword.name,
                keyword.size,
                &keyword.file_hash,
            )),
            attachable: true,
            note: None,
        });
    }
    candidates.sort_by(|left, right| {
        right
            .confidence
            .cmp(&left.confidence)
            .then(left.name.cmp(&right.name))
            .then(left.size.cmp(&right.size))
    });
    candidates.truncate(50);
    candidates
}

fn kad_keyword_key(query: &str) -> String {
    hex(&kad_keyword_node_id(query).0)
}

fn hybrid_peer_id(file_hash: &[u8; 16]) -> [u8; 20] {
    let mut id = *b"-LP0001-HYBRID000001";
    id[8..20].copy_from_slice(&file_hash[..12]);
    id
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

fn prune_missing_shared_files(service: &Ed2kService) {
    for file in service.shared_files() {
        if !file.path.exists() {
            service.unshare_file(&file.file_hash);
        }
    }
}

fn canonical_shared_path(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn configured_shared_folders(config: &Config) -> Vec<PathBuf> {
    config
        .get_string_array("SharedFolders")
        .map(|folders| {
            folders
                .iter()
                .map(|folder| folder.trim())
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Files up to this size are hashed on the first background scan; larger
/// files wait until their size/mtime is stable across two scans so active
/// downloads (for example a huge BitTorrent file in `SharedFolders`) are
/// never hashed repeatedly while still growing.
const SHARED_HASH_IMMEDIATE_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Preallocated/incomplete files (for example a sparse BitTorrent file still
/// missing most blocks) are deferred instead of hashing hundreds of GB of
/// zero holes. They are picked up once their allocated blocks approach the
/// logical size and metadata is stable.
/// Some BitTorrent clients touch an already-complete shared file when the
/// service restarts (`truncate` to the same length updates mtime). Accept an
/// existing cached hash for the same path+size when the mtime sits in a small
/// window around session startup, during a BitTorrent restore (which can take
/// minutes for a full recheck of a huge file), or shortly after it settles,
/// updating the cached mtime so multi-GB torrents are not rehashed on every
/// restart. Actual size changes or later edits still invalidate the cache.
const SHARED_RESTORE_TOUCH_BEFORE: Duration = Duration::from_secs(30);
const SHARED_RESTORE_TOUCH_AFTER: Duration = Duration::from_secs(120);
const SHARED_RESTORE_MAX_TOUCH_WINDOW: Duration = Duration::from_secs(6 * 60 * 60);

fn shared_mtime_within_startup_grace(
    modified: SystemTime,
    started: SystemTime,
    bt_restore_active: bool,
    restore_grace_until: Option<SystemTime>,
) -> bool {
    match modified.duration_since(started) {
        Ok(after) => {
            after <= SHARED_RESTORE_TOUCH_AFTER
                || (bt_restore_active && after <= SHARED_RESTORE_MAX_TOUCH_WINDOW)
                || restore_grace_until.is_some_and(|until| modified <= until)
        }
        Err(_) => started
            .duration_since(modified)
            .is_ok_and(|before| before <= SHARED_RESTORE_TOUCH_BEFORE),
    }
}

fn is_incomplete_sparse_file(metadata: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let allocated = metadata.blocks().saturating_mul(512);
        metadata.len() > 0 && allocated < metadata.len().saturating_mul(9) / 10
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        false
    }
}

fn duration_nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

fn format_duration_nanos(nanos: u64) -> String {
    if nanos >= 1_000_000_000 {
        format!("{:.2} s", nanos as f64 / 1_000_000_000.0)
    } else if nanos >= 1_000_000 {
        format!("{:.1} ms", nanos as f64 / 1_000_000.0)
    } else if nanos >= 1_000 {
        format!("{:.1} us", nanos as f64 / 1_000.0)
    } else {
        format!("{nanos} ns")
    }
}

fn bt_state_summary(torrents: &[BtTorrent]) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for torrent in torrents {
        *counts.entry(torrent.state.as_str()).or_default() += 1;
    }
    if counts.is_empty() {
        return "none".to_string();
    }
    counts
        .iter()
        .map(|(state, count)| format!("{state}={count}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn format_startup_diag(diag: &StartupDiagnostics) -> String {
    let bt_state = if diag.bt_restore_state.is_empty() {
        "none"
    } else {
        &diag.bt_restore_state
    };
    format!(
        "Startup diag: shared cache exact={} grace={} miss={} deferred={}; hashed {} in {}; bt restore {} ({} torrent(s), state {}, settled {})\n",
        diag.shared_cache_exact,
        diag.shared_cache_grace,
        diag.shared_cache_miss,
        diag.shared_cache_deferred,
        diag.shared_hash_bytes,
        format_duration_nanos(diag.shared_hash_nanos),
        format_duration_nanos(diag.bt_restore_nanos),
        diag.bt_restore_torrents,
        bt_state,
        format_duration_nanos(diag.bt_restore_settled_nanos),
    )
}

fn scan_shared_folders(
    folders: &[PathBuf],
    target: &HashMap<PathBuf, (SystemTime, u64)>,
    cache: SharedFolderHashCache,
    mut deferred: Vec<PathBuf>,
) -> SharedFolderScanResult {
    let mut files_out = Vec::new();
    let mut hashes_out = HashMap::new();
    let mut hashed_bytes = 0u64;
    let mut hash_nanos = 0u64;
    let remember_cached = |path: &PathBuf,
                           modified: Option<SystemTime>,
                           len: u64,
                           hashes_out: &mut SharedFolderHashCache| {
        if let Some(entry) = cache.get(path) {
            if entry.modified == modified && entry.len == len {
                hashes_out.insert(path.clone(), entry.clone());
            }
        }
    };
    for folder in folders {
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
            let Some(name) = path
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_string)
            else {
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
            let len = metadata.len();
            if len == 0 {
                continue;
            }
            let modified_opt = metadata.modified().ok();
            if len > SHARED_HASH_IMMEDIATE_MAX_BYTES && is_incomplete_sparse_file(&metadata) {
                remember_cached(&path, modified_opt, len, &mut hashes_out);
                deferred.push(path);
                continue;
            }
            let Some(modified) = modified_opt else {
                remember_cached(&path, None, len, &mut hashes_out);
                deferred.push(path);
                continue;
            };
            let Some(expected) = target.get(&path) else {
                remember_cached(&path, Some(modified), len, &mut hashes_out);
                deferred.push(path);
                continue;
            };
            if *expected != (modified, len) {
                remember_cached(&path, Some(modified), len, &mut hashes_out);
                deferred.push(path);
                continue;
            }
            let (hash, part_hashes) = match cache.get(&path) {
                Some(entry) if entry.modified == Some(modified) && entry.len == len => {
                    (entry.hash, entry.part_hashes.clone())
                }
                _ => {
                    let started = Instant::now();
                    let result = lphant_core::ed2k::hash_file_parts(&path);
                    let elapsed = started.elapsed();
                    match result {
                        Ok(hashes) => {
                            hashed_bytes = hashed_bytes.saturating_add(len);
                            hash_nanos = hash_nanos.saturating_add(duration_nanos(elapsed));
                            (hashes.file_hash, hashes.part_hashes)
                        }
                        Err(_) => {
                            deferred.push(path);
                            continue;
                        }
                    }
                }
            };
            let Ok(after) = fs::metadata(&path) else {
                deferred.push(path);
                continue;
            };
            if after.len() != len || after.modified().ok() != Some(modified) {
                deferred.push(path);
                continue;
            }
            hashes_out.insert(
                path.clone(),
                SharedFolderHashEntry {
                    modified: Some(modified),
                    len,
                    hash,
                    part_hashes: part_hashes.clone(),
                },
            );
            files_out.push(SharedFolderFile {
                path,
                name,
                size: len,
                hash,
                part_hashes,
            });
        }
    }
    SharedFolderScanResult {
        files: files_out,
        hashes: hashes_out,
        deferred,
        hashed_bytes,
        hash_nanos,
    }
}

fn shared_folders_stamp(config: &Config) -> Vec<(PathBuf, Option<(SystemTime, u64)>)> {
    let mut stamp = Vec::new();
    for folder in configured_shared_folders(config) {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for path in files {
            let metadata = fs::metadata(&path).ok();
            let modified = metadata
                .as_ref()
                .and_then(|metadata| metadata.modified().ok());
            let len = metadata.map_or(0, |metadata| metadata.len());
            stamp.push((path, modified.map(|modified| (modified, len))));
        }
    }
    stamp
}

/// Reconciles the running eDonkey service with the configured
/// `SharedFolders`: shares new files, follows moved/renamed files, drops
/// files whose folder was removed (unless they are completed downloads)
/// and preserves the upload priority of files that remain shared.
fn sync_shared_folders(
    service: &Ed2kService,
    config: &Config,
    completed_paths: &HashMap<[u8; 16], PathBuf>,
    downloads: &DownloadQueue,
    file_notes: &HashMap<[u8; 16], FileNote>,
    desired: &[SharedFolderFile],
    deferred: &[PathBuf],
) {
    let folders = configured_shared_folders(config);
    let canonical_roots: Vec<PathBuf> = folders
        .iter()
        .map(|folder| canonical_shared_path(folder))
        .collect();
    let completed_canonical: HashSet<PathBuf> = completed_paths
        .values()
        .map(|path| canonical_shared_path(path))
        .collect();
    let deferred_canonical: HashSet<PathBuf> = deferred
        .iter()
        .map(|path| canonical_shared_path(path))
        .collect();
    let desired_by_path: HashMap<PathBuf, [u8; 16]> = desired
        .iter()
        .map(|file| (canonical_shared_path(&file.path), file.hash))
        .collect();
    let existing = service.shared_files();
    let existing_by_hash: HashMap<[u8; 16], (PathBuf, u8)> = existing
        .iter()
        .map(|file| (file.file_hash, (file.path.clone(), file.priority)))
        .collect();

    for shared in &existing {
        if !shared.path.exists() {
            service.unshare_file(&shared.file_hash);
            continue;
        }
        let canonical = canonical_shared_path(&shared.path);
        if completed_canonical.contains(&canonical) || deferred_canonical.contains(&canonical) {
            continue;
        }
        let in_configured_folder = canonical_roots
            .iter()
            .any(|root| canonical.starts_with(root));
        let still_desired = desired_by_path.get(&canonical) == Some(&shared.file_hash);
        if !in_configured_folder || !still_desired {
            service.unshare_file(&shared.file_hash);
        }
    }

    for file in desired.iter().cloned() {
        let SharedFolderFile {
            path,
            name,
            size,
            hash,
            part_hashes,
        } = file;
        let canonical = canonical_shared_path(&path);
        if let Some((old_path, priority)) = existing_by_hash.get(&hash) {
            let old_canonical = canonical_shared_path(old_path);
            if old_canonical == canonical || completed_canonical.contains(&old_canonical) {
                continue;
            }
            let _ = service.share_file_with_hashes(hash, name, size, path, *priority, part_hashes);
        } else {
            let _ = service.share_file_with_hashes(
                hash,
                name,
                size,
                path,
                lphant_ed2k::download::PRIORITY_NORMAL,
                part_hashes,
            );
        }
        let download = downloads
            .find_by_hash(&hash)
            .and_then(|index| downloads.get(index));
        if let Some(download) =
            download.filter(|download| !download.comment.is_empty() || download.rating > 0)
        {
            service.set_shared_note(&hash, &download.comment, download.rating);
        } else if let Some(note) = file_notes.get(&hash) {
            service.set_shared_note(&hash, &note.comment, note.rating);
        }
    }
}

fn copy_to_shared(source: &Path, incoming: &Path) -> Result<(), String> {
    fs::create_dir_all(incoming)
        .map_err(|error| format!("create {}: {error}", incoming.display()))?;
    if source.is_file() {
        let Some(name) = source.file_name() else {
            return Err("source has no file name".to_string());
        };
        let destination = incoming.join(name);
        if destination.exists() {
            return Ok(());
        }
        fs::copy(source, &destination)
            .map(|_| ())
            .map_err(|error| format!("copy to {}: {error}", destination.display()))?;
        return Ok(());
    }
    if source.is_dir() {
        let Some(name) = source.file_name() else {
            return Err("source has no directory name".to_string());
        };
        let destination = incoming.join(name);
        fs::create_dir_all(&destination)
            .map_err(|error| format!("create {}: {error}", destination.display()))?;
        let entries =
            fs::read_dir(source).map_err(|error| format!("read {}: {error}", source.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("read {}: {error}", source.display()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|error| format!("stat {}: {error}", path.display()))?;
            if file_type.is_dir() {
                copy_to_shared(&path, &destination)?;
            } else if file_type.is_file() {
                let child_dest = destination.join(entry.file_name());
                if !child_dest.exists() {
                    fs::copy(&path, &child_dest)
                        .map_err(|error| format!("copy to {}: {error}", child_dest.display()))?;
                }
            }
        }
        return Ok(());
    }
    Err("source is neither a file nor a directory".to_string())
}

const FILE_NOTES_MAGIC: &[u8] = b"LPHNOTE1\n";
const FILE_NOTES_MAX_BYTES: usize = 8 * 1024 * 1024;
const FILE_NOTES_MAX_COMMENT_BYTES: usize = 64 * 1024;

fn encode_file_notes(notes: &HashMap<[u8; 16], FileNote>) -> Vec<u8> {
    let mut entries: Vec<_> = notes.iter().collect();
    entries.sort_by_key(|(hash, _)| **hash);
    let mut bytes = FILE_NOTES_MAGIC.to_vec();
    bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (hash, note) in entries {
        bytes.extend_from_slice(hash);
        let comment = note.comment.as_bytes();
        let len = comment.len().min(FILE_NOTES_MAX_COMMENT_BYTES);
        bytes.extend_from_slice(&(len as u32).to_le_bytes());
        bytes.extend_from_slice(&comment[..len]);
        bytes.push(note.rating.min(5));
    }
    bytes
}

fn decode_file_notes(bytes: &[u8]) -> Option<HashMap<[u8; 16], FileNote>> {
    if bytes.len() > FILE_NOTES_MAX_BYTES || !bytes.starts_with(FILE_NOTES_MAGIC) {
        return None;
    }
    let mut pos = FILE_NOTES_MAGIC.len();
    let count = u32::from_le_bytes(bytes.get(pos..pos + 4)?.try_into().ok()?) as usize;
    pos += 4;
    if count > bytes.len() / 21 {
        return None;
    }
    let mut notes = HashMap::with_capacity(count);
    for _ in 0..count {
        let hash: [u8; 16] = bytes.get(pos..pos + 16)?.try_into().ok()?;
        pos += 16;
        let len = u32::from_le_bytes(bytes.get(pos..pos + 4)?.try_into().ok()?) as usize;
        pos += 4;
        if len > FILE_NOTES_MAX_COMMENT_BYTES {
            return None;
        }
        let comment = String::from_utf8_lossy(bytes.get(pos..pos + len)?).into_owned();
        pos += len;
        let rating = *bytes.get(pos)?;
        pos += 1;
        notes.insert(
            hash,
            FileNote {
                comment,
                rating: rating.min(5),
            },
        );
    }
    (pos == bytes.len()).then_some(notes)
}

const SHARED_HASH_MAGIC: &[u8] = b"LPHFSH2\n";
const SHARED_HASH_MAGIC_V1: &[u8] = b"LPHFSH1\n";
const SHARED_HASH_STATE_MAX_BYTES: u64 = 16 * 1024 * 1024;
const SHARED_HASH_MAX_PATH_BYTES: usize = 4096;

fn encode_shared_hash_cache(cache: &SharedFolderHashCache) -> Vec<u8> {
    let mut entries: Vec<(&PathBuf, &SharedFolderHashEntry)> = cache.iter().collect();
    entries.sort_by(|left, right| left.0.cmp(right.0));
    let mut bytes = Vec::new();
    bytes.extend_from_slice(SHARED_HASH_MAGIC);
    for (path, entry) in entries {
        let path_bytes = path.to_string_lossy();
        bytes.extend_from_slice(&(path_bytes.len() as u64).to_be_bytes());
        bytes.extend_from_slice(path_bytes.as_bytes());
        match entry.modified {
            Some(time) => {
                let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
                bytes.push(1);
                bytes.extend_from_slice(&duration.as_secs().to_be_bytes());
                bytes.extend_from_slice(&duration.subsec_nanos().to_be_bytes());
            }
            None => {
                bytes.push(0);
                bytes.extend_from_slice(&0u64.to_be_bytes());
                bytes.extend_from_slice(&0u32.to_be_bytes());
            }
        }
        bytes.extend_from_slice(&entry.len.to_be_bytes());
        bytes.extend_from_slice(&entry.hash);
        bytes.extend_from_slice(&(entry.part_hashes.len() as u32).to_be_bytes());
        for part_hash in &entry.part_hashes {
            bytes.extend_from_slice(part_hash);
        }
    }
    bytes
}

fn decode_shared_hash_cache(bytes: &[u8]) -> Option<SharedFolderHashCache> {
    let (version, magic_len) = if bytes.starts_with(SHARED_HASH_MAGIC) {
        (2u8, SHARED_HASH_MAGIC.len())
    } else if bytes.starts_with(SHARED_HASH_MAGIC_V1) {
        (1u8, SHARED_HASH_MAGIC_V1.len())
    } else {
        return None;
    };
    let mut offset = magic_len;
    let mut cache = HashMap::new();
    while offset < bytes.len() {
        let path_len_bytes: [u8; 8] = bytes.get(offset..offset + 8)?.try_into().ok()?;
        offset += 8;
        let path_len = usize::try_from(u64::from_be_bytes(path_len_bytes)).ok()?;
        if path_len == 0 || path_len > SHARED_HASH_MAX_PATH_BYTES {
            return None;
        }
        let path_bytes = bytes.get(offset..offset + path_len)?;
        offset += path_len;
        let path = PathBuf::from(std::str::from_utf8(path_bytes).ok()?);
        let flag = *bytes.get(offset)?;
        offset += 1;
        let secs: [u8; 8] = bytes.get(offset..offset + 8)?.try_into().ok()?;
        offset += 8;
        let nanos: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
        offset += 4;
        let modified = match flag {
            0 => None,
            1 => {
                let nanos = u32::from_be_bytes(nanos);
                if nanos >= 1_000_000_000 {
                    return None;
                }
                Some(UNIX_EPOCH.checked_add(Duration::new(u64::from_be_bytes(secs), nanos))?)
            }
            _ => return None,
        };
        let len_bytes: [u8; 8] = bytes.get(offset..offset + 8)?.try_into().ok()?;
        offset += 8;
        let len = u64::from_be_bytes(len_bytes);
        let hash: [u8; 16] = bytes.get(offset..offset + 16)?.try_into().ok()?;
        offset += 16;
        let mut part_hashes = Vec::new();
        if version >= 2 {
            let count_bytes: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
            offset += 4;
            let count = u32::from_be_bytes(count_bytes) as usize;
            let expected = if len == 0 {
                0
            } else {
                len.div_ceil(lphant_core::ed2k::PART_SIZE) as usize
            };
            if count != 0 && count != expected {
                return None;
            }
            if count > u16::MAX as usize || count > (bytes.len() - offset) / 16 {
                return None;
            }
            part_hashes.reserve(count);
            for _ in 0..count {
                let part: [u8; 16] = bytes.get(offset..offset + 16)?.try_into().ok()?;
                offset += 16;
                part_hashes.push(part);
            }
        }
        cache.insert(
            path,
            SharedFolderHashEntry {
                modified,
                len,
                hash,
                part_hashes,
            },
        );
    }
    Some(cache)
}

fn decode_bittorrent_sources(bytes: &[u8]) -> Option<Vec<BtSource>> {
    if !bytes.starts_with(BT_STATE_MAGIC) {
        return None;
    }
    let mut offset = BT_STATE_MAGIC.len();
    let mut sources = Vec::new();
    while offset < bytes.len() {
        let kind = *bytes.get(offset)?;
        offset += 1;
        let len_bytes: [u8; 8] = bytes.get(offset..offset + 8)?.try_into().ok()?;
        offset += 8;
        let len = usize::try_from(u64::from_be_bytes(len_bytes)).ok()?;
        if len == 0 || len > BT_STATE_MAX_ENTRY_BYTES {
            return None;
        }
        let payload = bytes.get(offset..offset + len)?;
        offset += len;
        match kind {
            0 => {
                let url = std::str::from_utf8(payload).ok()?.to_string();
                if url.contains(['\r', '\n']) {
                    return None;
                }
                sources.push(BtSource::Url(url));
            }
            1 => sources.push(BtSource::File(payload.to_vec())),
            _ => return None,
        }
    }
    Some(sources)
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

fn remove_part_files(part_path: &Path) {
    let _ = fs::remove_file(part_path);
    for path in part_sidecar_paths(part_path) {
        let _ = fs::remove_file(path);
    }
}

fn part_has_valid_met(dir: &Path, stem: &str) -> bool {
    [".part.met", ".part.met.backup"].into_iter().any(|suffix| {
        let path = dir.join(format!("{stem}{suffix}"));
        let Ok(bytes) = fs::read(path) else {
            return false;
        };
        lphant_ed2k::PartFile::read(&mut std::io::Cursor::new(bytes)).is_ok()
    })
}

fn prune_orphan_parts(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut part_paths = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "part") {
            part_paths.push(path);
        }
    }
    for part_path in part_paths {
        let Some(stem) = part_path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if !part_has_valid_met(dir, stem) {
            remove_part_files(&part_path);
        }
    }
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
    target.bt_dht = snapshot.bt_dht;
    target.bt_trackers_enabled = snapshot.bt_trackers_enabled;
    target.bt_trackers = snapshot.bt_trackers;
    target.hybrid_listeners = snapshot.hybrid_listeners;
    target.ed2k_search_results = snapshot.ed2k_search_results;
    target.ed2k_search_error = snapshot.ed2k_search_error;
    target.kad_search_results = snapshot.kad_search_results;
    target.kad_search_error = snapshot.kad_search_error;
    target.match_query = snapshot.match_query;
    target.match_candidates = snapshot.match_candidates;
    target.match_error = snapshot.match_error;
    target.auto_matches = snapshot.auto_matches;
    target.port_forward = snapshot.port_forward;
    target.ip_filter = snapshot.ip_filter;
    target.disk_free_bytes = snapshot.disk_free_bytes;
    target.write_limit_bps = snapshot.write_limit_bps;
    target.write_bytes = snapshot.write_bytes;
    target.reputation = snapshot.reputation;
    target.startup_diag = snapshot.startup_diag;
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

fn format_tracker_probe_line(probe: &BtTrackerProbe) -> String {
    if probe.ok {
        format!(
            "  {}: ok latency={}ms interval={}s seeders={} leechers={} peers={}\n",
            probe.url,
            probe.latency_ms,
            probe.interval_secs.unwrap_or(0),
            probe.seeders.unwrap_or(0),
            probe.leechers.unwrap_or(0),
            probe.peers.unwrap_or(0)
        )
    } else {
        format!(
            "  {}: error {}\n",
            probe.url,
            probe.error.as_deref().unwrap_or("unknown")
        )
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

fn bt_rows(session: &BtSession, torrents: &[BtTorrent]) -> Vec<BtRow> {
    torrents
        .iter()
        .map(|torrent| {
            let peers = session
                .peers(torrent.id)
                .unwrap_or_default()
                .into_iter()
                .map(|peer| BtPeerRow {
                    address: peer.address,
                    state: peer.state,
                    client: peer.client,
                    uploaded_bytes: peer.uploaded_bytes,
                    fetched_bytes: peer.fetched_bytes,
                })
                .collect();
            bt_row(torrent.clone(), peers)
        })
        .collect()
}

fn bt_row(torrent: BtTorrent, peers: Vec<BtPeerRow>) -> BtRow {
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
        live_peers: torrent.live_peers,
        seeders: torrent.seeders,
        connecting_peers: torrent.connecting_peers,
        queued_peers: torrent.queued_peers,
        peers,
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
mod tests;
