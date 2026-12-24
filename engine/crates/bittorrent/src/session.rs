//! Blocking facade over [`librqbit`].
//!
//! The rest of the engine is synchronous, but librqbit is async. This
//! module owns a dedicated Tokio runtime and exposes a blocking
//! `BtSession` for adding, listing, pausing, resuming and removing
//! torrents. BitTorrent itself (trackers, DHT, peers, pieces, magnet and
//! storage) is delegated to librqbit; our own `bencode`, `torrent`,
//! `tracker` and `peer` modules stay as the wire model and for tests.

use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::peer::DEFAULT_BLOCK_SIZE;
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

/// Blocking BitTorrent session backed by librqbit.
pub struct BtSession {
    // Declared before `runtime`: fields drop in declaration order and the
    // librqbit session may still use the runtime while being dropped.
    session: Arc<Session>,
    runtime: Runtime,
}

impl BtSession {
    /// Starts a librqbit session on its own Tokio runtime.
    pub fn new(config: BtConfig) -> Result<Self, BtError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|error| BtError(format!("tokio runtime: {error}")))?;

        let mut options = SessionOptions {
            disable_trackers: config.disable_trackers,
            dht: if config.enable_dht {
                Some(DhtSessionConfig::default())
            } else {
                None
            },
            fastresume: config.fastresume,
            persistence: config
                .persistence_dir
                .map(|folder| SessionPersistenceConfig::Json {
                    folder: Some(folder),
                }),
            peer_limit: config.peer_limit,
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
        if let Some(port) = config.listen_port {
            options.listen = Some(ListenerOptions {
                listen_addr: SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)),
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

        let download_dir = config.download_dir;
        let session = runtime.block_on(Session::new_with_opts(download_dir, options))?;
        Ok(Self { session, runtime })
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
    /// seeding/uploading).
    pub fn transfer_activity(&self) -> (bool, bool) {
        let torrents = self.list();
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
                BtTorrent {
                    id,
                    info_hash: handle.info_hash().as_string(),
                    name: handle.name(),
                    state,
                    progress_bytes: stats.progress_bytes,
                    total_bytes: stats.total_bytes,
                    uploaded_bytes: stats.uploaded_bytes,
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
        self.get(id)
            .map(|torrent| torrent.state)
            .ok_or_else(|| BtError(format!("no such torrent: {id}")))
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
        let mut info = BTreeMap::new();
        info.insert("length".to_string(), Value::int(data.len() as i64));
        info.insert("name".to_string(), Value::text(name));
        info.insert("piece length".to_string(), Value::int(16_384));
        info.insert(
            "pieces".to_string(),
            Value::bytes(crate::sha1::sha1(data).to_vec()),
        );
        let mut root = BTreeMap::new();
        root.insert("announce".to_string(), Value::text(""));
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
        assert!(session
            .dht_lookup_peers([0x12; 20], Duration::from_millis(50))
            .is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
