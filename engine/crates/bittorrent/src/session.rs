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
use std::path::PathBuf;
use std::sync::Arc;

use librqbit::api::TorrentIdOrHash;
use librqbit::{
    AddTorrent, AddTorrentOptions, DhtSessionConfig, ListenerOptions, Session, SessionOptions,
    TorrentStatsState,
};
use tokio::runtime::Runtime;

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
}

impl Default for BtConfig {
    fn default() -> Self {
        Self {
            download_dir: PathBuf::from("."),
            listen_port: None,
            enable_dht: false,
            disable_trackers: false,
            trackers: Vec::new(),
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
            ..SessionOptions::default()
        };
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
        })
        .unwrap();
        (session, dir)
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
}
