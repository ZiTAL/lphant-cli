//! Blocking facade over [`librqbit`].
//!
//! The rest of the engine is synchronous, but librqbit is async. This
//! module owns a dedicated Tokio runtime and exposes a blocking
//! `BtSession` for adding, listing, pausing, resuming and removing
//! torrents. BitTorrent itself (trackers, DHT, peers, pieces, magnet and
//! storage) is delegated to librqbit; our own `bencode`, `torrent`,
//! `tracker` and `peer` modules stay as the wire model and for tests.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::peer::DEFAULT_BLOCK_SIZE;
use crate::tracker::AnnounceRequest;
use crate::udp_tracker::announce_tracker_with_timeout;
use librqbit::api::TorrentIdOrHash;
use librqbit::http_api_types::PeerStatsFilter;
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, ConnectionOptions, DhtSessionConfig, ListenerOptions,
    PeerConnectionOptions, Session, SessionOptions, SessionPersistenceConfig, TorrentStatsState,
};
use tokio::runtime::Runtime;
use tokio_stream::StreamExt;

/// librqbit applies limits with governor `Quota::per_second(bps)` and waits
/// for an entire request (`until_n_ready`). A quota smaller than one 16 KiB
/// block returns `InsufficientCapacity` and drops the peer, so clamp tiny
/// limits to one block to keep seeding/leeching functional.
const MIN_RATE_BPS: u64 = DEFAULT_BLOCK_SIZE as u64;

/// Lower bound for the librqbit/Tokio runtime worker threads.
pub const MIN_WORKER_THREADS: usize = 2;
/// Upper bound for the librqbit/Tokio runtime worker threads.
pub const MAX_WORKER_THREADS: usize = 4;
/// Default librqbit/Tokio runtime worker threads.
pub const DEFAULT_WORKER_THREADS: usize = 4;

/// Resolves the configured runtime worker count, clamped to the bounded
/// `2..=4` range so a many-core host does not spawn dozens of Tokio/blocking
/// threads for a mostly idle BitTorrent session.
pub fn resolve_worker_threads(configured: Option<usize>) -> usize {
    configured
        .unwrap_or(DEFAULT_WORKER_THREADS)
        .clamp(MIN_WORKER_THREADS, MAX_WORKER_THREADS)
}

fn nonzero_limit(bps: Option<u64>) -> Option<NonZeroU32> {
    bps.map(|value| NonZeroU32::new(value.clamp(MIN_RATE_BPS, u32::MAX as u64) as u32).unwrap())
}

/// Configuration for [`BtSession`].
#[derive(Debug, Clone)]
pub struct BtConfig {
    /// Default folder for downloaded files.
    pub download_dir: PathBuf,
    /// TCP listen port. `None` disables the incoming listener.
    pub listen_port: Option<u16>,
    /// Enable librqbit's DHT (separate from the eDonkey Kad node).
    pub enable_dht: bool,
    /// Disable tracker announces (used by offline tests).
    pub disable_trackers: bool,
    /// Extra trackers added to every torrent.
    pub trackers: Vec<String>,
    /// Download limit in bytes/s (`None` = unlimited, shared quota).
    pub download_limit_bps: Option<u64>,
    /// Upload limit in bytes/s (`None` = unlimited, shared quota).
    pub upload_limit_bps: Option<u64>,
    /// Folder for librqbit's JSON session persistence (torrent list, .torrent
    /// copies and piece bitfields). `None` disables session persistence.
    pub persistence_dir: Option<PathBuf>,
    /// Reuse persisted piece bitfields to avoid a full recheck on startup.
    pub fastresume: bool,
    /// Default maximum connected peers per torrent (`BTMaxConnectionsPerFile`).
    pub peer_limit: Option<usize>,
    /// Outstanding block request window per peer (librqbit default is 128).
    pub max_request_window: Option<usize>,
    /// Runtime worker threads for the librqbit Tokio runtime (`None` uses the
    /// bounded default; explicit values are clamped to `2..=4`).
    pub worker_threads: Option<usize>,
}

impl Default for BtConfig {
    fn default() -> Self {
        Self {
            download_dir: PathBuf::from("."),
            listen_port: None,
            enable_dht: false,
            disable_trackers: false,
            trackers: Vec::new(),
            download_limit_bps: None,
            upload_limit_bps: None,
            persistence_dir: None,
            fastresume: false,
            peer_limit: None,
            max_request_window: None,
            worker_threads: None,
        }
    }
}

/// Error returned by the blocking BitTorrent facade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtError(pub String);

impl fmt::Display for BtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BtError {}

impl From<anyhow::Error> for BtError {
    fn from(error: anyhow::Error) -> Self {
        Self(format!("{error:#}"))
    }
}

/// A live BitTorrent peer as reported by librqbit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtPeer {
    pub address: String,
    pub state: String,
    pub client: String,
    pub uploaded_bytes: u64,
    pub fetched_bytes: u64,
}

/// Global DHT diagnostics exposed by the librqbit session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtDhtStats {
    pub id: String,
    pub listen_addr: String,
    pub ipv4_nodes: usize,
    pub ipv6_nodes: usize,
    pub outstanding_requests: usize,
}

/// Result of one explicit tracker diagnostic announce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtTrackerProbe {
    pub url: String,
    pub ok: bool,
    pub error: Option<String>,
    pub latency_ms: u64,
    pub interval_secs: Option<u64>,
    pub seeders: Option<u64>,
    pub leechers: Option<u64>,
    pub peers: Option<u64>,
}

/// Removes credentials, query strings (tracker passkeys) and fragments before
/// a tracker URL is displayed or exposed through the API.
pub fn sanitize_tracker_url(raw: &str) -> String {
    let without_fragment = raw.split('#').next().unwrap_or(raw);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    match without_query.split_once("://") {
        Some((scheme, rest)) => {
            let host = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
            format!("{scheme}://{host}")
        }
        None => without_query
            .rsplit_once('@')
            .map_or(without_query, |(_, host)| host)
            .to_string(),
    }
}

/// A torrent as seen by the CLI and the web UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtTorrent {
    pub id: usize,
    pub info_hash: String,
    pub name: Option<String>,
    /// `initializing`, `live`, `paused` or `error`.
    pub state: String,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    /// Bytes downloaded and hash-checked, used as the seed-ratio denominator.
    pub downloaded_and_checked_bytes: u64,
    pub download_bytes_per_sec: u64,
    pub upload_bytes_per_sec: u64,
    pub finished: bool,
    pub error: Option<String>,
    pub live_peers: u32,
    pub seeders: u32,
    pub connecting_peers: u32,
    pub queued_peers: u32,
}

impl BtTorrent {
    /// Completion in the `0.0..=100.0` range (`0.0` for unknown totals).
    pub fn percent(&self) -> f64 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.progress_bytes as f64 / self.total_bytes as f64) * 100.0
        }
    }
}

fn ratio_reached(uploaded: u64, downloaded: u64, ratio_percent: u32) -> bool {
    ratio_percent > 0
        && downloaded > 0
        && u128::from(uploaded) * 100 >= u128::from(downloaded) * u128::from(ratio_percent)
}

/// Summary of persisted librqbit fastresume bitfields found before restore.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BtFastresumeReport {
    /// `.bitv` files present in the persistence folder.
    pub bitv_files: usize,
    /// `.bitv` files whose length matches the sibling `.torrent` piece count.
    pub valid_bitv_files: usize,
    /// `.bitv` files missing sibling metadata or with the wrong length.
    pub invalid_bitv_files: usize,
}

/// Inspects the persistence folder without modifying it so startup logs can
/// show whether librqbit will be able to reuse persisted piece bitfields
/// (avoiding a full recheck of large files). A valid `.bitv` must have the
/// exact `ceil(pieces / 8)` byte length expected by its matching `.torrent`.
pub fn inspect_fastresume_bitv(folder: &std::path::Path) -> BtFastresumeReport {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return BtFastresumeReport::default();
    };
    let mut report = BtFastresumeReport::default();
    let mut bitv_paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "bitv"))
        .collect();
    bitv_paths.sort();
    for bitv_path in bitv_paths {
        report.bitv_files += 1;
        let stem = bitv_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_string();
        let torrent_path = bitv_path.with_extension("torrent");
        let valid = std::fs::read(&torrent_path)
            .ok()
            .and_then(|bytes| crate::torrent::TorrentInfo::parse(&bytes).ok())
            .zip(std::fs::metadata(&bitv_path).ok())
            .is_some_and(|(torrent, metadata)| {
                let expected = torrent.pieces.len().div_ceil(8);
                expected > 0
                    && metadata.len() == expected as u64
                    && hex_bytes(&torrent.info_hash) == stem
            });
        if valid {
            report.valid_bitv_files += 1;
        } else {
            report.invalid_bitv_files += 1;
            eprintln!(
                "bt fastresume: ignoring invalid bitv {} (metadata/length mismatch)",
                bitv_path.display()
            );
        }
    }
    report
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Blocking BitTorrent session backed by librqbit.
pub struct BtSession {
    // Declared before `runtime`: fields drop in declaration order and the
    // librqbit session may still use the runtime while being dropped.
    session: Arc<Session>,
    runtime: Runtime,
    trackers_enabled: bool,
    dht_enabled: bool,
    listen_port: Option<u16>,
    global_trackers: Vec<String>,
    fastresume_report: BtFastresumeReport,
    list_calls: AtomicU64,
    worker_threads: usize,
}

impl BtSession {
    /// Starts a librqbit session on its own Tokio runtime.
    pub fn new(config: BtConfig) -> Result<Self, BtError> {
        let fastresume_report = if config.fastresume {
            config
                .persistence_dir
                .as_deref()
                .map(inspect_fastresume_bitv)
                .unwrap_or_default()
        } else {
            BtFastresumeReport::default()
        };
        let worker_threads = resolve_worker_threads(config.worker_threads);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(worker_threads)
            .max_blocking_threads(worker_threads)
            .thread_name("lphant-bt")
            .enable_all()
            .build()
            .map_err(|error| BtError(format!("tokio runtime: {error}")))?;

        let trackers_enabled = !config.disable_trackers;
        let dht_enabled = config.enable_dht;
        let listen_port = config.listen_port;
        let global_trackers = config.trackers.clone();
        let download_dir = config.download_dir.clone();
        let build_options = |listen_addr: Option<SocketAddr>| -> Result<SessionOptions, BtError> {
            let mut options = SessionOptions {
                disable_trackers: config.disable_trackers,
                dht: if config.enable_dht {
                    Some(DhtSessionConfig::default())
                } else {
                    None
                },
                fastresume: config.fastresume,
                persistence: config.persistence_dir.clone().map(|folder| {
                    SessionPersistenceConfig::Json {
                        folder: Some(folder),
                    }
                }),
                peer_limit: config.peer_limit,
                runtime_worker_threads: Some(worker_threads),
                ratelimits: LimitsConfig {
                    download_bps: nonzero_limit(config.download_limit_bps),
                    upload_bps: nonzero_limit(config.upload_limit_bps),
                },
                ..SessionOptions::default()
            };
            if let Some(max_request_window) = config.max_request_window {
                options.connect = Some(ConnectionOptions {
                    peer_opts: Some(PeerConnectionOptions {
                        max_request_window: Some(max_request_window.max(1)),
                        ..PeerConnectionOptions::default()
                    }),
                    ..ConnectionOptions::default()
                });
            }
            if let Some(listen_addr) = listen_addr {
                options.listen = Some(ListenerOptions {
                    listen_addr,
                    ..ListenerOptions::default()
                });
            }
            for tracker in &config.trackers {
                match tracker.parse() {
                    Ok(url) => {
                        options.trackers.insert(url);
                    }
                    Err(error) => {
                        return Err(BtError(format!("invalid tracker {tracker:?}: {error}")));
                    }
                }
            }
            Ok(options)
        };

        // Prefer a dual-stack IPv6 wildcard listener, falling back to IPv4
        // when the host has IPv6 disabled.
        let attempts = match config.listen_port {
            Some(port) => vec![
                Some(SocketAddr::from((Ipv6Addr::UNSPECIFIED, port))),
                Some(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port))),
            ],
            None => vec![None],
        };
        let mut last_error = None;
        let mut session = None;
        for listen_addr in attempts {
            let options = build_options(listen_addr)?;
            match runtime.block_on(Session::new_with_opts(download_dir.clone(), options)) {
                Ok(created) => {
                    session = Some(created);
                    break;
                }
                Err(error) => last_error = Some(BtError::from(error)),
            }
        }
        let session = session.ok_or_else(|| {
            last_error.unwrap_or_else(|| BtError("BitTorrent session startup failed".to_string()))
        })?;
        Ok(Self {
            session,
            runtime,
            trackers_enabled,
            dht_enabled,
            listen_port,
            global_trackers,
            fastresume_report,
            list_calls: AtomicU64::new(0),
            worker_threads,
        })
    }

    /// Persisted `.bitv` validation summary computed before session restore.
    pub fn fastresume_report(&self) -> &BtFastresumeReport {
        &self.fastresume_report
    }

    /// Actual bound incoming listener address, when enabled.
    pub fn listen_addr(&self) -> Option<SocketAddr> {
        self.session.listen_addr()
    }

    /// Resolved Tokio/librqbit worker thread count (`2..=4`).
    pub fn worker_threads(&self) -> usize {
        self.worker_threads
    }

    /// Adds a `.torrent` file from its bytes and returns its id.
    pub fn add_torrent_file(&self, bytes: Vec<u8>) -> Result<usize, BtError> {
        self.add(AddTorrent::from_bytes(bytes), AddTorrentOptions::default())
    }

    /// Adds a magnet link or info-hash and returns its id.
    pub fn add_magnet(&self, link: &str) -> Result<usize, BtError> {
        self.add_url(link)
    }

    /// Adds a magnet link or an HTTP(S) `.torrent` URL.
    pub fn add_url(&self, link: &str) -> Result<usize, BtError> {
        self.add(AddTorrent::from_url(link), AddTorrentOptions::default())
    }

    /// Adds a magnet link or URL in paused state.
    pub fn add_url_paused(&self, link: &str) -> Result<usize, BtError> {
        self.add(
            AddTorrent::from_url(link),
            AddTorrentOptions {
                paused: true,
                ..AddTorrentOptions::default()
            },
        )
    }

    /// Applies new aggregate download/upload limits in bytes/s to the
    /// underlying librqbit session (`None` = unlimited). Takes effect
    /// immediately for active peers.
    pub fn set_rate_limits(&self, download_bps: Option<u64>, upload_bps: Option<u64>) {
        self.session
            .ratelimits
            .set_download_bps(nonzero_limit(download_bps));
        self.session
            .ratelimits
            .set_upload_bps(nonzero_limit(upload_bps));
    }

    /// Currently configured BitTorrent download/upload limits in bytes/s.
    pub fn rate_limits(&self) -> (Option<u64>, Option<u64>) {
        (
            self.session
                .ratelimits
                .get_download_bps()
                .map(|value| value.get() as u64),
            self.session
                .ratelimits
                .get_upload_bps()
                .map(|value| value.get() as u64),
        )
    }

    /// Cumulative peer data bytes fetched and uploaded by librqbit.
    pub fn traffic_totals(&self) -> (u64, u64) {
        let snapshot = self.session.stats_snapshot();
        (
            snapshot.counters.fetched_bytes,
            snapshot.counters.uploaded_bytes,
        )
    }

    /// Approximate active demand per direction (live torrents downloading or
    /// seeding/uploading) from an explicit snapshot.
    pub fn transfer_activity_from(torrents: &[BtTorrent]) -> (bool, bool) {
        let downloading = torrents.iter().any(|torrent| {
            torrent.state == "live"
                && (torrent.progress_bytes < torrent.total_bytes
                    || torrent.download_bytes_per_sec > 0)
        });
        let uploading = torrents.iter().any(|torrent| {
            torrent.state == "live"
                && (torrent.finished
                    || torrent.upload_bytes_per_sec > 0
                    || torrent.uploaded_bytes > 0)
        });
        (downloading, uploading)
    }

    /// Approximate active demand per direction, taking one `list()` snapshot.
    pub fn transfer_activity(&self) -> (bool, bool) {
        Self::transfer_activity_from(&self.list())
    }

    /// Adds a torrent in paused state, useful for `list_only` and for the
    /// web UI before the user picks files.
    pub fn add_torrent_file_paused(&self, bytes: Vec<u8>) -> Result<usize, BtError> {
        self.add(
            AddTorrent::from_bytes(bytes),
            AddTorrentOptions {
                paused: true,
                ..AddTorrentOptions::default()
            },
        )
    }

    fn add(&self, add: AddTorrent<'_>, mut options: AddTorrentOptions) -> Result<usize, BtError> {
        // Existing completed files must be opened and verified for seeding
        // or resuming; librqbit requires overwrite=true for that.
        options.overwrite = true;
        let response = self
            .runtime
            .block_on(self.session.add_torrent(add, Some(options)))?;
        let handle = response
            .into_handle()
            .ok_or_else(|| BtError("torrent was only listed, not added".to_string()))?;
        Ok(handle.id())
    }

    /// All managed torrents, ordered by id.
    pub fn list(&self) -> Vec<BtTorrent> {
        self.list_calls.fetch_add(1, Ordering::Relaxed);
        let mut torrents = self.session.with_torrents(|iter| {
            iter.map(|(id, handle)| {
                let stats = handle.stats();
                let (state, download, upload) = match &stats.state {
                    TorrentStatsState::Live => match &stats.live {
                        Some(live) => (
                            "live".to_string(),
                            live.download_speed.as_bytes(),
                            live.upload_speed.as_bytes(),
                        ),
                        None => ("live".to_string(), 0, 0),
                    },
                    TorrentStatsState::Paused => ("paused".to_string(), 0, 0),
                    TorrentStatsState::Initializing { .. } => ("initializing".to_string(), 0, 0),
                    TorrentStatsState::Error => ("error".to_string(), 0, 0),
                };
                let peer_stats = stats.live.as_ref().map(|live| &live.snapshot.peer_stats);
                let downloaded_and_checked_bytes = stats
                    .live
                    .as_ref()
                    .map_or(0, |live| live.snapshot.downloaded_and_checked_bytes);
                BtTorrent {
                    id,
                    info_hash: handle.info_hash().as_string(),
                    name: handle.name(),
                    state,
                    progress_bytes: stats.progress_bytes,
                    total_bytes: stats.total_bytes,
                    uploaded_bytes: stats.uploaded_bytes,
                    downloaded_and_checked_bytes,
                    download_bytes_per_sec: download,
                    upload_bytes_per_sec: upload,
                    finished: stats.finished,
                    error: stats.error,
                    live_peers: peer_stats.map_or(0, |peers| peers.live),
                    seeders: peer_stats.map_or(0, |peers| peers.live_seeders),
                    connecting_peers: peer_stats.map_or(0, |peers| peers.connecting),
                    queued_peers: peer_stats.map_or(0, |peers| peers.queued),
                }
            })
            .collect::<Vec<_>>()
        });
        torrents.sort_by_key(|torrent| torrent.id);
        torrents
    }

    /// Stats for one torrent.
    pub fn get(&self, id: usize) -> Option<BtTorrent> {
        self.list().into_iter().find(|torrent| torrent.id == id)
    }

    /// Number of `list()` snapshots taken by this session (diagnostics/tests).
    #[doc(hidden)]
    pub fn list_calls(&self) -> u64 {
        self.list_calls.load(Ordering::Relaxed)
    }

    /// Resolved `.torrent` metadata bytes for one managed torrent, used when
    /// moving it into a hybrid eDonkey + BitTorrent transfer.
    pub fn torrent_bytes(&self, id: usize) -> Option<Vec<u8>> {
        let handle = self.handle(id).ok()?;
        handle
            .with_metadata(|metadata| metadata.torrent_bytes.to_vec())
            .ok()
    }

    /// Looks up peers for `info_hash` through the session's DHT.
    pub fn dht_lookup_peers(&self, info_hash: [u8; 20], timeout: Duration) -> Vec<SocketAddr> {
        let Some(dht) = self.session.get_dht().cloned() else {
            return Vec::new();
        };
        let id = librqbit::dht::Id20::new(info_hash);
        self.runtime.block_on(async move {
            let mut stream = dht.get_peers(id, None);
            let deadline = tokio::time::Instant::now() + timeout;
            let mut peers = Vec::new();
            while let Ok(Some(peer)) = tokio::time::timeout_at(deadline, stream.next()).await {
                if !peers.contains(&peer) {
                    peers.push(peer);
                    if peers.len() >= 200 {
                        break;
                    }
                }
            }
            peers
        })
    }

    /// Whether tracker communication is enabled for this session.
    pub fn trackers_enabled(&self) -> bool {
        self.trackers_enabled
    }

    /// Whether librqbit's DHT was enabled for this session.
    pub fn dht_enabled(&self) -> bool {
        self.dht_enabled
    }

    /// Current DHT diagnostics, or `None` when DHT is disabled.
    pub fn dht_stats(&self) -> Option<BtDhtStats> {
        let dht = self.session.get_dht()?;
        let stats = dht.stats();
        Some(BtDhtStats {
            id: stats.id.as_string(),
            listen_addr: dht.listen_addr().to_string(),
            ipv4_nodes: stats.routing_table_size,
            ipv6_nodes: stats.routing_table_size_v6,
            outstanding_requests: stats.outstanding_requests,
        })
    }

    /// Configured tracker URLs for one torrent, sorted and sanitized for
    /// display (no userinfo, query string or fragment).
    pub fn trackers(&self, id: usize) -> Result<Vec<String>, BtError> {
        let handle = self.handle(id)?;
        let mut trackers: Vec<String> = handle
            .shared()
            .trackers
            .iter()
            .map(|tracker| sanitize_tracker_url(tracker.as_ref()))
            .chain(
                self.global_trackers
                    .iter()
                    .map(|tracker| sanitize_tracker_url(tracker)),
            )
            .collect();
        trackers.sort();
        trackers.dedup();
        Ok(trackers)
    }

    /// Runs one explicit diagnostic announce against every configured tracker
    /// for `id`, in parallel and capped by `timeout` per tracker. Nothing is
    /// persisted; this is only invoked by explicit diagnostics commands.
    pub fn probe_trackers(
        &self,
        id: usize,
        timeout: Duration,
    ) -> Result<Vec<BtTrackerProbe>, BtError> {
        const MAX_PROBE_TRACKERS: usize = 32;
        let torrent = self
            .get(id)
            .ok_or_else(|| BtError(format!("no such torrent: {id}")))?;
        let handle = self.handle(id)?;
        let mut raw_trackers: Vec<String> = handle
            .shared()
            .trackers
            .iter()
            .map(|tracker| tracker.to_string())
            .chain(self.global_trackers.iter().cloned())
            .collect();
        raw_trackers.sort();
        raw_trackers.dedup();
        raw_trackers.truncate(MAX_PROBE_TRACKERS);
        if raw_trackers.is_empty() {
            return Ok(Vec::new());
        }
        let request = AnnounceRequest {
            info_hash: handle.info_hash().0,
            peer_id: handle.shared().peer_id.0,
            port: self.listen_port.filter(|port| *port != 0).unwrap_or(6881),
            uploaded: torrent.uploaded_bytes,
            downloaded: torrent.progress_bytes,
            left: torrent.total_bytes.saturating_sub(torrent.progress_bytes),
            event: None,
            compact: true,
            numwant: None,
        };
        let probes = std::thread::scope(|scope| {
            let workers: Vec<_> = raw_trackers
                .into_iter()
                .map(|raw| {
                    let request = request.clone();
                    let display = sanitize_tracker_url(&raw);
                    scope.spawn(move || {
                        let started = std::time::Instant::now();
                        match announce_tracker_with_timeout(&raw, &request, timeout) {
                            Ok(response) => BtTrackerProbe {
                                url: display,
                                ok: true,
                                error: None,
                                latency_ms: started.elapsed().as_millis() as u64,
                                interval_secs: Some(response.interval),
                                seeders: Some(response.complete),
                                leechers: Some(response.incomplete),
                                peers: Some(response.peers.len() as u64),
                            },
                            Err(error) => BtTrackerProbe {
                                url: display,
                                ok: false,
                                error: Some(error.to_string()),
                                latency_ms: started.elapsed().as_millis() as u64,
                                interval_secs: None,
                                seeders: None,
                                leechers: None,
                                peers: None,
                            },
                        }
                    })
                })
                .collect();
            workers
                .into_iter()
                .filter_map(|worker| worker.join().ok())
                .collect::<Vec<_>>()
        });
        Ok(probes)
    }

    /// Live peers for one torrent (address, client and per-peer counters).
    pub fn peers(&self, id: usize) -> Result<Vec<BtPeer>, BtError> {
        let handle = self.handle(id)?;
        let Some(live) = handle.live() else {
            return Ok(Vec::new());
        };
        let snapshot = live.per_peer_stats_snapshot(PeerStatsFilter::default());
        let mut peers: Vec<BtPeer> = snapshot
            .peers
            .into_iter()
            .map(|(address, stats)| BtPeer {
                address,
                state: stats.state.to_string(),
                client: stats.client_name.unwrap_or_default(),
                uploaded_bytes: stats.counters.uploaded_bytes,
                fetched_bytes: stats.counters.fetched_bytes,
            })
            .collect();
        peers.sort_by(|left, right| left.address.cmp(&right.address));
        Ok(peers)
    }

    /// Pauses a torrent.
    ///
    /// A pause requested while librqbit is still running the initial
    /// hash check leaves the torrent stuck in `initializing` (the check
    /// aborts and the state machine never leaves that state), so wait for
    /// the check to finish and then pause. For very large torrents the
    /// call therefore returns only after the check completes.
    pub fn pause(&self, id: usize) -> Result<(), BtError> {
        let handle = self.handle(id)?;
        // Give the initial check up to 120s to finish.
        for _ in 0..6_000 {
            match self.state_of(id)?.as_str() {
                "paused" => return Ok(()),
                "initializing" => std::thread::sleep(std::time::Duration::from_millis(20)),
                "error" => return Err(BtError(format!("torrent {id} is in error state"))),
                _ => break,
            }
        }
        if self.state_of(id)? == "initializing" {
            return Err(BtError(format!(
                "timed out waiting for torrent {id} to finish initializing"
            )));
        }
        self.runtime.block_on(self.session.pause(&handle))?;
        Ok(())
    }

    /// Resumes a paused torrent.
    pub fn resume(&self, id: usize) -> Result<(), BtError> {
        let handle = self.handle(id)?;
        match self.state_of(id)?.as_str() {
            "paused" => {
                self.runtime.block_on(self.session.unpause(&handle))?;
                Ok(())
            }
            "error" => Err(BtError(format!("torrent {id} is in error state"))),
            _ => Ok(()),
        }
    }

    fn state_of(&self, id: usize) -> Result<String, BtError> {
        let handle = self.handle(id)?;
        let stats = handle.stats();
        Ok(match &stats.state {
            TorrentStatsState::Live => "live",
            TorrentStatsState::Paused => "paused",
            TorrentStatsState::Initializing { .. } => "initializing",
            TorrentStatsState::Error => "error",
        }
        .to_string())
    }

    /// Pauses live finished torrents from `torrents` whose upload/download
    /// ratio has reached `ratio_percent` (e.g. `200` = 2.0). A value of `0`
    /// disables the check; torrents that have not downloaded/checked any
    /// bytes are left seeding. Returns the ids that were paused by this call.
    pub fn enforce_seed_ratio_from(
        &self,
        torrents: &[BtTorrent],
        ratio_percent: u32,
    ) -> Vec<usize> {
        if ratio_percent == 0 {
            return Vec::new();
        }
        let candidates: Vec<usize> = torrents
            .iter()
            .filter(|torrent| {
                torrent.finished
                    && torrent.state == "live"
                    && ratio_reached(
                        torrent.uploaded_bytes,
                        torrent.downloaded_and_checked_bytes,
                        ratio_percent,
                    )
            })
            .map(|torrent| torrent.id)
            .collect();
        let mut paused = Vec::new();
        for id in candidates {
            if self.pause(id).is_ok() {
                paused.push(id);
            }
        }
        paused
    }

    /// Pauses live finished torrents whose upload/download ratio has reached
    /// `ratio_percent`. Takes one `list()` snapshot before delegating to
    /// [`Self::enforce_seed_ratio_from`].
    pub fn enforce_seed_ratio(&self, ratio_percent: u32) -> Vec<usize> {
        if ratio_percent == 0 {
            return Vec::new();
        }
        let torrents = self.list();
        self.enforce_seed_ratio_from(&torrents, ratio_percent)
    }

    /// Removes a torrent, optionally deleting its files.
    pub fn remove(&self, id: usize, delete_files: bool) -> Result<(), BtError> {
        self.runtime
            .block_on(self.session.delete(TorrentIdOrHash::Id(id), delete_files))?;
        Ok(())
    }

    fn handle(&self, id: usize) -> Result<Arc<librqbit::ManagedTorrent>, BtError> {
        self.session
            .get(TorrentIdOrHash::Id(id))
            .ok_or_else(|| BtError(format!("no such torrent: {id}")))
    }

    /// Borrow the underlying librqbit session (for advanced integrations).
    pub fn inner(&self) -> &Arc<Session> {
        &self.session
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bencode::{encode, Value};
    use std::collections::BTreeMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("lphant-bt-{name}-{nanos}"))
    }

    fn single_file_torrent(name: &str, data: &[u8]) -> Vec<u8> {
        single_file_torrent_with_announce(name, data, "")
    }

    fn single_file_torrent_with_announce(name: &str, data: &[u8], announce: &str) -> Vec<u8> {
        let mut info = BTreeMap::new();
        info.insert("length".to_string(), Value::int(data.len() as i64));
        info.insert("name".to_string(), Value::text(name));
        info.insert("piece length".to_string(), Value::int(16_384));
        info.insert(
            "pieces".to_string(),
            Value::bytes(crate::sha1::sha1(data).to_vec()),
        );
        let mut root = BTreeMap::new();
        root.insert("announce".to_string(), Value::text(announce));
        root.insert("info".to_string(), Value::dict(info));
        encode(&Value::dict(root))
    }

    fn offline_session(name: &str) -> (BtSession, PathBuf) {
        let dir = unique_dir(name);
        let session = BtSession::new(BtConfig {
            download_dir: dir.clone(),
            listen_port: None,
            enable_dht: false,
            disable_trackers: true,
            trackers: Vec::new(),
            ..BtConfig::default()
        })
        .unwrap();
        (session, dir)
    }

    #[test]
    fn low_rate_limits_are_clamped_to_one_block() {
        assert_eq!(
            nonzero_limit(Some(1)).map(|value| value.get()),
            Some(MIN_RATE_BPS as u32)
        );
        assert_eq!(
            nonzero_limit(Some(10 * 1024)).map(|value| value.get()),
            Some(MIN_RATE_BPS as u32)
        );
        assert_eq!(
            nonzero_limit(Some(1024 * 1024)).map(|value| value.get()),
            Some(1024 * 1024)
        );
        assert_eq!(nonzero_limit(None), None);
    }

    #[test]
    fn seed_ratio_threshold_uses_upload_over_downloaded() {
        assert!(!ratio_reached(0, 0, 200));
        assert!(!ratio_reached(1_000, 0, 200));
        assert!(!ratio_reached(199, 100, 200));
        assert!(ratio_reached(200, 100, 200));
        assert!(ratio_reached(300, 100, 200));
        assert!(!ratio_reached(50, 100, 100));
        assert!(ratio_reached(100, 100, 100));
        assert!(!ratio_reached(10_000, 10_000, 0));
    }

    #[test]
    fn add_list_pause_resume_and_remove_a_torrent() {
        let (session, dir) = offline_session("add");
        let bytes = single_file_torrent("payload.bin", b"hello lphant");
        let id = session.add_torrent_file(bytes).unwrap();

        let torrents = session.list();
        assert_eq!(torrents.len(), 1);
        let torrent = &torrents[0];
        assert_eq!(torrent.id, id);
        assert_eq!(torrent.name.as_deref(), Some("payload.bin"));
        assert_eq!(torrent.total_bytes, 12);
        assert_eq!(torrent.info_hash.len(), 40);

        session.pause(id).unwrap();
        assert_eq!(session.get(id).unwrap().state, "paused");
        session.resume(id).unwrap();
        assert_ne!(session.get(id).unwrap().state, "paused");

        session.remove(id, false).unwrap();
        assert!(session.list().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn adds_existing_completed_file_for_seeding() {
        let dir = unique_dir("existing");
        std::fs::create_dir_all(&dir).unwrap();
        let data = b"already completed content";
        std::fs::write(dir.join("existing.bin"), data).unwrap();
        let session = BtSession::new(BtConfig {
            download_dir: dir.clone(),
            listen_port: None,
            enable_dht: false,
            disable_trackers: true,
            trackers: Vec::new(),
            ..BtConfig::default()
        })
        .unwrap();
        let bytes = single_file_torrent("existing.bin", data);
        let id = session.add_torrent_file(bytes).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut finished = false;
        while std::time::Instant::now() < deadline {
            if let Some(torrent) = session.get(id) {
                if torrent.finished && torrent.progress_bytes == data.len() as u64 {
                    finished = true;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(
            finished,
            "existing file was not verified/seeded: {:?}",
            session.get(id)
        );
        // Without uploads the ratio guard must leave the seed running, and
        // a ratio of zero disables enforcement entirely.
        assert!(session.enforce_seed_ratio(0).is_empty());
        assert!(session.enforce_seed_ratio(200).is_empty());
        assert!(session.enforce_seed_ratio(1).is_empty());
        assert_ne!(session.get(id).unwrap().state, "paused");

        // Ratio enforcement can reuse an explicit snapshot without another
        // list() walk or lock of the live session.
        let mut snapshot = session.list();
        snapshot[0].finished = true;
        snapshot[0].state = "live".into();
        snapshot[0].downloaded_and_checked_bytes = 100;
        snapshot[0].uploaded_bytes = 200;
        let before = session.list_calls();
        assert_eq!(session.enforce_seed_ratio_from(&snapshot, 200), vec![id]);
        assert_eq!(session.list_calls(), before);
        assert_eq!(session.get(id).unwrap().state, "paused");
        session.remove(id, false).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unknown_ids_and_bad_trackers_are_reported() {
        let (session, dir) = offline_session("errors");
        assert!(session.pause(999).is_err());
        assert!(session.get(999).is_none());
        assert!(session.add_magnet("not-a-magnet").is_err());
        let _ = std::fs::remove_dir_all(dir);

        let dir = unique_dir("bad-tracker");
        let error = match BtSession::new(BtConfig {
            download_dir: dir,
            disable_trackers: false,
            trackers: vec!["not a url".to_string()],
            ..BtConfig::default()
        }) {
            Ok(_) => panic!("invalid tracker should fail"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("invalid tracker"));
    }

    #[test]
    fn rate_limits_apply_immediately_and_report_traffic() {
        let (session, dir) = offline_session("limits");
        assert_eq!(session.rate_limits(), (None, None));
        session.set_rate_limits(Some(12345), Some(678));
        assert_eq!(
            session.rate_limits(),
            (Some(MIN_RATE_BPS), Some(MIN_RATE_BPS))
        );
        session.set_rate_limits(Some(20_000), Some(30_000));
        assert_eq!(session.rate_limits(), (Some(20_000), Some(30_000)));
        session.set_rate_limits(None, Some(999));
        assert_eq!(session.rate_limits(), (None, Some(MIN_RATE_BPS)));
        assert_eq!(session.traffic_totals(), (0, 0));
        assert_eq!(session.transfer_activity(), (false, false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn dht_lookup_returns_empty_when_dht_is_disabled() {
        let (session, dir) = offline_session("dht-disabled");
        assert!(!session.dht_enabled());
        assert!(session.dht_stats().is_none());
        assert!(session
            .dht_lookup_peers([0x12; 20], Duration::from_millis(50))
            .is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sanitizes_tracker_urls_for_display() {
        assert_eq!(
            sanitize_tracker_url(
                "https://user:pass@tracker.example:443/announce?passkey=secret#frag"
            ),
            "https://tracker.example:443/announce"
        );
        assert_eq!(
            sanitize_tracker_url("udp://tracker.example:1337/announce?x=1"),
            "udp://tracker.example:1337/announce"
        );
        assert_eq!(
            sanitize_tracker_url("http://tracker.example/announce"),
            "http://tracker.example/announce"
        );
    }

    #[test]
    fn probe_trackers_reports_success_failure_and_sanitized_urls() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let tracker_addr = listener.local_addr().unwrap();
        let closed_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_addr = closed_listener.local_addr().unwrap();
        drop(closed_listener);
        let success_url = format!("http://user:pass@{tracker_addr}/announce?passkey=secret");
        let failure_url = format!("http://{closed_addr}/announce");
        let tracker_thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut buf = [0u8; 4096];
            let read = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..read]).to_string();
            let mut root = BTreeMap::new();
            root.insert("interval".to_string(), Value::int(60));
            root.insert("complete".to_string(), Value::int(7));
            root.insert("incomplete".to_string(), Value::int(3));
            root.insert(
                "peers".to_string(),
                Value::bytes(vec![127, 0, 0, 1, 0x1a, 0xe1]),
            );
            let body = encode(&Value::dict(root));
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(headers.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
            request
        });
        let dir = unique_dir("probe");
        let session = BtSession::new(BtConfig {
            download_dir: dir.clone(),
            listen_port: Some(51413),
            enable_dht: false,
            disable_trackers: true,
            trackers: vec![success_url, failure_url.clone()],
            ..BtConfig::default()
        })
        .unwrap();
        let id = session
            .add_torrent_file(single_file_torrent("probe.bin", b"probe data"))
            .unwrap();
        assert!(!session.trackers_enabled());
        let trackers = session.trackers(id).unwrap();
        assert_eq!(trackers.len(), 2);
        assert!(trackers.iter().all(|url| !url.contains("secret")));
        assert!(session.trackers(999).is_err());
        assert!(session
            .probe_trackers(999, Duration::from_millis(100))
            .is_err());

        let probes = session
            .probe_trackers(id, Duration::from_millis(500))
            .unwrap();
        assert_eq!(probes.len(), 2, "{probes:?}");
        let success = probes.iter().find(|probe| probe.ok).unwrap();
        assert_eq!(
            success.url,
            format!("http://{tracker_addr}/announce"),
            "{success:?}"
        );
        assert!(success.error.is_none());
        assert_eq!(success.interval_secs, Some(60));
        assert_eq!(success.seeders, Some(7));
        assert_eq!(success.leechers, Some(3));
        assert_eq!(success.peers, Some(1));
        let failure = probes.iter().find(|probe| !probe.ok).unwrap();
        assert_eq!(failure.url, failure_url);
        assert!(failure.interval_secs.is_none());
        assert!(failure.error.as_deref().unwrap().contains("tracker"));

        let request = tracker_thread.join().unwrap();
        assert!(request.contains("info_hash="), "{request}");
        assert!(request.contains("port=51413"), "{request}");
        session.remove(id, false).unwrap();
        drop(session);
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn fastresume_report_validates_bitv_length_against_torrent_metadata() {
        let dir = unique_dir("fastresume-report");
        std::fs::create_dir_all(&dir).unwrap();
        let data = b"validated fastresume payload";
        let torrent = single_file_torrent("report.bin", data);
        let info = crate::torrent::TorrentInfo::parse(&torrent).unwrap();
        let hash_hex = hex_bytes(&info.info_hash);
        let expected_bitv = info.pieces.len().div_ceil(8);
        std::fs::write(dir.join(format!("{hash_hex}.torrent")), &torrent).unwrap();
        let bitv_path = dir.join(format!("{hash_hex}.bitv"));
        std::fs::write(&bitv_path, vec![0xFFu8; expected_bitv]).unwrap();
        let report = inspect_fastresume_bitv(&dir);
        assert_eq!(
            report,
            BtFastresumeReport {
                bitv_files: 1,
                valid_bitv_files: 1,
                invalid_bitv_files: 0,
            }
        );

        std::fs::write(&bitv_path, vec![0xFFu8; expected_bitv.saturating_sub(1)]).unwrap();
        let report = inspect_fastresume_bitv(&dir);
        assert_eq!(report.bitv_files, 1);
        assert_eq!(report.valid_bitv_files, 0);
        assert_eq!(report.invalid_bitv_files, 1);

        std::fs::remove_file(dir.join(format!("{hash_hex}.torrent"))).unwrap();
        let report = inspect_fastresume_bitv(&dir);
        assert_eq!(report.invalid_bitv_files, 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fastresume_reuses_bitv_after_mtime_touch_on_restart() {
        let dir = unique_dir("fastresume-restart");
        let downloads = dir.join("downloads");
        let persistence = dir.join("persistence");
        std::fs::create_dir_all(&downloads).unwrap();
        let data = b"persisted fastresume content".to_vec();
        std::fs::write(downloads.join("fast.bin"), &data).unwrap();
        let torrent_path = dir.join("fast.torrent");
        let torrent = single_file_torrent("fast.bin", &data);
        std::fs::write(&torrent_path, &torrent).unwrap();
        let make_session = || {
            BtSession::new(BtConfig {
                download_dir: downloads.clone(),
                disable_trackers: true,
                persistence_dir: Some(persistence.clone()),
                fastresume: true,
                ..BtConfig::default()
            })
            .unwrap()
        };
        let wait_finished = |session: &BtSession| {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while std::time::Instant::now() < deadline {
                if let Some(torrent) = session.list().first() {
                    if torrent.finished && torrent.progress_bytes == data.len() as u64 {
                        return torrent.clone();
                    }
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("torrent did not finish: {:?}", session.list());
        };

        let first = make_session();
        assert_eq!(first.fastresume_report().bitv_files, 0);
        first
            .add_torrent_file(std::fs::read(&torrent_path).unwrap())
            .unwrap();
        wait_finished(&first);
        assert!(persistence.join("session.json").exists());
        let report = inspect_fastresume_bitv(&persistence);
        assert_eq!(report.valid_bitv_files, 1, "{report:?}");
        let bitv_path = std::fs::read_dir(&persistence)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "bitv"))
            .unwrap();
        let bitv_before = std::fs::read(&bitv_path).unwrap();
        drop(first);

        // Mimic librqbit's restore `ensure_file_length`: truncate to the same
        // length, which updates mtime without changing content.
        std::thread::sleep(Duration::from_millis(20));
        std::fs::OpenOptions::new()
            .write(true)
            .open(downloads.join("fast.bin"))
            .unwrap()
            .set_len(data.len() as u64)
            .unwrap();

        let second = make_session();
        assert_eq!(second.fastresume_report().valid_bitv_files, 1);
        assert_eq!(second.fastresume_report().invalid_bitv_files, 0);
        let restored = wait_finished(&second);
        let expected_info = crate::torrent::TorrentInfo::parse(&torrent).unwrap();
        assert_eq!(restored.info_hash, hex_bytes(&expected_info.info_hash));
        assert_eq!(std::fs::read(&bitv_path).unwrap(), bitv_before);
        drop(second);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn worker_threads_are_clamped_and_applied() {
        assert_eq!(resolve_worker_threads(None), 4);
        assert_eq!(resolve_worker_threads(Some(0)), 2);
        assert_eq!(resolve_worker_threads(Some(1)), 2);
        assert_eq!(resolve_worker_threads(Some(2)), 2);
        assert_eq!(resolve_worker_threads(Some(3)), 3);
        assert_eq!(resolve_worker_threads(Some(4)), 4);
        assert_eq!(resolve_worker_threads(Some(25)), 4);

        let dir = unique_dir("workers");
        let session = BtSession::new(BtConfig {
            download_dir: dir.clone(),
            disable_trackers: true,
            worker_threads: Some(2),
            ..BtConfig::default()
        })
        .unwrap();
        assert_eq!(session.worker_threads(), 2);
        drop(session);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn dual_stack_listener_binds_and_accepts_connections() {
        let dir = unique_dir("dual-stack");
        let session = BtSession::new(BtConfig {
            download_dir: dir.clone(),
            listen_port: Some(0),
            enable_dht: false,
            disable_trackers: true,
            trackers: Vec::new(),
            ..BtConfig::default()
        })
        .unwrap();
        let addr = session.listen_addr().expect("listener address");
        assert_ne!(addr.port(), 0);
        let port = addr.port();
        let v4 = std::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port));
        assert!(v4.is_ok(), "IPv4 listener failed: {v4:?}");
        if addr.is_ipv6() {
            let v6 = std::net::TcpStream::connect(std::net::SocketAddrV6::new(
                Ipv6Addr::LOCALHOST,
                port,
                0,
                0,
            ));
            assert!(v6.is_ok(), "IPv6 listener failed: {v6:?}");
        }
        drop(session);
        let _ = std::fs::remove_dir_all(dir);
    }
}
