//! Background eDonkey server service.
//!
//! Keeps one server connection alive on a dedicated thread: login,
//! `IDChange`/`ServerIdent`, searches and automatic reconnection. The CLI
//! talks to it through a command channel and reads a shared status
//! snapshot, so `status`/`search` never block on the socket for long.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use lphant_core::ed2k::PART_SIZE;
use lphant_core::md4::md4;
use lphant_core::partfile::{BlockStore, PartFileStore};
use lphant_core::rate_limit::TokenBucket;
use lphant_ipfilter::IpFilterHandle;

use crate::a4af::{choose_a4af_target, A4afCandidate, A4afPeerLimit};
use crate::client::{
    file_description_packet, parse_found_sources, parse_found_sources_obfuscated,
    AcceptUploadRequest, BlockRequest, BlockRequestI64, ClientHello, FileStatus, HelloInfo,
    SetRequestFileId, Source, SourcesRequest, SourcesResult, StartUploadRequest,
    MAX_SOURCE_EXCHANGE_SOURCES,
};
use crate::connection::{Connection, ServerConnection};
use crate::dead_sources::{DeadSources, FailureKind};
use crate::download::{Download, PRIORITY_NORMAL};
use crate::downloader::{
    download_chunk_from_peer_with_sources, prepare_peer_download_with_queue_callback,
    switch_peer_download_with_queue_callback, PrepareOutcome, QueuedPeerInfo,
};
use crate::obfuscation::random_client_material;
use crate::open_files::{SharedOpenFileCache, DEFAULT_OPEN_SHARED_FILE_LIMIT};
use crate::packet::Packet;
use crate::protocol::{ClientCommand, ClientCommandExt, ProtocolType, ServerCommand, BLOCK_SIZE};
use crate::reputation::{PeerReputation, ReputationStats};
use crate::server::{
    is_high_id, parse_server_list, CallbackResponse, IdChange, LoginRequest, LowIdRetryHelper,
    OfferFilesRequest, OfferedFile, SearchResultItem, ServerIdent, ServerListEntry,
};
use crate::shared::{SharedBlockStore, SharedDownload};
use crate::tags::{TagId, TagValue};
use crate::upload::{CreditLedger, UploadFairQueue, UploadPeer, UploadQueue, UploadSlot};
use crate::uploader::upload_block_to_peer_cached;

/// Configuration of the background server connection.
#[derive(Debug, Clone)]
pub struct Ed2kConfig {
    pub server: SocketAddr,
    /// TCP port advertised to the server and other clients.
    pub tcp_port: u16,
    /// UDP port tracked by the LowID retry helper.
    pub udp_port: u16,
    pub nick: String,
    pub user_hash: [u8; 16],
    /// Delay between reconnection attempts.
    pub reconnect_delay: Duration,
    /// TCP port for incoming uploads (`None` disables the listener).
    pub listen_port: Option<u16>,
    /// Read timeout for peer transfers (bounds cancellation latency).
    pub peer_read_timeout: Duration,
    /// TCP connect timeout for peer transfers.
    pub peer_connect_timeout: Duration,
    /// Delay between transfer retry attempts.
    pub retry_delay: Duration,
    /// Shared download bandwidth limiter for peer transfers.
    pub download_limiter: Option<Arc<TokenBucket>>,
    /// Shared upload bandwidth limiter for peer transfers.
    pub upload_limiter: Option<Arc<TokenBucket>>,
    /// Shared disk-write limiter for downloaded payload bytes.
    pub write_limiter: Option<Arc<TokenBucket>>,
    /// Preallocate new `.part` files to their full size instead of sparse.
    pub preallocate_files: bool,
    /// Optional file used to persist per-file uploaded byte counters.
    pub upload_stats_path: Option<PathBuf>,
    /// Minimum interval between debounced `uploaded.stats` flushes.
    pub upload_stats_flush_interval: Duration,
    /// Maximum sources kept per file (0 = unlimited).
    pub max_sources_per_file: usize,
    /// Shared IP filter/blocklist applied to servers and peers.
    pub ip_filter: Option<IpFilterHandle>,
}

impl Ed2kConfig {
    pub fn new(server: SocketAddr) -> Self {
        Self {
            server,
            tcp_port: 4662,
            udp_port: 4672,
            nick: "lphant-engine".to_string(),
            user_hash: [0u8; 16],
            reconnect_delay: Duration::from_secs(5),
            listen_port: None,
            peer_read_timeout: Duration::from_secs(30),
            peer_connect_timeout: Duration::from_secs(3),
            retry_delay: Duration::from_secs(1),
            download_limiter: None,
            upload_limiter: None,
            write_limiter: None,
            preallocate_files: false,
            upload_stats_path: None,
            upload_stats_flush_interval: UPLOAD_STATS_FLUSH_INTERVAL,
            max_sources_per_file: 20,
            ip_filter: None,
        }
    }
}

/// Cached per-part MD4 hashes for one shared file, validated against its
/// path, registered size, current file size and mtime.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SharedPartHashCache {
    path: PathBuf,
    shared_size: u64,
    file_size: u64,
    modified: Option<SystemTime>,
    hashes: Arc<[[u8; 16]]>,
}

/// A completed file registered for uploads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFile {
    pub file_hash: [u8; 16],
    pub name: String,
    pub size: u64,
    pub path: PathBuf,
    /// Upload priority (`Constants.Priority` value) used to order upload
    /// slots for peers requesting this file. Inherited from
    /// `Download.up_priority` when the file is shared from a download.
    pub priority: u8,
    /// Shared-file comment sent via eMule `OP_FILEDESC`.
    pub comment: String,
    /// Shared-file rating `0..=5` sent via eMule `OP_FILEDESC`.
    pub rating: u8,
    /// Cached part hashes for `OP_HASHSETREQUEST` (lazy or seeded from
    /// `SharedFolders`/download metadata).
    part_hashes: Option<SharedPartHashCache>,
}

impl SharedFile {
    pub fn new(file_hash: [u8; 16], name: impl Into<String>, size: u64, path: PathBuf) -> Self {
        Self {
            file_hash,
            name: name.into(),
            size,
            path,
            priority: PRIORITY_NORMAL,
            comment: String::new(),
            rating: 0,
            part_hashes: None,
        }
    }

    /// Builds the shared entry for a completed download, inheriting its
    /// `up_priority` as the upload priority.
    pub fn from_download(download: &Download, path: PathBuf) -> Self {
        Self {
            file_hash: download.file_hash,
            name: download.name.clone(),
            size: download.size,
            path,
            priority: download.up_priority,
            comment: download.comment.clone(),
            rating: download.rating.min(5),
            part_hashes: None,
        }
    }

    fn seed_part_hashes(
        &mut self,
        hashes: Vec<[u8; 16]>,
        file_size: u64,
        modified: Option<SystemTime>,
    ) {
        let expected = if file_size == 0 {
            0
        } else {
            file_size.div_ceil(PART_SIZE) as usize
        };
        if hashes.len() != expected {
            return;
        }
        self.part_hashes = Some(SharedPartHashCache {
            path: self.path.clone(),
            shared_size: self.size,
            file_size,
            modified,
            hashes: Arc::from(hashes),
        });
    }

    fn cached_part_hashes(&self, metadata: &fs::Metadata) -> Option<Arc<[[u8; 16]]>> {
        let cache = self.part_hashes.as_ref()?;
        if cache.path != self.path
            || cache.shared_size != self.size
            || cache.file_size != metadata.len()
            || cache.modified != metadata.modified().ok()
        {
            return None;
        }
        let expected = if metadata.len() == 0 {
            0
        } else {
            metadata.len().div_ceil(PART_SIZE) as usize
        };
        if cache.hashes.len() != expected {
            return None;
        }
        Some(Arc::clone(&cache.hashes))
    }
}

/// Progress published by the background transfer workers.
#[derive(Debug, Clone, PartialEq)]
pub enum TransferEvent {
    Progress {
        file_hash: [u8; 16],
        download: Download,
    },
    Completed {
        file_hash: [u8; 16],
        download: Download,
    },
    Failed {
        file_hash: [u8; 16],
        error: String,
    },
    Cancelled {
        file_hash: [u8; 16],
    },
}

/// Snapshot of the background connection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ed2kStatus {
    pub server: Option<SocketAddr>,
    pub server_name: Option<String>,
    pub connected: bool,
    pub client_id: Option<u32>,
    pub high_id: bool,
    pub server_tcp_flags: u32,
    pub offered_files: usize,
    pub last_error: Option<String>,
    pub reconnects: u64,
}

enum Command {
    Connect(SocketAddr),
    Disconnect,
    Search {
        query: String,
        reply: SyncSender<io::Result<Vec<SearchResultItem>>>,
    },
    Sources {
        file_hash: [u8; 16],
        reply: SyncSender<io::Result<Vec<Source>>>,
    },
    ServerList {
        reply: SyncSender<io::Result<Vec<ServerListEntry>>>,
    },
    Callback {
        client_id: u32,
        reply: SyncSender<io::Result<CallbackResponse>>,
    },
    Download {
        download: Download,
        part_path: PathBuf,
        initial_sources: Vec<Source>,
        attempts: usize,
        lookup_server: bool,
        shared: Option<Arc<dyn SharedDownload>>,
        reply: SyncSender<io::Result<usize>>,
    },
    Shutdown,
}

#[derive(Debug, Clone)]
struct ActiveSource {
    source: Source,
    cancel: Arc<AtomicBool>,
    connected: bool,
    downloading: bool,
}

/// Handle to the background server thread.
pub struct Ed2kService {
    status: Arc<Mutex<Ed2kStatus>>,
    sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>>,
    targets: TargetRegistry,
    a4af_limits: Arc<Mutex<A4afPeerLimit>>,
    dead_sources: Arc<Mutex<DeadSources>>,
    reputation: Arc<Mutex<PeerReputation>>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    transfers: Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    workers: Arc<Mutex<HashMap<[u8; 16], JoinHandle<()>>>>,
    shared: Arc<Mutex<HashMap<[u8; 16], SharedFile>>>,
    shared_generation: Arc<AtomicU64>,
    open_files: Arc<SharedOpenFileCache>,
    uploads: Arc<Mutex<UploadQueue>>,
    fair_uploads: Arc<Mutex<UploadFairQueue>>,
    credits: Arc<Mutex<CreditLedger>>,
    upload_stats: Arc<Mutex<UploadStats>>,
    listen_addr: Option<SocketAddr>,
    commands: Sender<Command>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    listener_thread: Option<JoinHandle<()>>,
}

/// Cloneable handle for issuing searches on the background service without
/// owning it (used by automatic cross-network matching).
#[derive(Clone)]
pub struct Ed2kSearchHandle {
    commands: Sender<Command>,
}

impl Ed2kSearchHandle {
    pub fn search(&self, query: &str, timeout: Duration) -> io::Result<Vec<SearchResultItem>> {
        let (reply, response) = mpsc::sync_channel(1);
        self.commands
            .send(Command::Search {
                query: query.to_string(),
                reply,
            })
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "ed2k service stopped"))?;
        match response.recv_timeout(timeout) {
            Ok(result) => result,
            Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, "search timed out")),
        }
    }
}

impl Ed2kService {
    pub fn search_handle(&self) -> Ed2kSearchHandle {
        Ed2kSearchHandle {
            commands: self.commands.clone(),
        }
    }

    /// Spawns the thread; it connects to `config.server` immediately.
    pub fn start(config: Ed2kConfig) -> io::Result<Self> {
        let status = Arc::new(Mutex::new(Ed2kStatus {
            server: Some(config.server),
            ..Ed2kStatus::default()
        }));
        let sources = Arc::new(Mutex::new(HashMap::new()));
        let active_sources = Arc::new(Mutex::new(HashMap::new()));
        let targets: TargetRegistry = Arc::new(Mutex::new(HashMap::new()));
        let a4af_limits = Arc::new(Mutex::new(A4afPeerLimit::default()));
        let dead_sources = Arc::new(Mutex::new(DeadSources::default()));
        let reputation = Arc::new(Mutex::new(PeerReputation::default()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let transfers = Arc::new(Mutex::new(HashMap::new()));
        let workers = Arc::new(Mutex::new(HashMap::new()));
        let shared = Arc::new(Mutex::new(HashMap::new()));
        let shared_generation = Arc::new(AtomicU64::new(1));
        let open_files = Arc::new(SharedOpenFileCache::new(DEFAULT_OPEN_SHARED_FILE_LIMIT));
        let uploads = Arc::new(Mutex::new(UploadQueue::new(4)));
        let fair_uploads = Arc::new(Mutex::new(UploadFairQueue::default()));
        let credits = Arc::new(Mutex::new(CreditLedger::default()));
        let upload_stats = Arc::new(Mutex::new(UploadStats::new(
            config.upload_stats_path.clone(),
            config.upload_stats_flush_interval,
        )));
        let (commands, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));

        let mut listen_addr = None;
        let mut listener_thread = None;
        if let Some(port) = config.listen_port {
            // A busy port disables uploads but must not stop Kad/BT/server
            // downloads from starting.
            if let Ok(listener) = bind_upload_listener(port) {
                let _ = listener.set_nonblocking(true);
                listen_addr = listener.local_addr().ok();
                let listener_stop = Arc::clone(&stop);
                let listener_config = config.clone();
                let listener_shared = Arc::clone(&shared);
                let listener_shared_generation = Arc::clone(&shared_generation);
                let listener_open_files = Arc::clone(&open_files);
                let listener_sources = Arc::clone(&sources);
                let listener_uploads = Arc::clone(&uploads);
                let listener_fair_uploads = Arc::clone(&fair_uploads);
                let listener_credits = Arc::clone(&credits);
                let listener_upload_stats = Arc::clone(&upload_stats);
                let listener_reputation = Arc::clone(&reputation);
                listener_thread = Some(
                    thread::Builder::new()
                        .name("lphant-ed2k-uploads".to_string())
                        .spawn(move || {
                            upload_listener(
                                listener,
                                listener_stop,
                                listener_config,
                                listener_shared,
                                listener_shared_generation,
                                listener_open_files,
                                listener_sources,
                                listener_uploads,
                                listener_fair_uploads,
                                listener_credits,
                                listener_upload_stats,
                                listener_reputation,
                            )
                        })?,
                );
            }
        }

        let thread_status = Arc::clone(&status);
        let thread_sources = Arc::clone(&sources);
        let thread_active_sources = Arc::clone(&active_sources);
        let thread_targets = Arc::clone(&targets);
        let thread_a4af_limits = Arc::clone(&a4af_limits);
        let thread_dead_sources = Arc::clone(&dead_sources);
        let thread_reputation = Arc::clone(&reputation);
        let thread_events = Arc::clone(&events);
        let thread_transfers = Arc::clone(&transfers);
        let thread_workers = Arc::clone(&workers);
        let thread_shared = Arc::clone(&shared);
        let thread_shared_generation = Arc::clone(&shared_generation);
        let thread_stop = Arc::clone(&stop);
        // Transfer workers ask the server thread for fresh sources between
        // attempts, so the server thread needs a sender of its own.
        let thread_commands = commands.clone();
        let thread = thread::Builder::new()
            .name("lphant-ed2k".to_string())
            .spawn(move || {
                run(
                    config,
                    thread_status,
                    thread_sources,
                    thread_active_sources,
                    thread_targets,
                    thread_a4af_limits,
                    thread_dead_sources,
                    thread_reputation,
                    thread_events,
                    thread_transfers,
                    thread_workers,
                    thread_shared,
                    thread_shared_generation,
                    receiver,
                    thread_commands,
                    thread_stop,
                )
            })?;

        Ok(Self {
            status,
            sources,
            active_sources,
            targets,
            a4af_limits,
            dead_sources,
            reputation,
            events,
            transfers,
            workers,
            shared,
            shared_generation,
            open_files,
            uploads,
            fair_uploads,
            credits,
            upload_stats,
            listen_addr,
            commands,
            stop,
            thread: Some(thread),
            listener_thread,
        })
    }

    pub fn status(&self) -> Ed2kStatus {
        lock(&self.status).clone()
    }

    /// Asks the thread to connect to another server.
    pub fn connect(&self, server: SocketAddr) -> io::Result<()> {
        self.send(Command::Connect(server))
    }

    /// Stops reconnecting until the next `connect`.
    pub fn disconnect(&self) -> io::Result<()> {
        self.send(Command::Disconnect)
    }

    /// Runs a search on the live connection and waits for the results.
    pub fn search(&self, query: &str, timeout: Duration) -> io::Result<Vec<SearchResultItem>> {
        let (reply, response) = mpsc::sync_channel(1);
        self.send(Command::Search {
            query: query.to_string(),
            reply,
        })?;
        match response.recv_timeout(timeout) {
            Ok(result) => result,
            Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, "search timed out")),
        }
    }

    /// Address of the incoming-upload listener, when enabled.
    pub fn listen_addr(&self) -> Option<SocketAddr> {
        self.listen_addr
    }

    /// Whether any download worker or active peer source is currently running.
    pub fn has_download_activity(&self) -> bool {
        !lock(&self.transfers).is_empty() || !lock(&self.active_sources).is_empty()
    }

    /// Whether any upload slot or queued block is active or waiting for service.
    pub fn has_upload_activity(&self) -> bool {
        let has_slots = {
            let uploads = lock(&self.uploads);
            !uploads.active().is_empty() || !uploads.waiting().is_empty()
        };
        has_slots || !lock(&self.fair_uploads).is_empty()
    }

    /// Registers a completed file for uploads (at `PRIORITY_NORMAL`).
    pub fn share_file(
        &self,
        file_hash: [u8; 16],
        name: impl Into<String>,
        size: u64,
        path: PathBuf,
    ) -> io::Result<()> {
        self.share_file_with_priority(file_hash, name, size, path, PRIORITY_NORMAL)
    }

    /// Registers a completed file for uploads with an explicit upload
    /// priority (`Constants.Priority` value, see [`SharedFile::priority`]).
    pub fn share_file_with_priority(
        &self,
        file_hash: [u8; 16],
        name: impl Into<String>,
        size: u64,
        path: PathBuf,
        priority: u8,
    ) -> io::Result<()> {
        self.share_file_with_hashes(file_hash, name, size, path, priority, Vec::new())
    }

    /// Registers a completed file for uploads, optionally seeding the
    /// per-part MD4 cache from `hash_file_parts`/`SharedFolders`.
    pub fn share_file_with_hashes(
        &self,
        file_hash: [u8; 16],
        name: impl Into<String>,
        size: u64,
        path: PathBuf,
        priority: u8,
        part_hashes: Vec<[u8; 16]>,
    ) -> io::Result<()> {
        let metadata = std::fs::metadata(&path)?;
        let size = if size == 0 { metadata.len() } else { size };
        let mut shared = SharedFile::new(file_hash, name, size, path);
        shared.priority = priority;
        if metadata.len() == size {
            shared.seed_part_hashes(part_hashes, metadata.len(), metadata.modified().ok());
        }
        lock(&self.shared).insert(file_hash, shared);
        self.shared_generation.fetch_add(1, Ordering::Release);
        self.open_files.invalidate(&file_hash);
        Ok(())
    }

    /// Registers a completed download for uploads, inheriting its
    /// `up_priority` as the shared file's upload priority.
    pub fn share_download(&self, download: &Download, path: PathBuf) -> io::Result<()> {
        let metadata = std::fs::metadata(&path)?;
        let mut shared = SharedFile::from_download(download, path);
        if shared.size == 0 {
            shared.size = metadata.len();
        }
        if metadata.len() == shared.size {
            shared.seed_part_hashes(
                download.chunk_hashes.clone(),
                metadata.len(),
                metadata.modified().ok(),
            );
        }
        let file_hash = shared.file_hash;
        lock(&self.shared).insert(file_hash, shared);
        self.shared_generation.fetch_add(1, Ordering::Release);
        self.open_files.invalidate(&file_hash);
        Ok(())
    }

    /// Updates the upload priority of a shared file. Returns whether the
    /// file was being shared.
    pub fn set_shared_priority(&self, file_hash: &[u8; 16], priority: u8) -> bool {
        match lock(&self.shared).get_mut(file_hash) {
            Some(shared) => {
                shared.priority = priority;
                true
            }
            None => false,
        }
    }

    /// Updates the comment/rating sent to peers for a shared file.
    pub fn set_shared_note(&self, file_hash: &[u8; 16], comment: &str, rating: u8) -> bool {
        match lock(&self.shared).get_mut(file_hash) {
            Some(shared) => {
                shared.comment = comment.to_string();
                shared.rating = rating.min(5);
                true
            }
            None => false,
        }
    }

    /// Stops sharing `file_hash`.
    pub fn unshare_file(&self, file_hash: &[u8; 16]) {
        if lock(&self.shared).remove(file_hash).is_some() {
            self.shared_generation.fetch_add(1, Ordering::Release);
            self.open_files.invalidate(file_hash);
        }
    }

    /// Shared files, sorted by name.
    pub fn shared_files(&self) -> Vec<SharedFile> {
        let mut files: Vec<SharedFile> = lock(&self.shared).values().cloned().collect();
        files.sort_by(|left, right| left.name.cmp(&right.name));
        files
    }

    /// Snapshot of the upload queue (waiting peers + active slots).
    pub fn uploads(&self) -> (Vec<UploadPeer>, Vec<UploadSlot>) {
        let queue = lock(&self.uploads);
        (queue.waiting().to_vec(), queue.active().to_vec())
    }

    /// Total bytes uploaded by this service.
    pub fn uploaded_bytes(&self) -> u64 {
        lock(&self.credits).uploaded
    }

    /// Snapshot of per-peer corruption reputation/bans.
    pub fn reputation_stats(&self) -> ReputationStats {
        lock(&self.reputation).stats(Instant::now())
    }

    /// Total bytes uploaded for one shared file.
    pub fn uploaded_for_file(&self, file_hash: &[u8; 16]) -> u64 {
        lock(&self.upload_stats).uploaded_for(file_hash)
    }

    /// Drains the progress events produced by the transfer workers.
    pub fn take_events(&self) -> Vec<TransferEvent> {
        std::mem::take(&mut *lock(&self.events))
    }

    /// Cancels the active transfer for `file_hash` (if any).
    pub fn cancel_transfer(&self, file_hash: &[u8; 16]) -> bool {
        match lock(&self.transfers).get(file_hash) {
            Some(flag) => {
                flag.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    /// Whether a transfer worker is currently registered for `file_hash`.
    pub fn is_transferring(&self, file_hash: &[u8; 16]) -> bool {
        lock(&self.transfers).contains_key(file_hash)
    }

    /// Starts a background download, merging `initial_sources` with the
    /// cached/server sources. `attempts` is how many times the source list
    /// is retried; between attempts the worker asks the server thread for
    /// fresh sources (`GetSources`) instead of reusing only the initial
    /// list. Returns how many peers were queued.
    pub fn download(
        &self,
        download: Download,
        part_path: PathBuf,
        initial_sources: Vec<Source>,
        attempts: usize,
    ) -> io::Result<usize> {
        self.download_with_options(download, part_path, initial_sources, attempts, false, None)
    }

    /// Starts a download and also asks the connected server for fresh
    /// sources even when initial (e.g. Kad) sources are supplied.
    pub fn download_with_server_sources(
        &self,
        download: Download,
        part_path: PathBuf,
        initial_sources: Vec<Source>,
        attempts: usize,
    ) -> io::Result<usize> {
        self.download_with_options(download, part_path, initial_sources, attempts, true, None)
    }

    /// Starts an eDonkey transfer writing through a hybrid shared store.
    pub fn download_hybrid(
        &self,
        download: Download,
        part_path: PathBuf,
        initial_sources: Vec<Source>,
        attempts: usize,
        shared: Arc<dyn SharedDownload>,
    ) -> io::Result<usize> {
        self.download_with_options(
            download,
            part_path,
            initial_sources,
            attempts,
            false,
            Some(shared),
        )
    }

    /// Hybrid variant that also asks the connected server for fresh sources.
    pub fn download_hybrid_with_server_sources(
        &self,
        download: Download,
        part_path: PathBuf,
        initial_sources: Vec<Source>,
        attempts: usize,
        shared: Arc<dyn SharedDownload>,
    ) -> io::Result<usize> {
        self.download_with_options(
            download,
            part_path,
            initial_sources,
            attempts,
            true,
            Some(shared),
        )
    }

    fn download_with_options(
        &self,
        download: Download,
        part_path: PathBuf,
        initial_sources: Vec<Source>,
        attempts: usize,
        lookup_server: bool,
        shared: Option<Arc<dyn SharedDownload>>,
    ) -> io::Result<usize> {
        let (reply, response) = mpsc::sync_channel(1);
        self.send(Command::Download {
            download,
            part_path,
            initial_sources,
            attempts,
            lookup_server,
            shared,
            reply,
        })?;
        match response.recv_timeout(Duration::from_secs(6)) {
            Ok(result) => result,
            Err(_) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "download request timed out",
            )),
        }
    }

    /// Cached sources for `file_hash` (last successful server reply).
    pub fn sources(&self, file_hash: &[u8; 16]) -> Vec<Source> {
        lock(&self.sources)
            .get(file_hash)
            .cloned()
            .unwrap_or_default()
    }

    /// Current failure count and remaining quarantine for a peer source of
    /// `file_hash`.
    pub fn source_health(
        &self,
        file_hash: &[u8; 16],
        ip: u32,
        port: u16,
    ) -> (u32, Option<Duration>) {
        let now = Instant::now();
        let mut dead = lock(&self.dead_sources);
        dead.purge_expired(now);
        (
            dead.failures(file_hash, ip, port, now),
            dead.remaining(file_hash, ip, port, now),
        )
    }

    /// Number of sources currently quarantined for `file_hash`.
    pub fn dead_source_count(&self, file_hash: &[u8; 16]) -> usize {
        let now = Instant::now();
        let mut dead = lock(&self.dead_sources);
        dead.purge_expired(now);
        dead.len_for_file(file_hash, now)
    }

    /// Time until the next quarantined source for `file_hash` expires.
    pub fn next_source_retry(&self, file_hash: &[u8; 16]) -> Option<Duration> {
        let now = Instant::now();
        let mut dead = lock(&self.dead_sources);
        dead.purge_expired(now);
        dead.next_expiry(file_hash, now)
            .map(|expiry| expiry.saturating_duration_since(now))
    }

    /// Source currently connected/downloading for `file_hash`, if any.
    pub fn active_source(&self, file_hash: &[u8; 16]) -> Option<Source> {
        lock(&self.active_sources)
            .get(file_hash)
            .and_then(|active| active.first())
            .map(|active| active.source)
    }

    /// Number of peer connections currently active for `file_hash`.
    pub fn active_peer_count(&self, file_hash: &[u8; 16]) -> usize {
        lock(&self.active_sources)
            .get(file_hash)
            .map_or(0, Vec::len)
    }

    /// Number of transfer targets currently registered for cross-file A4AF.
    pub fn active_transfer_target_count(&self) -> usize {
        lock(&self.targets).len()
    }

    /// A4AF swaps consumed by a peer address (`ip`, `port`).
    pub fn a4af_swaps_for(&self, ip: u32, port: u16) -> u8 {
        lock(&self.a4af_limits).swaps_for(ip, port)
    }

    /// `(downloading, connected)` peer counts for `file_hash`.
    pub fn peer_counts(&self, file_hash: &[u8; 16]) -> (u32, u32) {
        let active = lock(&self.active_sources);
        let Some(entries) = active.get(file_hash) else {
            return (0, 0);
        };
        let downloading = entries
            .iter()
            .filter(|entry| entry.connected && entry.downloading)
            .count() as u32;
        let connected = entries.iter().filter(|entry| entry.connected).count() as u32;
        (downloading, connected)
    }

    /// Asks the server for sources of `file_hash` and waits for the reply.
    pub fn request_sources(
        &self,
        file_hash: [u8; 16],
        timeout: Duration,
    ) -> io::Result<Vec<Source>> {
        let (reply, response) = mpsc::sync_channel(1);
        self.send(Command::Sources { file_hash, reply })?;
        match response.recv_timeout(timeout) {
            Ok(result) => result,
            Err(_) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "source request timed out",
            )),
        }
    }

    /// Asks the server for its server list (`GetServerList`) and waits
    /// for the `ServerList` reply.
    pub fn request_server_list(&self, timeout: Duration) -> io::Result<Vec<ServerListEntry>> {
        let (reply, response) = mpsc::sync_channel(1);
        self.send(Command::ServerList { reply })?;
        match response.recv_timeout(timeout) {
            Ok(result) => result,
            Err(_) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "server list request timed out",
            )),
        }
    }

    /// Asks the server for a callback address for LowID `client_id`
    /// (`CallBackRequest`, 0x1C) and waits for `CallBackRequested` (0x35).
    pub fn request_callback(
        &self,
        client_id: u32,
        timeout: Duration,
    ) -> io::Result<CallbackResponse> {
        let (reply, response) = mpsc::sync_channel(1);
        self.send(Command::Callback { client_id, reply })?;
        match response.recv_timeout(timeout) {
            Ok(result) => result,
            Err(_) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "callback request timed out",
            )),
        }
    }

    fn send(&self, command: Command) -> io::Result<()> {
        self.commands
            .send(command)
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "ed2k service stopped"))
    }
}

impl Drop for Ed2kService {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        for flag in lock(&self.transfers).values() {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(thread) = self.listener_thread.take() {
            let _ = thread.join();
        }
        // Persist any debounced upload counters before returning.
        lock(&self.upload_stats).flush();
        // Bound shutdown: workers may be blocked on a peer read (up to
        // `peer_read_timeout`). Give them a short grace period and detach
        // any straggler; their cancel flag is already set, so they stop
        // before the next block.
        let handles: Vec<JoinHandle<()>> = lock(&self.workers)
            .drain()
            .map(|(_, handle)| handle)
            .collect();
        let deadline = Instant::now() + Duration::from_secs(2);
        for handle in handles {
            join_until(handle, deadline);
        }
    }
}

fn join_until(handle: JoinHandle<()>, deadline: Instant) {
    while !handle.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    if handle.is_finished() {
        let _ = handle.join();
    }
}

/// Binds an incoming-upload listener, preferring a dual-stack IPv6/IPv4
/// wildcard socket (`[::]:port`) and falling back to IPv4 (`0.0.0.0:port`)
/// when IPv6 is unavailable or cannot be made dual-stack.
fn bind_upload_listener(port: u16) -> io::Result<TcpListener> {
    match bind_dual_stack_upload_listener(port) {
        Ok(listener) => Ok(listener),
        Err(v6_error) => {
            let v4 = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
            TcpListener::bind(v4).map_err(|v4_error| {
                io::Error::new(
                    v4_error.kind(),
                    format!("[::]:{port}: {v6_error}; 0.0.0.0:{port}: {v4_error}"),
                )
            })
        }
    }
}

fn bind_dual_stack_upload_listener(port: u16) -> io::Result<TcpListener> {
    let socket = socket2::Socket::new(
        socket2::Domain::IPV6,
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )?;
    socket.set_only_v6(false)?;
    socket.set_reuse_address(true)?;
    let addr = SocketAddr::from((Ipv6Addr::UNSPECIFIED, port));
    socket.bind(&addr.into())?;
    socket.listen(128)?;
    Ok(socket.into())
}

/// Normalizes IPv4-mapped IPv6 addresses (`::ffff:a.b.c.d`) to IPv4 so the
/// IPv4 IP filter and reputation table also apply to IPv4 peers accepted by
/// the dual-stack listener.
fn normalize_peer_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map(IpAddr::V4)
            .unwrap_or(IpAddr::V6(v6)),
        v4 => v4,
    }
}

fn normalize_peer_addr(addr: SocketAddr) -> SocketAddr {
    SocketAddr::new(normalize_peer_ip(addr.ip()), addr.port())
}

#[allow(clippy::too_many_arguments)]
fn upload_listener(
    listener: TcpListener,
    stop: Arc<AtomicBool>,
    config: Ed2kConfig,
    shared: Arc<Mutex<HashMap<[u8; 16], SharedFile>>>,
    shared_generation: Arc<AtomicU64>,
    open_files: Arc<SharedOpenFileCache>,
    sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    uploads: Arc<Mutex<UploadQueue>>,
    fair_uploads: Arc<Mutex<UploadFairQueue>>,
    credits: Arc<Mutex<CreditLedger>>,
    upload_stats: Arc<Mutex<UploadStats>>,
    reputation: Arc<Mutex<PeerReputation>>,
) {
    while !stop.load(Ordering::Relaxed) {
        lock(&upload_stats).flush_if_due(Instant::now());
        match listener.accept() {
            Ok((stream, _)) => {
                let config = config.clone();
                let shared = Arc::clone(&shared);
                let shared_generation = Arc::clone(&shared_generation);
                let open_files = Arc::clone(&open_files);
                let sources = Arc::clone(&sources);
                let uploads = Arc::clone(&uploads);
                let fair_uploads = Arc::clone(&fair_uploads);
                let credits = Arc::clone(&credits);
                let upload_stats = Arc::clone(&upload_stats);
                let reputation = Arc::clone(&reputation);
                let _ = thread::Builder::new()
                    .name("lphant-ed2k-upload".to_string())
                    .spawn(move || {
                        handle_upload_peer(
                            stream,
                            &config,
                            &shared,
                            &shared_generation,
                            &open_files,
                            &sources,
                            &uploads,
                            &fair_uploads,
                            &credits,
                            &upload_stats,
                            &reputation,
                        )
                    });
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn no_file_packet(file_hash: [u8; 16]) -> Packet {
    Packet::new(
        ClientCommand::FileRequestAnswerNoFile as u8,
        file_hash.to_vec(),
    )
}

fn send_file_description(
    connection: &mut Connection,
    shared: &SharedFile,
    comments_version: u32,
) -> io::Result<()> {
    if comments_version >= 1 && (shared.rating > 0 || !shared.comment.is_empty()) {
        connection.send(&file_description_packet(shared.rating, &shared.comment))?;
    }
    Ok(())
}

fn file_name_answer_packet(shared: &SharedFile) -> Packet {
    let mut payload = shared.file_hash.to_vec();
    let mut bytes = shared.name.as_bytes();
    if bytes.len() > u16::MAX as usize {
        bytes = &bytes[..u16::MAX as usize];
    }
    payload.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
    payload.extend_from_slice(bytes);
    Packet::new(ClientCommand::FileRequestAnswer as u8, payload)
}

fn hashset_answer_packet_with_cache(
    shared: &SharedFile,
) -> io::Result<(Packet, Option<SharedPartHashCache>)> {
    let mut payload = shared.file_hash.to_vec();
    if shared.size <= PART_SIZE {
        payload.extend_from_slice(&0u16.to_le_bytes());
        return Ok((
            Packet::new(ClientCommand::HashSetAnswer as u8, payload),
            None,
        ));
    }
    let before = fs::metadata(&shared.path)?;
    let (hashes, cache) = match shared.cached_part_hashes(&before) {
        Some(hashes) => (hashes, None),
        None => {
            let result = lphant_core::ed2k::hash_file_parts(&shared.path)?;
            let after = fs::metadata(&shared.path)?;
            let hashes: Arc<[[u8; 16]]> = Arc::from(result.part_hashes);
            let cache = (after.len() == before.len()
                && after.modified().ok() == before.modified().ok())
            .then(|| SharedPartHashCache {
                path: shared.path.clone(),
                shared_size: shared.size,
                file_size: after.len(),
                modified: after.modified().ok(),
                hashes: Arc::clone(&hashes),
            });
            (hashes, cache)
        }
    };
    if hashes.len() > u16::MAX as usize {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file has too many eDonkey parts for a hashset",
        ));
    }
    payload.extend_from_slice(&(hashes.len() as u16).to_le_bytes());
    for hash in hashes.iter() {
        payload.extend_from_slice(hash);
    }
    Ok((
        Packet::new(ClientCommand::HashSetAnswer as u8, payload),
        cache,
    ))
}

#[cfg(test)]
fn hashset_answer_packet(shared: &SharedFile) -> io::Result<Packet> {
    Ok(hashset_answer_packet_with_cache(shared)?.0)
}

#[allow(clippy::too_many_arguments)]
fn handle_upload_peer(
    stream: std::net::TcpStream,
    config: &Ed2kConfig,
    shared: &Mutex<HashMap<[u8; 16], SharedFile>>,
    shared_generation: &AtomicU64,
    open_files: &SharedOpenFileCache,
    sources: &Mutex<HashMap<[u8; 16], Vec<Source>>>,
    uploads: &Mutex<UploadQueue>,
    fair_uploads: &Mutex<UploadFairQueue>,
    credits: &Mutex<CreditLedger>,
    upload_stats: &Mutex<UploadStats>,
    reputation: &Mutex<PeerReputation>,
) {
    if let Ok(address) = stream.peer_addr() {
        let address = normalize_peer_addr(address);
        if address_blocked(&config.ip_filter, address.ip()) {
            return;
        }
        if let IpAddr::V4(ip) = address.ip() {
            if lock(reputation).is_banned(u32::from_le_bytes(ip.octets()), Instant::now()) {
                return;
            }
        }
    }
    let mut connection = Connection::from_stream(stream);
    connection.set_rate_limiters(
        config.download_limiter.clone(),
        config.upload_limiter.clone(),
    );
    let _ = connection.set_read_timeout(Some(UPLOAD_IDLE_TIMEOUT));

    let hello = match connection.recv() {
        Ok(packet) if packet.command == ClientCommand::Hello as u8 => {
            match HelloInfo::parse(&packet.payload, false) {
                Ok(hello) => hello,
                Err(_) => return,
            }
        }
        _ => return,
    };

    let answer = ClientHello {
        user_hash: config.user_hash,
        user_id: 0,
        tcp_port: config.tcp_port,
        user_name: config.nick.clone(),
        udp_port: 0,
        server_ip: 0,
        server_port: 0,
        response: true,
    };
    if connection.send(&answer.to_packet()).is_err() {
        return;
    }

    let user_hash = hello.user_hash;
    let requester_exchange_version = hello.source_exchange_version();
    let requester_comments_version = hello.comments_version();
    let requester_id = hello.user_id;
    let requester_port = hello.tcp_port;
    let user_name = hello
        .tags
        .iter()
        .find_map(|tag| match (&tag.id, &tag.value) {
            (TagId::Id(1), TagValue::String(name)) => Some(name.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "peer".to_string());
    let mut requested: Option<[u8; 16]> = None;
    let mut read_scratch = Vec::with_capacity(BLOCK_SIZE as usize);

    loop {
        let next_block = { lock(fair_uploads).try_next_block(&user_hash) };
        if let Some(block) = next_block {
            let generation = shared_generation.load(Ordering::Acquire);
            let open = open_files.acquire(&block.file_hash, generation, || {
                let guard = lock(shared);
                guard
                    .get(&block.file_hash)
                    .map(|entry| (entry.path.clone(), entry.size))
            });
            let result = match open {
                Ok(Some(shared_file)) => upload_block_to_peer_cached(
                    &mut connection,
                    uploads,
                    credits,
                    &user_hash,
                    &shared_file,
                    block,
                    &mut read_scratch,
                ),
                Ok(None) => Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "shared upload file is no longer registered",
                )),
                Err(error) => Err(error),
            };
            match result {
                Ok(sent) => {
                    lock(fair_uploads).complete_block(&user_hash);
                    if sent > 0 {
                        let mut stats = lock(upload_stats);
                        stats.add(block.file_hash, sent);
                        stats.flush_if_due(Instant::now());
                    }
                }
                Err(_) => break,
            }
        }

        let pending = lock(fair_uploads).has_pending(&user_hash);
        let timeout = if pending {
            UPLOAD_POLL_INTERVAL
        } else {
            UPLOAD_IDLE_TIMEOUT
        };
        if connection.set_read_timeout(Some(timeout)).is_err() {
            break;
        }
        let packet = match connection.recv() {
            Ok(packet) => packet,
            Err(error) if is_timeout(&error) => continue,
            Err(_) => break,
        };

        if packet.protocol == ProtocolType::EMule
            && packet.command == ClientCommandExt::SourcesRequest as u8
        {
            if requester_exchange_version >= 1 {
                if let Ok(request) = SourcesRequest::parse(&packet.payload) {
                    let mut list = lock(sources)
                        .get(&request.file_hash)
                        .cloned()
                        .unwrap_or_default();
                    list.retain(|source| {
                        valid_peer_source(source)
                            && !(source.ip == requester_id && source.port == requester_port)
                    });
                    list.truncate(MAX_SOURCE_EXCHANGE_SOURCES);
                    if !list.is_empty() {
                        let response = SourcesResult {
                            file_hash: request.file_hash,
                            sources: list,
                        };
                        if connection
                            .send(&response.to_packet(requester_exchange_version))
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            }
            continue;
        }
        let parts_request = if packet.command == ClientCommand::RequestParts as u8 {
            BlockRequest::parse(&packet.payload).ok().map(|request| {
                (
                    request.file_hash,
                    request
                        .blocks
                        .into_iter()
                        .map(|(start, end)| (start as u64, end as u64))
                        .collect::<Vec<_>>(),
                )
            })
        } else if packet.protocol == ProtocolType::EMule
            && packet.command == ClientCommandExt::RequestPartsI64 as u8
        {
            BlockRequestI64::parse(&packet.payload)
                .ok()
                .map(|request| (request.file_hash, request.blocks))
        } else {
            None
        };
        if let Some((request_hash, blocks)) = parts_request {
            let file_hash = requested.unwrap_or(request_hash);
            let Some(shared_file) = lock(shared).get(&file_hash).cloned() else {
                break;
            };
            let enqueued =
                lock(fair_uploads).enqueue(&user_hash, file_hash, shared_file.size, &blocks);
            if enqueued.is_err() {
                break;
            }
            {
                let mut uploads = lock(uploads);
                uploads.enqueue_with_priority(
                    UploadPeer::new(user_hash, user_name.clone(), shared_file.size)
                        .with_file_hash(shared_file.file_hash),
                    shared_file.priority,
                );
                uploads.grant_next();
            }
            continue;
        }
        match ClientCommand::from_u8(packet.command) {
            Some(ClientCommand::SetRequestFileID) => {
                let Ok(set) = SetRequestFileId::parse(&packet.payload) else {
                    break;
                };
                if lock(shared).contains_key(&set.file_hash) {
                    requested = Some(set.file_hash);
                    let status = FileStatus {
                        file_hash: Some(set.file_hash),
                        chunks: Vec::new(),
                    };
                    if connection
                        .send(&status.to_packet(ClientCommand::FileState as u8))
                        .is_err()
                    {
                        break;
                    }
                } else if connection.send(&no_file_packet(set.file_hash)).is_err() {
                    break;
                }
            }
            Some(ClientCommand::FileRequest) => {
                if packet.payload.len() < 16 {
                    break;
                }
                let mut file_hash = [0u8; 16];
                file_hash.copy_from_slice(&packet.payload[..16]);
                if let Some(shared_file) = lock(shared).get(&file_hash).cloned() {
                    if connection
                        .send(&file_name_answer_packet(&shared_file))
                        .is_err()
                    {
                        break;
                    }
                    if send_file_description(
                        &mut connection,
                        &shared_file,
                        requester_comments_version,
                    )
                    .is_err()
                    {
                        break;
                    }
                } else if connection.send(&no_file_packet(file_hash)).is_err() {
                    break;
                }
            }
            Some(ClientCommand::HashSetRequest) => {
                if packet.payload.len() != 16 {
                    break;
                }
                let mut file_hash = [0u8; 16];
                file_hash.copy_from_slice(&packet.payload);
                let shared_file = { lock(shared).get(&file_hash).cloned() };
                if let Some(shared_file) = shared_file {
                    let Ok((answer, cache)) = hashset_answer_packet_with_cache(&shared_file) else {
                        break;
                    };
                    if let Some(cache) = cache {
                        let mut guard = lock(shared);
                        if let Some(entry) = guard.get_mut(&file_hash) {
                            if entry.path == shared_file.path && entry.size == shared_file.size {
                                entry.part_hashes = Some(cache);
                            }
                        }
                    }
                    if connection.send(&answer).is_err() {
                        break;
                    }
                } else if connection.send(&no_file_packet(file_hash)).is_err() {
                    break;
                }
            }
            Some(ClientCommand::StartUploadRequest) => {
                let Ok(start) = StartUploadRequest::parse(&packet.payload) else {
                    break;
                };
                let Some(shared_file) = lock(shared).get(&start.file_hash).cloned() else {
                    let _ = connection.send(&no_file_packet(start.file_hash));
                    break;
                };
                requested = Some(start.file_hash);
                if connection.send(&AcceptUploadRequest.to_packet()).is_err() {
                    break;
                }
                if send_file_description(&mut connection, &shared_file, requester_comments_version)
                    .is_err()
                {
                    break;
                }
            }
            Some(ClientCommand::CancelTransfer) => break,
            _ => {}
        }
    }

    lock(fair_uploads).cancel(&user_hash);
    lock(uploads).complete(&user_hash);
}

#[allow(clippy::too_many_arguments)]
fn run(
    config: Ed2kConfig,
    status: Arc<Mutex<Ed2kStatus>>,
    sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>>,
    targets: TargetRegistry,
    a4af_limits: Arc<Mutex<A4afPeerLimit>>,
    dead_sources: Arc<Mutex<DeadSources>>,
    reputation: Arc<Mutex<PeerReputation>>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    transfers: Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    workers: Arc<Mutex<HashMap<[u8; 16], JoinHandle<()>>>>,
    shared: Arc<Mutex<HashMap<[u8; 16], SharedFile>>>,
    shared_generation: Arc<AtomicU64>,
    commands: Receiver<Command>,
    worker_commands: Sender<Command>,
    stop: Arc<AtomicBool>,
) {
    let mut server = config.server;
    let mut wanted = true;
    let mut low_id_retry = LowIdRetryHelper::new(0, config.tcp_port, config.udp_port);

    while !stop.load(Ordering::Relaxed) {
        if !wanted {
            match commands.recv_timeout(Duration::from_millis(200)) {
                Ok(Command::Connect(address)) => {
                    server = address;
                    wanted = true;
                }
                Ok(Command::Disconnect) => {}
                Ok(Command::Search { reply, .. }) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::Sources { reply, .. }) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::ServerList { reply }) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::Callback { reply, .. }) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::Download { reply, .. }) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            continue;
        }

        if address_blocked(&config.ip_filter, server.ip()) {
            update(&status, |status| {
                status.connected = false;
                status.client_id = None;
                status.last_error = Some(format!("server {server} blocked by IP filter"));
            });
            wait_before_retry(&config, &commands, &stop, &status, &mut server, &mut wanted);
            continue;
        }
        let connection = ServerConnection::connect(server).and_then(|mut connection| {
            connection.set_read_timeout(Some(Duration::from_millis(100)))?;
            connection.set_write_timeout(Some(Duration::from_secs(5)))?;
            connection.login(&LoginRequest::new(
                config.user_hash,
                0,
                config.tcp_port,
                &config.nick,
            ))?;
            Ok(connection)
        });

        let mut connection = match connection {
            Ok(connection) => connection,
            Err(error) => {
                update(&status, |status| {
                    status.connected = false;
                    status.client_id = None;
                    status.server_tcp_flags = 0;
                    status.offered_files = 0;
                    status.last_error = Some(format!("connect {server}: {error}"));
                });
                wait_before_retry(&config, &commands, &stop, &status, &mut server, &mut wanted);
                continue;
            }
        };

        update(&status, |status| {
            status.server = Some(server);
            status.connected = true;
            status.server_tcp_flags = 0;
            status.offered_files = 0;
            status.last_error = None;
        });

        let reason = session_loop(
            &mut connection,
            &status,
            &sources,
            &active_sources,
            &targets,
            &a4af_limits,
            &dead_sources,
            &reputation,
            &events,
            &transfers,
            &workers,
            &shared,
            &shared_generation,
            &config,
            &commands,
            &worker_commands,
            &stop,
            &mut server,
            &mut wanted,
            &mut low_id_retry,
        );
        update(&status, |status| {
            status.connected = false;
            status.client_id = None;
            status.high_id = false;
            status.server_tcp_flags = 0;
            status.offered_files = 0;
            if let Some(error) = reason {
                status.last_error = Some(error);
            }
        });
        if !wanted {
            continue;
        }
        wait_before_retry(&config, &commands, &stop, &status, &mut server, &mut wanted);
    }
}

fn wait_before_retry(
    config: &Ed2kConfig,
    commands: &Receiver<Command>,
    stop: &AtomicBool,
    status: &Mutex<Ed2kStatus>,
    server: &mut SocketAddr,
    wanted: &mut bool,
) {
    let deadline = Instant::now() + config.reconnect_delay;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if stop.load(Ordering::Relaxed) {
            return;
        }
        if remaining.is_zero() {
            break;
        }
        match commands.recv_timeout(remaining.min(Duration::from_millis(200))) {
            Ok(Command::Connect(address)) => {
                *server = address;
                *wanted = true;
                return;
            }
            Ok(Command::Disconnect) => {
                *wanted = false;
                return;
            }
            Ok(Command::Search { reply, .. }) => {
                let _ = reply.send(Err(not_connected()));
            }
            Ok(Command::Sources { reply, .. }) => {
                let _ = reply.send(Err(not_connected()));
            }
            Ok(Command::ServerList { reply }) => {
                let _ = reply.send(Err(not_connected()));
            }
            Ok(Command::Callback { reply, .. }) => {
                let _ = reply.send(Err(not_connected()));
            }
            Ok(Command::Download { reply, .. }) => {
                let _ = reply.send(Err(not_connected()));
            }
            Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                *wanted = false;
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    update(status, |status| status.reconnects += 1);
}

#[allow(clippy::too_many_arguments)]
fn session_loop(
    connection: &mut ServerConnection,
    status: &Mutex<Ed2kStatus>,
    sources: &Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    active_sources: &Arc<Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>>,
    targets: &TargetRegistry,
    a4af_limits: &Arc<Mutex<A4afPeerLimit>>,
    dead_sources: &Arc<Mutex<DeadSources>>,
    reputation: &Arc<Mutex<PeerReputation>>,
    events: &Arc<Mutex<Vec<TransferEvent>>>,
    transfers: &Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    workers: &Arc<Mutex<HashMap<[u8; 16], JoinHandle<()>>>>,
    shared: &Arc<Mutex<HashMap<[u8; 16], SharedFile>>>,
    shared_generation: &Arc<AtomicU64>,
    config: &Ed2kConfig,
    commands: &Receiver<Command>,
    worker_commands: &Sender<Command>,
    stop: &AtomicBool,
    server: &mut SocketAddr,
    wanted: &mut bool,
    low_id_retry: &mut LowIdRetryHelper,
) -> Option<String> {
    let mut offer_state = OfferFilesState::default();
    loop {
        if stop.load(Ordering::Relaxed) {
            return None;
        }

        while let Ok(command) = commands.try_recv() {
            match command {
                Command::Connect(address) => {
                    *server = address;
                    return None;
                }
                Command::Disconnect => {
                    *wanted = false;
                    return None;
                }
                Command::Shutdown => {
                    *wanted = false;
                    return None;
                }
                Command::Search { query, reply } => {
                    let result = run_search(connection, status, &query, stop, low_id_retry, config);
                    let retry = result.as_ref().err().is_some_and(is_low_id_retry_error);
                    let _ = reply.send(result);
                    if retry {
                        return Some("retrying connection after low ID".to_string());
                    }
                }
                Command::Sources { file_hash, reply } => {
                    let result =
                        run_sources(connection, status, &file_hash, stop, low_id_retry, config);
                    let retry = result.as_ref().err().is_some_and(is_low_id_retry_error);
                    let result = result.map(|found| {
                        ingest_known_sources(
                            sources,
                            file_hash,
                            found,
                            config.max_sources_per_file,
                            dead_sources,
                            config.ip_filter.as_ref(),
                            Instant::now(),
                        )
                    });
                    let _ = reply.send(result);
                    if retry {
                        return Some("retrying connection after low ID".to_string());
                    }
                }
                Command::ServerList { reply } => {
                    let result = run_server_list(connection, status, stop, low_id_retry, config);
                    let retry = result.as_ref().err().is_some_and(is_low_id_retry_error);
                    let _ = reply.send(result);
                    if retry {
                        return Some("retrying connection after low ID".to_string());
                    }
                }
                Command::Callback { client_id, reply } => {
                    let result =
                        run_callback(connection, status, client_id, stop, low_id_retry, config);
                    let retry = result.as_ref().err().is_some_and(is_low_id_retry_error);
                    let _ = reply.send(result);
                    if retry {
                        return Some("retrying connection after low ID".to_string());
                    }
                }
                Command::Download {
                    download,
                    part_path,
                    initial_sources,
                    attempts,
                    lookup_server,
                    shared,
                    reply,
                } => {
                    let file_hash = download.file_hash;
                    let now = Instant::now();
                    let mut peers = initial_sources;
                    peers.extend(lock(sources).get(&file_hash).cloned().unwrap_or_default());
                    dedupe_sources(&mut peers);
                    if peers.is_empty() || lookup_server {
                        match run_sources(
                            connection,
                            status,
                            &file_hash,
                            stop,
                            low_id_retry,
                            config,
                        ) {
                            Ok(found) => {
                                let live = ingest_known_sources(
                                    sources,
                                    file_hash,
                                    found,
                                    config.max_sources_per_file,
                                    dead_sources,
                                    config.ip_filter.as_ref(),
                                    now,
                                );
                                peers.extend(live);
                            }
                            Err(error) => {
                                if peers.is_empty() {
                                    let retry = is_low_id_retry_error(&error);
                                    let _ = reply.send(Err(error));
                                    if retry {
                                        return Some(
                                            "retrying connection after low ID".to_string(),
                                        );
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    dedupe_sources(&mut peers);
                    filter_dead_sources(
                        &file_hash,
                        &mut peers,
                        dead_sources,
                        config.ip_filter.as_ref(),
                        now,
                    );
                    if config.max_sources_per_file > 0 {
                        peers.truncate(config.max_sources_per_file);
                    }
                    let count = peers.len();
                    if count > 0 {
                        let cancel = Arc::new(AtomicBool::new(false));
                        {
                            let mut active = lock(transfers);
                            if let Some(previous) = active.insert(file_hash, Arc::clone(&cancel)) {
                                previous.store(true, Ordering::Relaxed);
                            }
                        }
                        let worker_events = Arc::clone(events);
                        let worker_active_sources = Arc::clone(active_sources);
                        let worker_targets = Arc::clone(targets);
                        let worker_a4af_limits = Arc::clone(a4af_limits);
                        let worker_dead_sources = Arc::clone(dead_sources);
                        let worker_reputation = Arc::clone(reputation);
                        let worker_transfers = Arc::clone(transfers);
                        let worker_known_sources = Arc::clone(sources);
                        let worker_commands = worker_commands.clone();
                        let read_timeout = config.peer_read_timeout;
                        let connect_timeout = config.peer_connect_timeout;
                        let retry_delay = config.retry_delay;
                        let download_limiter = config.download_limiter.clone();
                        let upload_limiter = config.upload_limiter.clone();
                        let write_limiter = config.write_limiter.clone();
                        let preallocate_files = config.preallocate_files;
                        let max_sources_per_file = config.max_sources_per_file;
                        let ip_filter = config.ip_filter.clone();
                        let client_id = lock(status).client_id.unwrap_or(0);
                        let (server_ip, server_port) = match config.server {
                            SocketAddr::V4(address) => {
                                (u32::from_le_bytes(address.ip().octets()), address.port())
                            }
                            SocketAddr::V6(_) => (0, 0),
                        };
                        let user_hash = if config.user_hash == [0u8; 16] {
                            md4(b"lphant-engine")
                        } else {
                            config.user_hash
                        };
                        let hello = ClientHello {
                            user_hash,
                            user_id: client_id,
                            tcp_port: config.tcp_port,
                            user_name: config.nick.clone(),
                            udp_port: config.udp_port,
                            server_ip,
                            server_port,
                            response: false,
                        };
                        let handle = thread::Builder::new()
                            .name(format!("lphant-transfer-{}", hex(&file_hash)))
                            .spawn(move || {
                                transfer_worker(
                                    download,
                                    part_path,
                                    peers,
                                    attempts,
                                    hello,
                                    cancel,
                                    worker_events,
                                    worker_active_sources,
                                    worker_targets,
                                    worker_a4af_limits,
                                    worker_dead_sources,
                                    worker_reputation,
                                    worker_transfers,
                                    worker_known_sources,
                                    worker_commands,
                                    read_timeout,
                                    connect_timeout,
                                    retry_delay,
                                    download_limiter,
                                    upload_limiter,
                                    write_limiter,
                                    preallocate_files,
                                    max_sources_per_file,
                                    shared,
                                    ip_filter,
                                )
                            })
                            .ok();
                        if let Some(handle) = handle {
                            let mut workers = lock(workers);
                            if let Some(previous) = workers.insert(file_hash, handle) {
                                // A finished handle joins instantly; a live
                                // one is detached after a short grace.
                                join_until(previous, Instant::now() + Duration::from_millis(500));
                            }
                        }
                    }
                    let _ = reply.send(Ok(count));
                }
            }
        }

        match connection.recv() {
            Ok(packet) => {
                if handle_packet(
                    packet.command,
                    &packet.payload,
                    status,
                    low_id_retry,
                    config,
                ) {
                    return Some("retrying connection after low ID".to_string());
                }
            }
            Err(error) if is_timeout(&error) => {}
            Err(error) => return Some(format!("connection {server}: {error}")),
        }
        if let Err(error) = publish_shared_files_if_due(
            connection,
            status,
            shared,
            shared_generation,
            config.tcp_port,
            &mut offer_state,
        ) {
            return Some(format!("offer files to {server}: {error}"));
        }
    }
}

fn run_search(
    connection: &mut ServerConnection,
    status: &Mutex<Ed2kStatus>,
    query: &str,
    stop: &AtomicBool,
    low_id_retry: &mut LowIdRetryHelper,
    config: &Ed2kConfig,
) -> io::Result<Vec<SearchResultItem>> {
    connection.search(query)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut items = Vec::new();
    let mut idle_deadline = None;

    while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        if let Some(idle) = idle_deadline {
            if Instant::now() >= idle {
                return Ok(items);
            }
        }
        match connection.recv() {
            Ok(packet) => match ServerCommand::from_u8(packet.command) {
                Some(ServerCommand::SearchResult) => {
                    let count = packet
                        .payload
                        .get(..4)
                        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
                        .unwrap_or(0);
                    items.extend(SearchResultItem::parse_all(&packet.payload)?);
                    if count == 0 {
                        return Ok(items);
                    }
                    idle_deadline = Some(Instant::now() + Duration::from_millis(300));
                }
                Some(ServerCommand::IDChange) | Some(ServerCommand::ServerIdent)
                    if handle_packet(
                        packet.command,
                        &packet.payload,
                        status,
                        low_id_retry,
                        config,
                    ) =>
                {
                    return Err(low_id_retry_error());
                }
                _ => {}
            },
            Err(error) if is_timeout(&error) => {
                if idle_deadline.is_some_and(|idle| Instant::now() >= idle) {
                    return Ok(items);
                }
            }
            Err(error) => return Err(error),
        }
    }
    if items.is_empty() {
        Err(io::Error::new(io::ErrorKind::TimedOut, "search timed out"))
    } else {
        Ok(items)
    }
}

fn run_sources(
    connection: &mut ServerConnection,
    status: &Mutex<Ed2kStatus>,
    file_hash: &[u8; 16],
    stop: &AtomicBool,
    low_id_retry: &mut LowIdRetryHelper,
    config: &Ed2kConfig,
) -> io::Result<Vec<Source>> {
    connection.get_sources_obfuscated(file_hash)?;
    let start = Instant::now();
    let deadline = start + Duration::from_secs(4);
    let mut plain_sent = false;
    let mut sources = Vec::new();
    while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        if !plain_sent && start.elapsed() >= Duration::from_millis(500) {
            connection.get_sources(file_hash)?;
            plain_sent = true;
        }
        match connection.recv() {
            Ok(packet) => match ServerCommand::from_u8(packet.command) {
                Some(ServerCommand::FoundSources) | Some(ServerCommand::FoundSourcesObfu) => {
                    let parsed = if packet.command == ServerCommand::FoundSourcesObfu as u8 {
                        parse_found_sources_obfuscated(&packet.payload)?
                    } else {
                        parse_found_sources(&packet.payload)?
                    };
                    for entry in parsed {
                        if entry.file_hash == *file_hash {
                            sources.extend(entry.sources);
                        }
                    }
                    if !sources.is_empty() {
                        return Ok(sources);
                    }
                }
                Some(ServerCommand::IDChange) | Some(ServerCommand::ServerIdent)
                    if handle_packet(
                        packet.command,
                        &packet.payload,
                        status,
                        low_id_retry,
                        config,
                    ) =>
                {
                    return Err(low_id_retry_error());
                }
                _ => {}
            },
            Err(error) if is_timeout(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(sources)
}

fn run_server_list(
    connection: &mut ServerConnection,
    status: &Mutex<Ed2kStatus>,
    stop: &AtomicBool,
    low_id_retry: &mut LowIdRetryHelper,
    config: &Ed2kConfig,
) -> io::Result<Vec<ServerListEntry>> {
    connection.get_server_list()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        match connection.recv() {
            Ok(packet) => match ServerCommand::from_u8(packet.command) {
                Some(ServerCommand::ServerList) => {
                    return parse_server_list(&packet.payload);
                }
                Some(ServerCommand::IDChange) | Some(ServerCommand::ServerIdent)
                    if handle_packet(
                        packet.command,
                        &packet.payload,
                        status,
                        low_id_retry,
                        config,
                    ) =>
                {
                    return Err(low_id_retry_error());
                }
                _ => {}
            },
            Err(error) if is_timeout(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "server list timed out",
    ))
}

#[allow(clippy::too_many_arguments)]
fn run_callback(
    connection: &mut ServerConnection,
    status: &Mutex<Ed2kStatus>,
    client_id: u32,
    stop: &AtomicBool,
    low_id_retry: &mut LowIdRetryHelper,
    config: &Ed2kConfig,
) -> io::Result<CallbackResponse> {
    connection.request_callback(client_id)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        match connection.recv() {
            Ok(packet) => match ServerCommand::from_u8(packet.command) {
                Some(ServerCommand::CallBackRequested) => {
                    return CallbackResponse::parse(&packet.payload);
                }
                Some(ServerCommand::IDChange) | Some(ServerCommand::ServerIdent)
                    if handle_packet(
                        packet.command,
                        &packet.payload,
                        status,
                        low_id_retry,
                        config,
                    ) =>
                {
                    return Err(low_id_retry_error());
                }
                _ => {}
            },
            Err(error) if is_timeout(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "callback timed out",
    ))
}

fn valid_peer_source(source: &Source) -> bool {
    let octets = source.ip.to_le_bytes();
    source.port != 0 && octets[0] != 0 && octets[0] < 224 && octets[3] != 0
}

fn dedupe_sources(sources: &mut Vec<Source>) {
    let mut seen = std::collections::HashSet::new();
    sources.retain(|source| valid_peer_source(source) && seen.insert((source.ip, source.port)));
}

/// Fresh sources first, then any previous source not already present.
fn merge_sources(fresh: Vec<Source>, existing: Vec<Source>) -> Vec<Source> {
    let mut merged = fresh;
    merged.extend(existing);
    dedupe_sources(&mut merged);
    merged
}

/// Asks the server thread for fresh sources through the command channel;
/// the server thread answers with `GetSources`. Returns `None` when the
/// request cannot be sent, the server is not connected, it times out, or
/// the transfer is cancelled while waiting.
fn refresh_sources(
    commands: &Sender<Command>,
    file_hash: &[u8; 16],
    cancel: &AtomicBool,
) -> Option<Vec<Source>> {
    let (reply, response) = mpsc::sync_channel(1);
    commands
        .send(Command::Sources {
            file_hash: *file_hash,
            reply,
        })
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        match response.recv_timeout(Duration::from_millis(50)) {
            Ok(Ok(found)) => return Some(found),
            Ok(Err(_)) => return None,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if Instant::now() >= deadline {
                    return None;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn parse_upload_hash(text: &str) -> Option<[u8; 16]> {
    let bytes = text.as_bytes();
    if bytes.len() != 32 {
        return None;
    }
    let nibble = |byte: u8| -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    };
    let mut out = [0u8; 16];
    for index in 0..16 {
        let high = nibble(bytes[index * 2])?;
        let low = nibble(bytes[index * 2 + 1])?;
        out[index] = (high << 4) | low;
    }
    Some(out)
}

/// Minimum interval between debounced `uploaded.stats` writes.
const UPLOAD_STATS_FLUSH_INTERVAL: Duration = Duration::from_secs(1);

/// In-memory per-file upload counters persisted with a debounce.
struct UploadStats {
    path: Option<PathBuf>,
    counters: HashMap<[u8; 16], u64>,
    dirty: bool,
    last_save: Instant,
    flush_interval: Duration,
}

impl UploadStats {
    fn new(path: Option<PathBuf>, flush_interval: Duration) -> Self {
        let counters = path.as_deref().map(load_upload_stats).unwrap_or_default();
        Self {
            path,
            counters,
            dirty: false,
            last_save: Instant::now(),
            flush_interval,
        }
    }

    fn add(&mut self, file_hash: [u8; 16], bytes: u64) {
        if bytes == 0 {
            return;
        }
        let entry = self.counters.entry(file_hash).or_insert(0);
        *entry = entry.saturating_add(bytes);
        if self.path.is_some() {
            self.dirty = true;
        }
    }

    fn uploaded_for(&self, file_hash: &[u8; 16]) -> u64 {
        self.counters.get(file_hash).copied().unwrap_or(0)
    }

    fn flush_if_due(&mut self, now: Instant) {
        if !self.dirty || now.saturating_duration_since(self.last_save) < self.flush_interval {
            return;
        }
        self.flush_at(now);
    }

    fn flush(&mut self) {
        self.flush_at(Instant::now());
    }

    fn flush_at(&mut self, now: Instant) {
        if !self.dirty {
            return;
        }
        let Some(path) = self.path.as_deref() else {
            self.dirty = false;
            return;
        };
        if save_upload_stats(path, &self.counters).is_ok() {
            self.dirty = false;
        }
        self.last_save = now;
    }
}

fn load_upload_stats(path: &Path) -> HashMap<[u8; 16], u64> {
    let Ok(text) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut counters = HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next().and_then(parse_upload_hash) else {
            continue;
        };
        let Some(count) = parts.next().and_then(|value| value.parse::<u64>().ok()) else {
            continue;
        };
        counters.insert(hash, count);
    }
    counters
}

fn save_upload_stats(path: &Path, counters: &HashMap<[u8; 16], u64>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut lines: Vec<String> = counters
        .iter()
        .map(|(hash, count)| format!("{} {count}", hex(hash)))
        .collect();
    lines.sort();
    let mut body = lines.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn push_event(events: &Mutex<Vec<TransferEvent>>, event: TransferEvent) {
    lock(events).push(event);
}

#[allow(clippy::too_many_arguments)]
const MAX_PEERS_PER_FILE: usize = 3;

/// Short socket read timeout while an upload peer still has queued blocks,
/// so cancellation/control packets and round-robin turns are serviced even
/// while a peer is blocked sending.
const UPLOAD_POLL_INTERVAL: Duration = Duration::from_millis(5);
const UPLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(30);

struct TransferProgress {
    download: Download,
    claimed: HashSet<usize>,
    completed: bool,
    completion_emitted: bool,
}

type TargetRegistry = Arc<Mutex<HashMap<[u8; 16], Arc<TransferTarget>>>>;

struct TransferTarget {
    file_hash: [u8; 16],
    part_path: PathBuf,
    progress: Arc<Mutex<TransferProgress>>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>>,
    dead_sources: Arc<Mutex<DeadSources>>,
    reputation: Arc<Mutex<PeerReputation>>,
    known_sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    cancel: Arc<AtomicBool>,
    write_limiter: Option<Arc<TokenBucket>>,
    shared: Option<Arc<dyn SharedDownload>>,
    ip_filter: Option<IpFilterHandle>,
    max_sources: usize,
    initial_sources: Vec<Source>,
}

struct TargetRegistration {
    targets: TargetRegistry,
    file_hash: [u8; 16],
    target: Arc<TransferTarget>,
}

impl Drop for TargetRegistration {
    fn drop(&mut self) {
        let mut targets = lock(&self.targets);
        if targets
            .get(&self.file_hash)
            .is_some_and(|current| Arc::ptr_eq(current, &self.target))
        {
            targets.remove(&self.file_hash);
        }
    }
}

#[derive(Clone)]
struct PeerWorkerContext {
    file_hash: [u8; 16],
    part_path: PathBuf,
    max_sources: usize,
    progress: Arc<Mutex<TransferProgress>>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>>,
    targets: TargetRegistry,
    a4af_limits: Arc<Mutex<A4afPeerLimit>>,
    dead_sources: Arc<Mutex<DeadSources>>,
    reputation: Arc<Mutex<PeerReputation>>,
    sources: Arc<Mutex<VecDeque<Source>>>,
    known_sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    cancel: Arc<AtomicBool>,
    hello: ClientHello,
    read_timeout: Duration,
    connect_timeout: Duration,
    download_limiter: Option<Arc<TokenBucket>>,
    upload_limiter: Option<Arc<TokenBucket>>,
    write_limiter: Option<Arc<TokenBucket>>,
    shared: Option<Arc<dyn SharedDownload>>,
    ip_filter: Option<IpFilterHandle>,
    last_error: Arc<Mutex<String>>,
}

/// Wraps a [`BlockStore`] so every payload write consumes the shared disk
/// write budget before touching the file. Hybrid downloads apply the same
/// shared limiter inside [`SharedDownload`] instead.
struct WriteLimitedStore {
    inner: Box<dyn BlockStore>,
    limiter: Option<Arc<TokenBucket>>,
}

impl BlockStore for WriteLimitedStore {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        if let Some(limiter) = &self.limiter {
            limiter.acquire(data.len() as u64);
        }
        self.inner.write_at(offset, data)
    }

    fn read_at(&mut self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        self.inner.read_at(offset, len)
    }

    fn set_len(&mut self, len: u64) -> io::Result<()> {
        self.inner.set_len(len)
    }

    fn len(&self) -> u64 {
        self.inner.len()
    }
}

fn merge_chunk_received(shared: &mut Download, local: &Download, chunk_start: u64, chunk_end: u64) {
    let mut cursor = chunk_start;
    for &(gap_start, gap_end) in local.gaps.ranges() {
        if gap_end <= chunk_start || gap_start >= chunk_end {
            continue;
        }
        let missing_start = gap_start.max(chunk_start);
        let missing_end = gap_end.min(chunk_end);
        if missing_start > cursor {
            shared.receive(cursor, missing_start);
        }
        if missing_end > cursor {
            cursor = missing_end;
        }
    }
    if cursor < chunk_end {
        shared.receive(cursor, chunk_end);
    }
}

fn failure_kind(error: &io::Error) -> FailureKind {
    match error.kind() {
        io::ErrorKind::InvalidData
        | io::ErrorKind::NotFound
        | io::ErrorKind::PermissionDenied
        | io::ErrorKind::Unsupported
        | io::ErrorKind::InvalidInput => FailureKind::Hard,
        _ => FailureKind::Transient,
    }
}

fn address_blocked(filter: &Option<IpFilterHandle>, ip: IpAddr) -> bool {
    filter.as_ref().is_some_and(|filter| filter.contains(ip))
}

fn source_blocked(filter: &Option<IpFilterHandle>, source: &Source) -> bool {
    let ip = IpAddr::V4(Ipv4Addr::from(source.ip.to_le_bytes()));
    address_blocked(filter, ip)
}

fn source_banned(reputation: &Mutex<PeerReputation>, source: &Source, now: Instant) -> bool {
    lock(reputation).is_banned(source.ip, now)
}

fn filter_reputation_sources(
    sources: &mut Vec<Source>,
    reputation: &Mutex<PeerReputation>,
    now: Instant,
) {
    sources.retain(|source| !source_banned(reputation, source, now));
}

fn filter_dead_sources(
    file_hash: &[u8; 16],
    sources: &mut Vec<Source>,
    dead_sources: &Mutex<DeadSources>,
    ip_filter: Option<&IpFilterHandle>,
    now: Instant,
) {
    let mut dead = lock(dead_sources);
    dead.purge_expired(now);
    sources.retain(|source| {
        !dead.is_dead(file_hash, source, now)
            && valid_peer_source(source)
            && !ip_filter.is_some_and(|filter| {
                filter.contains(IpAddr::V4(Ipv4Addr::from(source.ip.to_le_bytes())))
            })
    });
}

fn remove_known_source(
    known_sources: &Mutex<HashMap<[u8; 16], Vec<Source>>>,
    file_hash: &[u8; 16],
    source: &Source,
) {
    let mut known = lock(known_sources);
    let empty = if let Some(list) = known.get_mut(file_hash) {
        list.retain(|entry| entry.ip != source.ip || entry.port != source.port);
        list.is_empty()
    } else {
        false
    };
    if empty {
        known.remove(file_hash);
    }
}

fn note_source_failure(
    dead_sources: &Mutex<DeadSources>,
    known_sources: &Mutex<HashMap<[u8; 16], Vec<Source>>>,
    file_hash: &[u8; 16],
    source: Source,
    error: &io::Error,
) {
    let now = Instant::now();
    let kind = failure_kind(error);
    let (failures, ttl) = {
        let mut dead = lock(dead_sources);
        dead.purge_expired(now);
        let ttl = dead.mark_dead(file_hash, source, kind, now);
        let failures = dead.failures(file_hash, source.ip, source.port, now);
        (failures, ttl)
    };
    remove_known_source(known_sources, file_hash, &source);
    let ip = Ipv4Addr::from(source.ip.to_le_bytes());
    eprintln!(
        "ed2k: peer {ip}:{} failed ({error}); quarantined {kind:?} {}s (failure {failures})",
        source.port,
        ttl.as_secs()
    );
}

fn note_source_success(dead_sources: &Mutex<DeadSources>, file_hash: &[u8; 16], source: Source) {
    lock(dead_sources).note_success(file_hash, &source);
}

fn ingest_known_sources(
    known_sources: &Mutex<HashMap<[u8; 16], Vec<Source>>>,
    file_hash: [u8; 16],
    mut found: Vec<Source>,
    max_sources: usize,
    dead_sources: &Mutex<DeadSources>,
    ip_filter: Option<&IpFilterHandle>,
    now: Instant,
) -> Vec<Source> {
    dedupe_sources(&mut found);
    filter_dead_sources(&file_hash, &mut found, dead_sources, ip_filter, now);
    let cap = if max_sources > 0 {
        max_sources.min(MAX_SOURCE_EXCHANGE_SOURCES)
    } else {
        MAX_SOURCE_EXCHANGE_SOURCES
    };
    found.truncate(cap.max(1));
    if !found.is_empty() {
        lock(known_sources).insert(file_hash, found.clone());
    }
    found
}

fn target_has_common_source(target: &TransferTarget, source: &Source) -> bool {
    if target
        .initial_sources
        .iter()
        .any(|candidate| candidate.ip == source.ip && candidate.port == source.port)
    {
        return true;
    }
    if lock(&target.known_sources)
        .get(&target.file_hash)
        .is_some_and(|sources| {
            sources
                .iter()
                .any(|candidate| candidate.ip == source.ip && candidate.port == source.port)
        })
    {
        return true;
    }
    lock(&target.active_sources)
        .get(&target.file_hash)
        .is_some_and(|entries| {
            entries
                .iter()
                .any(|entry| entry.source.ip == source.ip && entry.source.port == source.port)
        })
}

fn has_unclaimed_blocks(progress: &TransferProgress) -> bool {
    if progress.download.is_complete() {
        return false;
    }
    let count = progress.download.chunk_count();
    (0..count)
        .any(|index| !progress.download.chunk_complete(index) && !progress.claimed.contains(&index))
}

fn choose_a4af_from_registry(
    targets: &TargetRegistry,
    current_file: [u8; 16],
    source: Source,
    local_has_unclaimed: bool,
    peer_has_useful_chunk: bool,
    current_active_sources: usize,
    a4af_limits: &Mutex<A4afPeerLimit>,
) -> Option<Arc<TransferTarget>> {
    let registry = lock(targets);
    let mut candidates = Vec::new();
    let mut by_hash = HashMap::new();
    for (hash, target) in registry.iter() {
        if *hash == current_file || target.cancel.load(Ordering::Relaxed) {
            continue;
        }
        let (pending, has_useful_blocks) = {
            let progress = lock(&target.progress);
            (
                !progress.download.is_complete() && !progress.completed,
                has_unclaimed_blocks(&progress),
            )
        };
        let active_sources = lock(&target.active_sources).get(hash).map_or(0, |entries| {
            entries
                .iter()
                .filter(|entry| entry.connected || entry.downloading)
                .count()
        });
        candidates.push(A4afCandidate {
            file_hash: *hash,
            has_common_source: target_has_common_source(target, &source),
            pending,
            has_useful_blocks,
            active_sources,
        });
        by_hash.insert(*hash, Arc::clone(target));
    }
    drop(registry);
    let decision = choose_a4af_target(
        current_file,
        local_has_unclaimed,
        peer_has_useful_chunk,
        current_active_sources,
        candidates,
    )?;
    if !lock(a4af_limits).try_acquire(source.ip, source.port) {
        return None;
    }
    by_hash.remove(&decision.file_hash)
}

fn emit_completed_once(target: &TransferTarget) {
    let mut progress = lock(&target.progress);
    if progress.download.is_complete() && !progress.completion_emitted {
        progress.completed = true;
        progress.completion_emitted = true;
        let snapshot = progress.download.clone();
        drop(progress);
        push_event(
            &target.events,
            TransferEvent::Completed {
                file_hash: target.file_hash,
                download: snapshot,
            },
        );
    }
}

fn open_a4af_store(target: &TransferTarget) -> io::Result<Box<dyn BlockStore>> {
    if let Some(shared) = &target.shared {
        return Ok(Box::new(SharedBlockStore::new(Arc::clone(shared))));
    }
    let mut store = PartFileStore::open(&target.part_path)?;
    let expected = lock(&target.progress).download.size;
    let _ = store.set_len(expected);
    Ok(Box::new(WriteLimitedStore {
        inner: Box::new(store),
        limiter: target.write_limiter.clone(),
    }))
}

fn run_a4af_swap(
    connection: &mut Connection,
    ctx: &PeerWorkerContext,
    source: Source,
    initial_exchange_version: u32,
    mut current: Arc<TransferTarget>,
) {
    let mut current_exchange = initial_exchange_version;
    let mut local_download = lock(&current.progress).download.clone();
    let mut store = match open_a4af_store(&current) {
        Ok(store) => store,
        Err(error) => {
            *lock(&ctx.last_error) = format!("{}: {error}", current.part_path.display());
            return;
        }
    };
    loop {
        add_active_source(
            &ctx.active_sources,
            current.file_hash,
            source,
            &current.cancel,
        );
        let mut next_target: Option<Arc<TransferTarget>> = None;
        let outcome = {
            let targets = Arc::clone(&ctx.targets);
            let a4af_limits = Arc::clone(&ctx.a4af_limits);
            let active_sources = Arc::clone(&ctx.active_sources);
            let progress = Arc::clone(&current.progress);
            let current_hash = current.file_hash;
            let current_source = source;
            let mut on_queued = |queued: QueuedPeerInfo| -> bool {
                let local_has_unclaimed = {
                    let progress = lock(&progress);
                    has_unclaimed_blocks(&progress)
                };
                let current_active_sources =
                    lock(&active_sources)
                        .get(&current_hash)
                        .map_or(0, |entries| {
                            entries
                                .iter()
                                .filter(|entry| entry.connected || entry.downloading)
                                .count()
                        });
                if let Some(target) = choose_a4af_from_registry(
                    &targets,
                    current_hash,
                    current_source,
                    local_has_unclaimed,
                    queued.has_useful_chunks,
                    current_active_sources,
                    &a4af_limits,
                ) {
                    next_target = Some(target);
                    true
                } else {
                    false
                }
            };
            let known_sources = Arc::clone(&current.known_sources);
            let dead_sources = Arc::clone(&current.dead_sources);
            let reputation = Arc::clone(&current.reputation);
            let max_sources = current.max_sources;
            let ip_filter = current.ip_filter.clone();
            let current_hash = current.file_hash;
            let mut on_sources = move |incoming: Vec<Source>| {
                let now = Instant::now();
                let dead = lock(&dead_sources);
                let mut known = lock(&known_sources);
                let entry = known.entry(current_hash).or_default();
                entry.retain(|candidate| !dead.is_dead(&current_hash, candidate, now));
                let known_cap = if max_sources > 0 {
                    max_sources.min(MAX_SOURCE_EXCHANGE_SOURCES)
                } else {
                    MAX_SOURCE_EXCHANGE_SOURCES
                };
                for candidate in incoming {
                    if !valid_peer_source(&candidate)
                        || source_blocked(&ip_filter, &candidate)
                        || source_banned(&reputation, &candidate, now)
                        || dead.is_dead(&current_hash, &candidate, now)
                        || (candidate.ip == current_source.ip
                            && candidate.port == current_source.port)
                    {
                        continue;
                    }
                    if !entry
                        .iter()
                        .any(|known| known.ip == candidate.ip && known.port == candidate.port)
                    {
                        entry.push(candidate);
                        while entry.len() > known_cap.max(1) {
                            entry.remove(0);
                        }
                    }
                }
            };
            let should_stop = || {
                ctx.cancel.load(Ordering::Relaxed)
                    || current.cancel.load(Ordering::Relaxed)
                    || lock(&current.progress).completed
            };
            switch_peer_download_with_queue_callback(
                connection,
                &mut local_download,
                current_exchange,
                &should_stop,
                &mut on_sources,
                &mut on_queued,
            )
        };
        match outcome {
            Ok(PrepareOutcome::Ready(version)) => {
                current_exchange = version;
                mark_active_connected(
                    &ctx.active_sources,
                    current.file_hash,
                    source,
                    &current.cancel,
                );
                break;
            }
            Ok(PrepareOutcome::Queued {
                exchange_version, ..
            }) => {
                let Some(next) = next_target.take() else {
                    return;
                };
                remove_active_source(
                    &ctx.active_sources,
                    current.file_hash,
                    source,
                    &current.cancel,
                );
                current = next;
                current_exchange = exchange_version;
                local_download = lock(&current.progress).download.clone();
                store = match open_a4af_store(&current) {
                    Ok(store) => store,
                    Err(error) => {
                        *lock(&ctx.last_error) =
                            format!("{}: {error}", current.part_path.display());
                        return;
                    }
                };
            }
            Err(error) => {
                remove_active_source(
                    &ctx.active_sources,
                    current.file_hash,
                    source,
                    &current.cancel,
                );
                if error.kind() != io::ErrorKind::Interrupted {
                    *lock(&ctx.last_error) = format!("{}:{}: {error}", source.ip, source.port);
                    note_source_failure(
                        &current.dead_sources,
                        &current.known_sources,
                        &current.file_hash,
                        source,
                        &error,
                    );
                }
                return;
            }
        }
    }

    {
        let mut progress = lock(&current.progress);
        let need_hashes = progress.download.chunk_count() > 0
            && progress.download.chunk_hashes.len() != progress.download.chunk_count()
            && local_download.chunk_hashes.len() == local_download.chunk_count();
        if need_hashes {
            progress.download.chunk_hashes = local_download.chunk_hashes.clone();
        }
        if let Some(shared) = &current.shared {
            if !progress.download.chunk_hashes.is_empty() {
                shared.set_chunk_hashes(&progress.download.chunk_hashes);
            }
        }
        local_download.chunk_hashes = progress.download.chunk_hashes.clone();
    }

    let mut source_ok = true;
    while source_ok {
        if ctx.cancel.load(Ordering::Relaxed) || current.cancel.load(Ordering::Relaxed) {
            remove_active_source(
                &ctx.active_sources,
                current.file_hash,
                source,
                &current.cancel,
            );
            return;
        }
        let claim = {
            let mut progress = lock(&current.progress);
            if let Some(shared) = &current.shared {
                if let Some(error) = shared.error() {
                    *lock(&ctx.last_error) = error;
                    return;
                }
                shared.sync_download(&mut progress.download);
            }
            if progress.download.is_complete() {
                progress.completed = true;
                None
            } else {
                let count = progress.download.chunk_count();
                let candidate = (0..count).find(|index| {
                    !progress.download.chunk_complete(*index) && !progress.claimed.contains(index)
                });
                if let Some(index) = candidate {
                    progress.claimed.insert(index);
                    if let Some(shared) = &current.shared {
                        shared.claim_edk_chunk(index);
                    }
                    let (start, end) = progress.download.chunk_range(index);
                    local_download = progress.download.clone();
                    Some((index, start, end))
                } else {
                    None
                }
            }
        };
        let Some((index, chunk_start, chunk_end)) = claim else {
            let (complete, any_claimed) = {
                let progress = lock(&current.progress);
                (
                    progress.download.is_complete(),
                    !progress.claimed.is_empty(),
                )
            };
            if complete || !any_claimed {
                break;
            }
            thread::sleep(Duration::from_millis(50));
            continue;
        };
        let result = {
            let progress = Arc::clone(&current.progress);
            let events = Arc::clone(&current.events);
            let active_sources = Arc::clone(&current.active_sources);
            let cancel = Arc::clone(&current.cancel);
            let current_hash = current.file_hash;
            let mut on_progress = |local: &Download| {
                mark_active_downloading(&active_sources, current_hash, source, &cancel, true);
                let mut shared = lock(&progress);
                merge_chunk_received(&mut shared.download, local, chunk_start, chunk_end);
                let snapshot = shared.download.clone();
                drop(shared);
                push_event(
                    &events,
                    TransferEvent::Progress {
                        file_hash: current_hash,
                        download: snapshot,
                    },
                );
            };
            let known_sources = Arc::clone(&current.known_sources);
            let dead_sources = Arc::clone(&current.dead_sources);
            let reputation = Arc::clone(&current.reputation);
            let max_sources = current.max_sources;
            let ip_filter = current.ip_filter.clone();
            let current_hash = current.file_hash;
            let should_stop =
                || ctx.cancel.load(Ordering::Relaxed) || current.cancel.load(Ordering::Relaxed);
            let mut on_sources = move |incoming: Vec<Source>| {
                let now = Instant::now();
                let dead = lock(&dead_sources);
                let mut known = lock(&known_sources);
                let entry = known.entry(current_hash).or_default();
                entry.retain(|candidate| !dead.is_dead(&current_hash, candidate, now));
                let known_cap = if max_sources > 0 {
                    max_sources.min(MAX_SOURCE_EXCHANGE_SOURCES)
                } else {
                    MAX_SOURCE_EXCHANGE_SOURCES
                };
                for candidate in incoming {
                    if !valid_peer_source(&candidate)
                        || source_blocked(&ip_filter, &candidate)
                        || source_banned(&reputation, &candidate, now)
                        || dead.is_dead(&current_hash, &candidate, now)
                        || (candidate.ip == source.ip && candidate.port == source.port)
                    {
                        continue;
                    }
                    if !entry
                        .iter()
                        .any(|known| known.ip == candidate.ip && known.port == candidate.port)
                    {
                        entry.push(candidate);
                        while entry.len() > known_cap.max(1) {
                            entry.remove(0);
                        }
                    }
                }
            };
            download_chunk_from_peer_with_sources(
                connection,
                &mut local_download,
                store.as_mut(),
                index,
                &mut on_progress,
                &should_stop,
                current_exchange,
                &mut on_sources,
            )
        };
        if let Some(shared) = &current.shared {
            shared.release_edk_chunk(index);
        }
        match result {
            Ok(()) => {
                mark_active_downloading(
                    &ctx.active_sources,
                    current.file_hash,
                    source,
                    &current.cancel,
                    false,
                );
                note_source_success(&current.dead_sources, &current.file_hash, source);
                lock(&current.reputation).record_good(
                    source.ip,
                    chunk_end.saturating_sub(chunk_start),
                    Instant::now(),
                );
                let (complete, snapshot) = {
                    let mut progress = lock(&current.progress);
                    progress.claimed.remove(&index);
                    progress.download.gaps.fill(chunk_start, chunk_end);
                    let complete = progress.download.is_complete();
                    if complete {
                        progress.completed = true;
                    }
                    (complete, progress.download.clone())
                };
                push_event(
                    &current.events,
                    TransferEvent::Progress {
                        file_hash: current.file_hash,
                        download: snapshot,
                    },
                );
                if complete {
                    emit_completed_once(&current);
                    break;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                let mut progress = lock(&current.progress);
                progress.claimed.remove(&index);
                progress.download.gaps.add(chunk_start, chunk_end);
                drop(progress);
                remove_active_source(
                    &ctx.active_sources,
                    current.file_hash,
                    source,
                    &current.cancel,
                );
                return;
            }
            Err(error) => {
                mark_active_downloading(
                    &ctx.active_sources,
                    current.file_hash,
                    source,
                    &current.cancel,
                    false,
                );
                let preserve_partial = matches!(
                    error.kind(),
                    io::ErrorKind::TimedOut
                        | io::ErrorKind::WouldBlock
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::BrokenPipe
                        | io::ErrorKind::NotConnected
                );
                let snapshot = {
                    let mut progress = lock(&current.progress);
                    progress.claimed.remove(&index);
                    if preserve_partial {
                        merge_chunk_received(
                            &mut progress.download,
                            &local_download,
                            chunk_start,
                            chunk_end,
                        );
                    } else {
                        progress.download.gaps.add(chunk_start, chunk_end);
                    }
                    progress.download.clone()
                };
                push_event(
                    &current.events,
                    TransferEvent::Progress {
                        file_hash: current.file_hash,
                        download: snapshot,
                    },
                );
                *lock(&ctx.last_error) = format!("{}:{}: {error}", source.ip, source.port);
                if error.kind() == io::ErrorKind::InvalidData
                    && error.to_string().contains("hash mismatch")
                {
                    let banned = lock(&current.reputation).record_bad(
                        source.ip,
                        chunk_end.saturating_sub(chunk_start),
                        Instant::now(),
                    );
                    if banned {
                        eprintln!(
                            "ed2k: peer {}:{} banned for corrupt data (32% threshold)",
                            source.ip, source.port
                        );
                    }
                }
                note_source_failure(
                    &current.dead_sources,
                    &current.known_sources,
                    &current.file_hash,
                    source,
                    &error,
                );
                source_ok = false;
            }
        }
    }
    remove_active_source(
        &ctx.active_sources,
        current.file_hash,
        source,
        &current.cancel,
    );
}

fn run_peer_worker(ctx: PeerWorkerContext) {
    let file_hash = ctx.file_hash;
    let mut store: Box<dyn BlockStore> = match &ctx.shared {
        Some(shared) => Box::new(SharedBlockStore::new(Arc::clone(shared))),
        None => match PartFileStore::open(&ctx.part_path) {
            Ok(mut store) => {
                let expected = lock(&ctx.progress).download.size;
                let _ = store.set_len(expected);
                Box::new(WriteLimitedStore {
                    inner: Box::new(store),
                    limiter: ctx.write_limiter.clone(),
                })
            }
            Err(error) => {
                *lock(&ctx.last_error) = format!("{}: {error}", ctx.part_path.display());
                return;
            }
        },
    };
    loop {
        if ctx.cancel.load(Ordering::Relaxed) {
            return;
        }
        if let Some(shared) = &ctx.shared {
            if let Some(error) = shared.error() {
                *lock(&ctx.last_error) = error;
                return;
            }
        }
        let Some(source) = lock(&ctx.sources).pop_front() else {
            return;
        };
        if source_blocked(&ctx.ip_filter, &source)
            || source_banned(&ctx.reputation, &source, Instant::now())
        {
            continue;
        }
        {
            let now = Instant::now();
            let mut dead = lock(&ctx.dead_sources);
            dead.purge_expired(now);
            if dead.is_dead(&file_hash, &source, now) {
                continue;
            }
        }
        let address = SocketAddrV4::new(Ipv4Addr::from(source.ip.to_le_bytes()), source.port);
        let mut connection = match ServerConnection::connect_timeout(address, ctx.connect_timeout) {
            Ok(connection) => connection,
            Err(error) => {
                *lock(&ctx.last_error) = format!("{address}: {error}");
                note_source_failure(
                    &ctx.dead_sources,
                    &ctx.known_sources,
                    &file_hash,
                    source,
                    &error,
                );
                continue;
            }
        };
        let _ = connection.set_read_timeout(Some(ctx.read_timeout));
        let _ = connection.set_write_timeout(Some(Duration::from_secs(5)));
        if let Some(user_hash) = source.user_hash {
            let (key_part, marker, padding) = random_client_material();
            if let Err(error) =
                connection.enable_client_obfuscation(&user_hash, key_part, marker, &padding)
            {
                *lock(&ctx.last_error) = format!("{address}: obfuscation handshake: {error}");
                note_source_failure(
                    &ctx.dead_sources,
                    &ctx.known_sources,
                    &file_hash,
                    source,
                    &error,
                );
                continue;
            }
        }
        connection.set_rate_limiters(ctx.download_limiter.clone(), ctx.upload_limiter.clone());

        add_active_source(&ctx.active_sources, file_hash, source, &ctx.cancel);
        let mut local_download = lock(&ctx.progress).download.clone();
        let queue_sources = Arc::clone(&ctx.sources);
        let known_sources = Arc::clone(&ctx.known_sources);
        let dead_sources = Arc::clone(&ctx.dead_sources);
        let max_sources = ctx.max_sources;
        let current_source = source;
        let ip_filter = ctx.ip_filter.clone();
        let reputation = Arc::clone(&ctx.reputation);
        let mut on_sources = move |incoming: Vec<Source>| {
            let now = Instant::now();
            let mut fresh = Vec::new();
            {
                let dead = lock(&dead_sources);
                let mut known = lock(&known_sources);
                let entry = known.entry(file_hash).or_default();
                entry.retain(|candidate| !dead.is_dead(&file_hash, candidate, now));
                let known_cap = if max_sources > 0 {
                    max_sources.min(MAX_SOURCE_EXCHANGE_SOURCES)
                } else {
                    MAX_SOURCE_EXCHANGE_SOURCES
                };
                for candidate in incoming {
                    if !valid_peer_source(&candidate)
                        || source_blocked(&ip_filter, &candidate)
                        || source_banned(&reputation, &candidate, now)
                        || dead.is_dead(&file_hash, &candidate, now)
                        || (candidate.ip == current_source.ip
                            && candidate.port == current_source.port)
                    {
                        continue;
                    }
                    if !entry
                        .iter()
                        .any(|known| known.ip == candidate.ip && known.port == candidate.port)
                    {
                        entry.push(candidate);
                        while entry.len() > known_cap.max(1) {
                            entry.remove(0);
                        }
                    }
                    fresh.push(candidate);
                }
            }
            let mut queue = lock(&queue_sources);
            for candidate in fresh {
                if max_sources > 0 && queue.len() >= max_sources.saturating_sub(1) {
                    break;
                }
                if candidate.ip == current_source.ip && candidate.port == current_source.port {
                    continue;
                }
                if !queue
                    .iter()
                    .any(|queued| queued.ip == candidate.ip && queued.port == candidate.port)
                {
                    queue.push_back(candidate);
                }
            }
        };
        let mut swap_target: Option<Arc<TransferTarget>> = None;
        let prepare_result = {
            let targets = Arc::clone(&ctx.targets);
            let a4af_limits = Arc::clone(&ctx.a4af_limits);
            let active_sources = Arc::clone(&ctx.active_sources);
            let progress = Arc::clone(&ctx.progress);
            let current_source = source;
            let mut on_queued = |queued: QueuedPeerInfo| -> bool {
                let local_has_unclaimed = {
                    let progress = lock(&progress);
                    has_unclaimed_blocks(&progress)
                };
                let current_active_sources =
                    lock(&active_sources).get(&file_hash).map_or(0, |entries| {
                        entries
                            .iter()
                            .filter(|entry| entry.connected || entry.downloading)
                            .count()
                    });
                if let Some(target) = choose_a4af_from_registry(
                    &targets,
                    file_hash,
                    current_source,
                    local_has_unclaimed,
                    queued.has_useful_chunks,
                    current_active_sources,
                    &a4af_limits,
                ) {
                    swap_target = Some(target);
                    true
                } else {
                    false
                }
            };
            prepare_peer_download_with_queue_callback(
                &mut connection,
                &mut local_download,
                ctx.hello.clone(),
                &|| ctx.cancel.load(Ordering::Relaxed),
                &mut on_sources,
                &mut on_queued,
            )
        };
        let exchange_version = match prepare_result {
            Ok(PrepareOutcome::Ready(version)) => version,
            Ok(PrepareOutcome::Queued {
                exchange_version, ..
            }) => {
                remove_active_source(&ctx.active_sources, file_hash, source, &ctx.cancel);
                if let Some(target) = swap_target.take() {
                    run_a4af_swap(&mut connection, &ctx, source, exchange_version, target);
                    return;
                }
                *lock(&ctx.last_error) = format!("{address}: queued without A4AF target");
                note_source_failure(
                    &ctx.dead_sources,
                    &ctx.known_sources,
                    &file_hash,
                    source,
                    &io::Error::new(io::ErrorKind::WouldBlock, "queued without target"),
                );
                continue;
            }
            Err(error) => {
                remove_active_source(&ctx.active_sources, file_hash, source, &ctx.cancel);
                *lock(&ctx.last_error) = format!("{address}: {error}");
                note_source_failure(
                    &ctx.dead_sources,
                    &ctx.known_sources,
                    &file_hash,
                    source,
                    &error,
                );
                continue;
            }
        };
        {
            let mut progress = lock(&ctx.progress);
            let need_hashes = progress.download.chunk_count() > 0
                && progress.download.chunk_hashes.len() != progress.download.chunk_count()
                && local_download.chunk_hashes.len() == local_download.chunk_count();
            if need_hashes {
                progress.download.chunk_hashes = local_download.chunk_hashes.clone();
            }
            if let Some(shared) = &ctx.shared {
                if !progress.download.chunk_hashes.is_empty() {
                    shared.set_chunk_hashes(&progress.download.chunk_hashes);
                }
            }
            local_download.chunk_hashes = progress.download.chunk_hashes.clone();
        }
        mark_active_connected(&ctx.active_sources, file_hash, source, &ctx.cancel);

        let mut source_ok = true;
        while source_ok {
            if ctx.cancel.load(Ordering::Relaxed) {
                remove_active_source(&ctx.active_sources, file_hash, source, &ctx.cancel);
                return;
            }
            let claim = {
                let mut progress = lock(&ctx.progress);
                if let Some(shared) = &ctx.shared {
                    if let Some(error) = shared.error() {
                        *lock(&ctx.last_error) = error;
                        return;
                    }
                    shared.sync_download(&mut progress.download);
                }
                if progress.download.is_complete() {
                    progress.completed = true;
                    None
                } else {
                    let count = progress.download.chunk_count();
                    let candidate = (0..count).find(|index| {
                        !progress.download.chunk_complete(*index)
                            && !progress.claimed.contains(index)
                    });
                    if let Some(index) = candidate {
                        progress.claimed.insert(index);
                        if let Some(shared) = &ctx.shared {
                            shared.claim_edk_chunk(index);
                        }
                        let (start, end) = progress.download.chunk_range(index);
                        local_download = progress.download.clone();
                        Some((index, start, end))
                    } else {
                        None
                    }
                }
            };
            let Some((index, chunk_start, chunk_end)) = claim else {
                let (complete, any_claimed) = {
                    let progress = lock(&ctx.progress);
                    (
                        progress.download.is_complete(),
                        !progress.claimed.is_empty(),
                    )
                };
                if complete || !any_claimed {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            let result = {
                let progress = Arc::clone(&ctx.progress);
                let events = Arc::clone(&ctx.events);
                let active_sources = Arc::clone(&ctx.active_sources);
                let cancel = Arc::clone(&ctx.cancel);
                let mut on_progress = |local: &Download| {
                    mark_active_downloading(&active_sources, file_hash, source, &cancel, true);
                    let mut shared = lock(&progress);
                    merge_chunk_received(&mut shared.download, local, chunk_start, chunk_end);
                    let snapshot = shared.download.clone();
                    drop(shared);
                    push_event(
                        &events,
                        TransferEvent::Progress {
                            file_hash,
                            download: snapshot,
                        },
                    );
                };
                download_chunk_from_peer_with_sources(
                    &mut connection,
                    &mut local_download,
                    store.as_mut(),
                    index,
                    &mut on_progress,
                    &|| ctx.cancel.load(Ordering::Relaxed),
                    exchange_version,
                    &mut on_sources,
                )
            };
            if let Some(shared) = &ctx.shared {
                shared.release_edk_chunk(index);
            }
            match result {
                Ok(()) => {
                    mark_active_downloading(
                        &ctx.active_sources,
                        file_hash,
                        source,
                        &ctx.cancel,
                        false,
                    );
                    note_source_success(&ctx.dead_sources, &file_hash, source);
                    lock(&ctx.reputation).record_good(
                        source.ip,
                        chunk_end.saturating_sub(chunk_start),
                        Instant::now(),
                    );
                    let mut progress = lock(&ctx.progress);
                    progress.claimed.remove(&index);
                    progress.download.gaps.fill(chunk_start, chunk_end);
                    let complete = progress.download.is_complete();
                    if complete {
                        progress.completed = true;
                    }
                    let snapshot = progress.download.clone();
                    drop(progress);
                    push_event(
                        &ctx.events,
                        TransferEvent::Progress {
                            file_hash,
                            download: snapshot,
                        },
                    );
                    if complete {
                        break;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                    let mut progress = lock(&ctx.progress);
                    progress.claimed.remove(&index);
                    progress.download.gaps.add(chunk_start, chunk_end);
                    drop(progress);
                    remove_active_source(&ctx.active_sources, file_hash, source, &ctx.cancel);
                    return;
                }
                Err(error) => {
                    mark_active_downloading(
                        &ctx.active_sources,
                        file_hash,
                        source,
                        &ctx.cancel,
                        false,
                    );
                    let preserve_partial = matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut
                            | io::ErrorKind::WouldBlock
                            | io::ErrorKind::ConnectionReset
                            | io::ErrorKind::ConnectionAborted
                            | io::ErrorKind::UnexpectedEof
                            | io::ErrorKind::BrokenPipe
                            | io::ErrorKind::NotConnected
                    );
                    let mut progress = lock(&ctx.progress);
                    progress.claimed.remove(&index);
                    if preserve_partial {
                        // Keep blocks already written before the peer timed
                        // out/dropped; only the remaining range stays missing.
                        merge_chunk_received(
                            &mut progress.download,
                            &local_download,
                            chunk_start,
                            chunk_end,
                        );
                    } else {
                        // Hash mismatch / protocol errors must roll back the
                        // whole chunk so corrupted bytes are never trusted.
                        progress.download.gaps.add(chunk_start, chunk_end);
                    }
                    let snapshot = progress.download.clone();
                    drop(progress);
                    push_event(
                        &ctx.events,
                        TransferEvent::Progress {
                            file_hash,
                            download: snapshot,
                        },
                    );
                    *lock(&ctx.last_error) = format!("{address}: {error}");
                    if error.kind() == io::ErrorKind::InvalidData
                        && error.to_string().contains("hash mismatch")
                    {
                        let banned = lock(&ctx.reputation).record_bad(
                            source.ip,
                            chunk_end.saturating_sub(chunk_start),
                            Instant::now(),
                        );
                        if banned {
                            eprintln!(
                                "ed2k: peer {address} banned for corrupt data (32% threshold)"
                            );
                        }
                    }
                    note_source_failure(
                        &ctx.dead_sources,
                        &ctx.known_sources,
                        &file_hash,
                        source,
                        &error,
                    );
                    source_ok = false;
                }
            }
        }
        remove_active_source(&ctx.active_sources, file_hash, source, &ctx.cancel);
        if lock(&ctx.progress).download.is_complete() {
            return;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn transfer_worker(
    download: Download,
    part_path: PathBuf,
    sources: Vec<Source>,
    attempts: usize,
    hello: ClientHello,
    cancel: Arc<AtomicBool>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>>,
    targets: TargetRegistry,
    a4af_limits: Arc<Mutex<A4afPeerLimit>>,
    dead_sources: Arc<Mutex<DeadSources>>,
    reputation: Arc<Mutex<PeerReputation>>,
    transfers: Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    known_sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    commands: Sender<Command>,
    read_timeout: Duration,
    connect_timeout: Duration,
    retry_delay: Duration,
    download_limiter: Option<Arc<TokenBucket>>,
    upload_limiter: Option<Arc<TokenBucket>>,
    write_limiter: Option<Arc<TokenBucket>>,
    preallocate_files: bool,
    max_sources_per_file: usize,
    shared: Option<Arc<dyn SharedDownload>>,
    ip_filter: Option<IpFilterHandle>,
) {
    let file_hash = download.file_hash;
    if shared.is_none() {
        match PartFileStore::open_with_preallocate(&part_path, preallocate_files) {
            Ok(mut store) => {
                let _ = store.set_len(download.size);
            }
            Err(error) => {
                push_event(
                    &events,
                    TransferEvent::Failed {
                        file_hash,
                        error: format!("{}: {error}", part_path.display()),
                    },
                );
                finish_transfer(&transfers, file_hash, &cancel);
                return;
            }
        }
    }
    let progress = Arc::new(Mutex::new(TransferProgress {
        download,
        claimed: HashSet::new(),
        completed: false,
        completion_emitted: false,
    }));
    let max_sources = max_sources_per_file;
    let target = Arc::new(TransferTarget {
        file_hash,
        part_path: part_path.clone(),
        progress: Arc::clone(&progress),
        events: Arc::clone(&events),
        active_sources: Arc::clone(&active_sources),
        dead_sources: Arc::clone(&dead_sources),
        reputation: Arc::clone(&reputation),
        known_sources: Arc::clone(&known_sources),
        cancel: Arc::clone(&cancel),
        write_limiter: write_limiter.clone(),
        shared: shared.clone(),
        ip_filter: ip_filter.clone(),
        max_sources,
        initial_sources: sources.clone(),
    });
    {
        lock(&targets).insert(file_hash, Arc::clone(&target));
    }
    let _target_registration = TargetRegistration {
        targets: Arc::clone(&targets),
        file_hash,
        target: Arc::clone(&target),
    };
    let last_error = Arc::new(Mutex::new("no sources".to_string()));
    let mut current_sources = sources;
    filter_dead_sources(
        &file_hash,
        &mut current_sources,
        &dead_sources,
        ip_filter.as_ref(),
        Instant::now(),
    );
    filter_reputation_sources(&mut current_sources, &reputation, Instant::now());
    if max_sources > 0 {
        current_sources.truncate(max_sources);
    }
    for attempt in 0..attempts.max(1) {
        if cancel.load(Ordering::Relaxed) {
            return cancel_transfer(&events, &active_sources, &transfers, file_hash, &cancel);
        }
        if lock(&progress).download.is_complete() {
            break;
        }
        filter_dead_sources(
            &file_hash,
            &mut current_sources,
            &dead_sources,
            ip_filter.as_ref(),
            Instant::now(),
        );
        filter_reputation_sources(&mut current_sources, &reputation, Instant::now());
        if max_sources > 0 {
            current_sources.truncate(max_sources);
        }
        if current_sources.is_empty() {
            *lock(&last_error) = "all known sources are temporarily quarantined".to_string();
            break;
        }
        let queue = Arc::new(Mutex::new(
            current_sources.iter().copied().collect::<VecDeque<_>>(),
        ));
        let workers = current_sources.len().clamp(1, MAX_PEERS_PER_FILE);
        let mut handles = Vec::new();
        for _ in 0..workers {
            let ctx = PeerWorkerContext {
                file_hash,
                part_path: part_path.clone(),
                max_sources,
                progress: Arc::clone(&progress),
                events: Arc::clone(&events),
                active_sources: Arc::clone(&active_sources),
                targets: Arc::clone(&targets),
                a4af_limits: Arc::clone(&a4af_limits),
                dead_sources: Arc::clone(&dead_sources),
                reputation: Arc::clone(&reputation),
                sources: Arc::clone(&queue),
                known_sources: Arc::clone(&known_sources),
                cancel: Arc::clone(&cancel),
                hello: hello.clone(),
                read_timeout,
                connect_timeout,
                download_limiter: download_limiter.clone(),
                upload_limiter: upload_limiter.clone(),
                write_limiter: write_limiter.clone(),
                shared: shared.clone(),
                ip_filter: ip_filter.clone(),
                last_error: Arc::clone(&last_error),
            };
            if let Ok(handle) = thread::Builder::new()
                .name(format!("lphant-peer-{}", hex(&file_hash)))
                .spawn(move || run_peer_worker(ctx))
            {
                handles.push(handle);
            }
        }
        for handle in handles {
            let _ = handle.join();
        }
        if cancel.load(Ordering::Relaxed) {
            return cancel_transfer(&events, &active_sources, &transfers, file_hash, &cancel);
        }
        if lock(&progress).download.is_complete() {
            break;
        }
        if attempt + 1 < attempts.max(1) {
            filter_dead_sources(
                &file_hash,
                &mut current_sources,
                &dead_sources,
                ip_filter.as_ref(),
                Instant::now(),
            );
            filter_reputation_sources(&mut current_sources, &reputation, Instant::now());
            if max_sources > 0 {
                current_sources.truncate(max_sources);
            }
            thread::sleep(retry_delay);
            if cancel.load(Ordering::Relaxed) {
                return cancel_transfer(&events, &active_sources, &transfers, file_hash, &cancel);
            }
            if let Some(mut fresh) = refresh_sources(&commands, &file_hash, &cancel) {
                if cancel.load(Ordering::Relaxed) {
                    return cancel_transfer(
                        &events,
                        &active_sources,
                        &transfers,
                        file_hash,
                        &cancel,
                    );
                }
                filter_dead_sources(
                    &file_hash,
                    &mut fresh,
                    &dead_sources,
                    ip_filter.as_ref(),
                    Instant::now(),
                );
                filter_reputation_sources(&mut fresh, &reputation, Instant::now());
                if !fresh.is_empty() {
                    current_sources = merge_sources(fresh, current_sources);
                }
            }
            filter_dead_sources(
                &file_hash,
                &mut current_sources,
                &dead_sources,
                ip_filter.as_ref(),
                Instant::now(),
            );
            filter_reputation_sources(&mut current_sources, &reputation, Instant::now());
            if max_sources > 0 {
                current_sources.truncate(max_sources);
            }
            if current_sources.is_empty() {
                *lock(&last_error) = "all known sources are temporarily quarantined".to_string();
                break;
            }
        }
    }
    if let Some(shared) = &shared {
        if let Some(error) = shared.error() {
            push_event(&events, TransferEvent::Failed { file_hash, error });
            finish_transfer(&transfers, file_hash, &cancel);
            return;
        }
        let mut progress = lock(&progress);
        shared.sync_download(&mut progress.download);
    }
    let complete = lock(&progress).download.is_complete();
    if complete {
        emit_completed_once(&target);
    } else {
        let error = lock(&last_error).clone();
        push_event(&events, TransferEvent::Failed { file_hash, error });
    }
    finish_transfer(&transfers, file_hash, &cancel);
}

fn add_active_source(
    active_sources: &Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>,
    file_hash: [u8; 16],
    source: Source,
    cancel: &Arc<AtomicBool>,
) {
    let mut active = lock(active_sources);
    let entries = active.entry(file_hash).or_default();
    if !entries.iter().any(|entry| entry.source == source) {
        entries.push(ActiveSource {
            source,
            cancel: Arc::clone(cancel),
            connected: false,
            downloading: false,
        });
    }
}

fn mark_active_connected(
    active_sources: &Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>,
    file_hash: [u8; 16],
    source: Source,
    cancel: &Arc<AtomicBool>,
) {
    let mut active = lock(active_sources);
    if let Some(entry) = active.get_mut(&file_hash).and_then(|entries| {
        entries
            .iter_mut()
            .find(|entry| entry.source == source && Arc::ptr_eq(&entry.cancel, cancel))
    }) {
        entry.connected = true;
    }
}

fn mark_active_downloading(
    active_sources: &Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>,
    file_hash: [u8; 16],
    source: Source,
    cancel: &Arc<AtomicBool>,
    downloading: bool,
) {
    let mut active = lock(active_sources);
    if let Some(entry) = active.get_mut(&file_hash).and_then(|entries| {
        entries
            .iter_mut()
            .find(|entry| entry.source == source && Arc::ptr_eq(&entry.cancel, cancel))
    }) {
        entry.downloading = downloading;
    }
}

fn remove_active_source(
    active_sources: &Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>,
    file_hash: [u8; 16],
    source: Source,
    cancel: &Arc<AtomicBool>,
) {
    let mut active = lock(active_sources);
    if let Some(entries) = active.get_mut(&file_hash) {
        entries.retain(|entry| !(entry.source == source && Arc::ptr_eq(&entry.cancel, cancel)));
        if entries.is_empty() {
            active.remove(&file_hash);
        }
    }
}

fn clear_active_source(
    active_sources: &Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>,
    file_hash: [u8; 16],
    cancel: &Arc<AtomicBool>,
) {
    let mut active = lock(active_sources);
    if let Some(entries) = active.get_mut(&file_hash) {
        entries.retain(|entry| !Arc::ptr_eq(&entry.cancel, cancel));
        if entries.is_empty() {
            active.remove(&file_hash);
        }
    }
}

fn cancel_transfer(
    events: &Mutex<Vec<TransferEvent>>,
    active_sources: &Mutex<HashMap<[u8; 16], Vec<ActiveSource>>>,
    transfers: &Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>,
    file_hash: [u8; 16],
    cancel: &Arc<AtomicBool>,
) {
    clear_active_source(active_sources, file_hash, cancel);
    push_event(events, TransferEvent::Cancelled { file_hash });
    finish_transfer(transfers, file_hash, cancel);
}

fn finish_transfer(
    transfers: &Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>,
    file_hash: [u8; 16],
    cancel: &Arc<AtomicBool>,
) {
    let mut active = lock(transfers);
    let is_current = active
        .get(&file_hash)
        .is_some_and(|flag| Arc::ptr_eq(flag, cancel));
    if is_current {
        active.remove(&file_hash);
    }
}

#[derive(Default)]
struct OfferFilesState {
    offered: HashMap<[u8; 16], (String, u64)>,
    last_attempt: Option<Instant>,
    shared_generation: u64,
}

const OFFER_FILES_INTERVAL: Duration = Duration::from_secs(60);

fn publish_shared_files_if_due(
    connection: &mut ServerConnection,
    status: &Mutex<Ed2kStatus>,
    shared: &Mutex<HashMap<[u8; 16], SharedFile>>,
    shared_generation: &AtomicU64,
    tcp_port: u16,
    state: &mut OfferFilesState,
) -> io::Result<()> {
    let (connected, client_id, server_flags) = {
        let status = lock(status);
        (status.connected, status.client_id, status.server_tcp_flags)
    };
    let Some(client_id) = client_id else {
        return Ok(());
    };
    if !connected {
        return Ok(());
    }
    let now = Instant::now();
    let generation = shared_generation.load(Ordering::Relaxed);
    let changed = generation != state.shared_generation;
    let due = state
        .last_attempt
        .is_none_or(|attempt| now.duration_since(attempt) >= OFFER_FILES_INTERVAL);
    if !changed && !due {
        return Ok(());
    }
    state.shared_generation = generation;
    state.last_attempt = Some(now);
    let pending: Vec<OfferedFile> = {
        let files = lock(shared);
        let mut list: Vec<OfferedFile> = files
            .values()
            .map(|file| OfferedFile::new(file.file_hash, file.name.clone(), file.size))
            .filter(|file| {
                state.offered.get(&file.file_hash) != Some(&(file.name.clone(), file.size))
                    && OfferFilesRequest::file_supported(file, server_flags)
            })
            .collect();
        list.sort_by(|left, right| left.name.cmp(&right.name));
        list.truncate(OfferFilesRequest::MAX_FILES_PER_PACKET);
        list
    };
    if pending.is_empty() {
        return Ok(());
    }
    let request = OfferFilesRequest::new(pending.clone(), client_id, tcp_port, server_flags);
    connection.send(&request.to_packet())?;
    for file in pending {
        state.offered.insert(file.file_hash, (file.name, file.size));
    }
    update(status, |status| status.offered_files = state.offered.len());
    Ok(())
}

fn handle_packet(
    command: u8,
    payload: &[u8],
    status: &Mutex<Ed2kStatus>,
    low_id_retry: &mut LowIdRetryHelper,
    config: &Ed2kConfig,
) -> bool {
    match ServerCommand::from_u8(command) {
        Some(ServerCommand::IDChange) => {
            if let Ok(change) = IdChange::parse(payload) {
                update(status, |status| {
                    status.server_tcp_flags = change.tcp_flags.unwrap_or(0);
                });
                if change.id == 0 {
                    update(status, |status| {
                        status.client_id = Some(0);
                        status.high_id = false;
                    });
                } else if is_high_id(change.id) {
                    low_id_retry.got_high_id(config.tcp_port, config.udp_port);
                    update(status, |status| {
                        status.client_id = Some(change.id);
                        status.high_id = true;
                    });
                } else if low_id_retry.should_retry(config.tcp_port, config.udp_port) {
                    update(status, |status| {
                        status.last_error =
                            Some(format!("low id {}; retrying connection", change.id));
                    });
                    return true;
                } else {
                    update(status, |status| {
                        status.client_id = Some(change.id);
                        status.high_id = false;
                    });
                }
            }
        }
        Some(ServerCommand::ServerIdent) => {
            if let Ok(ident) = ServerIdent::parse(payload) {
                update(status, |status| status.server_name = Some(ident.name));
            }
        }
        _ => {}
    }
    false
}

const LOW_ID_RETRY_MESSAGE: &str = "retry connection after low id";

fn low_id_retry_error() -> io::Error {
    io::Error::new(io::ErrorKind::ConnectionAborted, LOW_ID_RETRY_MESSAGE)
}

fn is_low_id_retry_error(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::ConnectionAborted && error.to_string() == LOW_ID_RETRY_MESSAGE
}

fn is_timeout(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

fn not_connected() -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, "not connected to a server")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn update(status: &Mutex<Ed2kStatus>, f: impl FnOnce(&mut Ed2kStatus)) {
    f(&mut lock(status));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::while_let_loop)]

    use super::*;
    use crate::client::{
        BlockRequest, BlockRequestI64, CancelTransfer, ClientHello, FileStatus, HashSetResponse,
        SendingPart, SendingPartI64,
    };
    use crate::packet::Packet;
    use crate::protocol::{
        ClientCommand, ClientCommandExt, ProtocolType, ServerCommand, BLOCK_SIZE,
    };
    use crate::server::SearchRequest;
    use crate::tags::{Tag, TagId, TagValue};
    use crate::upload::MAX_BLOCK_REQUESTS;
    use std::fs::File;
    use std::io::Read;
    use std::net::TcpListener;

    fn accept_download_peer(stream: &mut std::net::TcpStream, hash: [u8; 16]) {
        assert_eq!(
            Packet::read(stream).unwrap().command,
            ClientCommand::Hello as u8
        );
        ClientHello {
            user_hash: [0x44; 16],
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
        assert_eq!(
            Packet::read(stream).unwrap().command,
            ClientCommand::StartUploadRequest as u8
        );
        AcceptUploadRequest.to_packet().write(stream).unwrap();
    }

    fn wait_for<F: Fn() -> bool>(condition: F) -> bool {
        for _ in 0..250 {
            if condition() {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn upload_test_path(prefix: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "lphant-{prefix}-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn start_upload_test_service() -> (Ed2kService, SocketAddr) {
        let mut config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        config.listen_port = Some(0);
        config.reconnect_delay = Duration::from_millis(50);
        let service = Ed2kService::start(config).unwrap();
        let addr = service.listen_addr().expect("upload listener");
        (service, addr)
    }

    fn local_connect(addr: SocketAddr) -> std::net::TcpStream {
        let target = if addr.ip().is_unspecified() {
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), addr.port())
        } else {
            addr
        };
        std::net::TcpStream::connect(target).unwrap()
    }

    fn accept_upload_client(addr: SocketAddr, user_hash: [u8; 16]) -> Connection {
        let stream = local_connect(addr);
        let mut connection = Connection::from_stream(stream);
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let hello = ClientHello {
            user_hash,
            user_id: 0,
            tcp_port: 5000,
            user_name: format!("peer-{:02x}", user_hash[0]),
            udp_port: 0,
            server_ip: 0,
            server_port: 0,
            response: false,
        };
        connection.send(&hello.to_packet()).unwrap();
        let answer = connection.recv().unwrap();
        assert_eq!(answer.command, ClientCommand::HelloAnswer as u8);
        connection
    }

    fn ident_payload(name: &str) -> Vec<u8> {
        let mut payload = vec![0u8; 30];
        payload.extend_from_slice(&(name.len() as u16).to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&0u16.to_le_bytes());
        payload
    }

    fn result_payload(name: &str, size: u32) -> Vec<u8> {
        let mut payload = 1u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0xCC; 16]);
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&5000u16.to_le_bytes());
        payload.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(TagId::Id(1), TagValue::String(name.into()))
            .write(&mut payload)
            .unwrap();
        Tag::new(TagId::Id(2), TagValue::Uint32(size))
            .write(&mut payload)
            .unwrap();
        payload
    }

    #[test]
    fn connects_logs_in_searches_and_reconnects() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            // First connection: login, ident, IDChange, search.
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            Packet::new(
                ServerCommand::ServerIdent as u8,
                ident_payload("MockServer"),
            )
            .write(&mut stream)
            .unwrap();
            let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();

            let search = Packet::read(&mut stream).unwrap();
            assert_eq!(search.command, ServerCommand::SearchRequest as u8);
            let request = SearchRequest::new("mock");
            assert_eq!(search.payload, request.to_packet().payload);
            Packet::new(
                ServerCommand::SearchResult as u8,
                result_payload("mock.bin", 1234),
            )
            .write(&mut stream)
            .unwrap();
            Packet::new(
                ServerCommand::SearchResult as u8,
                0u32.to_le_bytes().to_vec(),
            )
            .write(&mut stream)
            .unwrap();

            let sources = Packet::read(&mut stream).unwrap();
            assert_eq!(sources.command, ServerCommand::GetSourcesObfu as u8);
            assert_eq!(sources.payload, [0xAB; 16]);
            let mut payload = [0xAB; 16].to_vec();
            payload.push(1);
            payload.extend_from_slice(&u32::from_le_bytes([10, 0, 0, 1]).to_le_bytes());
            payload.extend_from_slice(&5000u16.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, payload)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_millis(100));
            drop(stream);

            // Second connection after the first one drops.
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_millis(300));
        });

        let mut config = Ed2kConfig::new(addr);
        config.reconnect_delay = Duration::from_millis(50);
        let service = Ed2kService::start(config).unwrap();

        assert!(wait_for(|| service.status().client_id == Some(0x1234_5678)));
        let status = service.status();
        assert!(status.connected);
        assert!(wait_for(|| service
            .status()
            .server_name
            .as_deref()
            .is_some_and(|name| name == "MockServer")));

        let results = service
            .search("mock", Duration::from_secs(3))
            .expect("search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name(), Some("mock.bin"));
        assert_eq!(results[0].size(), Some(1234));

        let sources = service
            .request_sources([0xAB; 16], Duration::from_secs(3))
            .expect("sources");
        assert_eq!(
            sources,
            vec![Source {
                ip: u32::from_le_bytes([10, 0, 0, 1]),
                port: 5000,
                crypt_options: 0,
                user_hash: None,
            }]
        );
        assert_eq!(service.sources(&[0xAB; 16]), sources);

        // Wait for the mock server to close and the service to reconnect.
        assert!(wait_for(|| service.status().reconnects >= 1));
        assert!(wait_for(|| service.status().connected));

        server.join().unwrap();
    }

    #[test]
    fn requests_server_list_from_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x7F00_0001u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ServerCommand::GetServerList as u8);
            assert_eq!(request.command, 0x14);
            assert!(request.payload.is_empty());

            let mut payload = vec![2u8];
            payload.extend_from_slice(&u32::from_le_bytes([10, 0, 0, 2]).to_le_bytes());
            payload.extend_from_slice(&4661u16.to_le_bytes());
            payload.extend_from_slice(&u32::from_le_bytes([10, 0, 0, 3]).to_le_bytes());
            payload.extend_from_slice(&4662u16.to_le_bytes());
            Packet::new(ServerCommand::ServerList as u8, payload)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_millis(300));
        });

        let service = Ed2kService::start(Ed2kConfig::new(addr)).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let servers = service
            .request_server_list(Duration::from_secs(3))
            .expect("server list");
        assert_eq!(
            servers,
            vec![
                ServerListEntry {
                    ip: u32::from_le_bytes([10, 0, 0, 2]),
                    port: 4661,
                },
                ServerListEntry {
                    ip: u32::from_le_bytes([10, 0, 0, 3]),
                    port: 4662,
                },
            ]
        );

        drop(service);
        server.join().unwrap();
    }

    #[test]
    fn transfer_uses_sources_discovered_via_source_exchange() {
        let data: Vec<u8> = (0..20_000).map(|i| (i * 37 + 11) as u8).collect();
        let hash = lphant_core::md4::md4(&data);

        let b_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let b_addr = b_listener.local_addr().unwrap();
        let b_ip = match b_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let b_data = data.clone();
        let peer_b = thread::spawn(move || {
            let (mut stream, _) = b_listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x44; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer-b".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.protocol, ProtocolType::EMule);
            assert_eq!(request.command, ClientCommandExt::SourcesRequest as u8);
            assert_eq!(request.payload, hash);
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();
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
                            data: b_data[cursor as usize..next as usize].to_vec(),
                        }
                        .to_packet()
                        .write(&mut stream)
                        .unwrap();
                        cursor = next;
                    }
                }
            }
        });

        let a_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let a_addr = a_listener.local_addr().unwrap();
        let a_ip = match a_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer_a = thread::spawn(move || {
            let (mut stream, _) = a_listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x33; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer-a".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.protocol, ProtocolType::EMule);
            assert_eq!(request.command, ClientCommandExt::SourcesRequest as u8);
            assert_eq!(request.payload, hash);
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            SourcesResult {
                file_hash: hash,
                sources: vec![Source::plain(b_ip, b_addr.port())],
            }
            .to_packet(2)
            .write(&mut stream)
            .unwrap();
            Packet::new(ClientCommand::FileRequestAnswerNoFile as u8, hash.to_vec())
                .write(&mut stream)
                .unwrap();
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
            while Packet::read(&mut stream).is_ok() {}
        });

        let service = Ed2kService::start(Ed2kConfig::new(server_addr)).unwrap();
        assert!(wait_for(|| service.status().connected));
        let path = std::env::temp_dir().join(format!(
            "lphant-source-exchange-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let download = Download::new(hash, data.len() as u64, Vec::new());
        let count = service
            .download(
                download,
                path.clone(),
                vec![Source::plain(a_ip, a_addr.port())],
                1,
            )
            .expect("download");
        assert_eq!(count, 1);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;
        while Instant::now() < deadline && !completed {
            for event in service.take_events() {
                if let TransferEvent::Completed { download, .. } = event {
                    assert!(download.is_complete());
                    completed = true;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(completed, "source exchange did not complete the transfer");
        assert!(wait_for(|| service
            .sources(&hash)
            .iter()
            .any(|source| source.port == b_addr.port())));
        let mut store = PartFileStore::open(&path).unwrap();
        assert_eq!(store.read_at(0, data.len()).unwrap(), data);
        drop(service);
        let _ = std::fs::remove_file(&path);
        peer_a.join().unwrap();
        peer_b.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn source_request_falls_back_to_plain_get_sources() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let hash = [0xCD; 16];
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            let obfuscated = Packet::read(&mut stream).unwrap();
            assert_eq!(obfuscated.command, ServerCommand::GetSourcesObfu as u8);
            let plain = Packet::read(&mut stream).unwrap();
            assert_eq!(plain.command, ServerCommand::GetSources as u8);
            assert_eq!(plain.payload, hash);
            let mut payload = hash.to_vec();
            payload.push(1);
            payload.extend_from_slice(&u32::from_le_bytes([10, 0, 0, 2]).to_le_bytes());
            payload.extend_from_slice(&5002u16.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, payload)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_millis(100));
        });
        let service = Ed2kService::start(Ed2kConfig::new(addr)).unwrap();
        assert!(wait_for(|| service.status().connected));
        let sources = service
            .request_sources(hash, Duration::from_secs(3))
            .expect("sources");
        assert_eq!(
            sources,
            vec![Source {
                ip: u32::from_le_bytes([10, 0, 0, 2]),
                port: 5002,
                crypt_options: 0,
                user_hash: None,
            }]
        );
        server.join().unwrap();
    }

    #[test]
    fn read_timeout_preserves_partial_chunk_progress() {
        let data: Vec<u8> = (0..200_000).map(|i| (i * 41 + 13) as u8).collect();
        let hash = lphant_core::md4::md4(&data);
        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let first_block = data[..BLOCK_SIZE as usize].to_vec();
        let peer = thread::spawn(move || {
            let (mut stream, _) = peer_listener.accept().unwrap();
            accept_download_peer(&mut stream, hash);
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::RequestParts as u8);
            let request = BlockRequest::parse(&request.payload).unwrap();
            assert_eq!(
                request.blocks,
                vec![(0, BLOCK_SIZE as u32), (BLOCK_SIZE as u32, 200_000)]
            );
            SendingPart {
                file_hash: hash,
                start: 0,
                end: BLOCK_SIZE as u32,
                data: first_block,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            thread::sleep(Duration::from_millis(500));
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
            while Packet::read(&mut stream).is_ok() {}
        });
        let mut config = Ed2kConfig::new(server_addr);
        config.peer_read_timeout = Duration::from_millis(100);
        config.peer_connect_timeout = Duration::from_secs(1);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().connected));
        let path = std::env::temp_dir().join(format!(
            "lphant-partial-timeout-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let download = Download::new(hash, data.len() as u64, Vec::new());
        let count = service
            .download(
                download,
                path.clone(),
                vec![Source::plain(peer_ip, peer_addr.port())],
                1,
            )
            .expect("download");
        assert_eq!(count, 1);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut max_progress = 0;
        let mut failed = false;
        while Instant::now() < deadline && !failed {
            for event in service.take_events() {
                match event {
                    TransferEvent::Progress { download, .. } => {
                        max_progress = max_progress.max(download.progress_bytes());
                    }
                    TransferEvent::Failed { .. } => failed = true,
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(failed, "transfer did not fail after timeout");
        assert_eq!(
            max_progress, BLOCK_SIZE,
            "partial block progress was discarded on read timeout"
        );
        let (failures, cooldown) = service.source_health(&hash, peer_ip, peer_addr.port());
        assert_eq!(failures, 1);
        assert!(cooldown.is_some());
        drop(service);
        let _ = std::fs::remove_file(&path);
        peer.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn quarantined_sources_are_not_dialed_and_all_dead_returns_zero() {
        let dead_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        dead_listener.set_nonblocking(true).unwrap();
        let live_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        live_listener.set_nonblocking(true).unwrap();
        let dead_addr = dead_listener.local_addr().unwrap();
        let live_addr = live_listener.local_addr().unwrap();
        let source_from = |addr: SocketAddr| match addr {
            SocketAddr::V4(address) => {
                Source::plain(u32::from_le_bytes(address.ip().octets()), address.port())
            }
            SocketAddr::V6(_) => unreachable!(),
        };

        let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_addr = server_listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = server_listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x7F00_0003u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            while Packet::read(&mut stream).is_ok() {}
        });
        let mut config = Ed2kConfig::new(server_addr);
        config.peer_connect_timeout = Duration::from_millis(100);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().connected));

        let file_hash = [0xAD; 16];
        let dead_source = source_from(dead_addr);
        let live_source = source_from(live_addr);
        lock(&service.dead_sources).mark_dead(
            &file_hash,
            dead_source,
            FailureKind::Transient,
            Instant::now(),
        );
        let path = std::env::temp_dir().join(format!(
            "lphant-dead-source-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let download = Download::new(file_hash, 100, vec![]);
        let count = service
            .download(
                download.clone(),
                path.clone(),
                vec![dead_source, live_source],
                1,
            )
            .unwrap();
        assert_eq!(count, 1);

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut live_connected = false;
        while Instant::now() < deadline && !live_connected {
            live_connected = live_listener.accept().is_ok();
            thread::sleep(Duration::from_millis(10));
        }
        assert!(live_connected, "live source was not dialed");
        assert!(
            dead_listener.accept().is_err(),
            "quarantined source must not be dialed"
        );

        // When every candidate is quarantined the service reports zero
        // immediately instead of starting a retry loop.
        let dead_file = [0xAE; 16];
        let mut dead = lock(&service.dead_sources);
        dead.mark_dead(
            &dead_file,
            dead_source,
            FailureKind::Transient,
            Instant::now(),
        );
        dead.mark_dead(
            &dead_file,
            live_source,
            FailureKind::Transient,
            Instant::now(),
        );
        drop(dead);
        let count = service
            .download(
                Download::new(dead_file, 100, vec![]),
                path.clone(),
                vec![dead_source, live_source],
                1,
            )
            .unwrap();
        assert_eq!(count, 0);
        assert_eq!(service.dead_source_count(&dead_file), 2);
        assert!(service.next_source_retry(&dead_file).is_some());

        drop(service);
        let _ = std::fs::remove_file(&path);
        server.join().unwrap();
    }

    #[test]
    fn max_sources_per_file_caps_queued_sources() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x7F00_0002u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            while Packet::read(&mut stream).is_ok() {}
        });
        let mut config = Ed2kConfig::new(server_addr);
        config.max_sources_per_file = 2;
        config.peer_connect_timeout = Duration::from_millis(50);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().connected));
        let path = std::env::temp_dir().join(format!(
            "lphant-max-sources-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let sources = (0..5)
            .map(|port| Source::plain(u32::from_le_bytes([127, 0, 0, 1]), 40000 + port))
            .collect();
        let download = Download::new([0xAB; 16], 100, vec![]);
        let count = service
            .download(download, path.clone(), sources, 1)
            .unwrap();
        assert_eq!(count, 2);
        drop(service);
        let _ = std::fs::remove_file(&path);
        let _ = listener; // server thread exits when the stream closes
        server.join().unwrap();
    }

    #[test]
    fn dead_sources_are_filtered_per_file_and_cleared_on_success() {
        let file_a = [0xAA; 16];
        let file_b = [0xBB; 16];
        let source_a = Source::plain(u32::from_le_bytes([10, 0, 0, 1]), 5000);
        let source_b = Source::plain(u32::from_le_bytes([10, 0, 0, 2]), 5001);
        let dead = Mutex::new(DeadSources::default());
        let known = Mutex::new(HashMap::new());
        let timeout = io::Error::new(io::ErrorKind::TimedOut, "read timeout");

        note_source_failure(&dead, &known, &file_a, source_a, &timeout);
        let mut sources = vec![source_a, source_b];
        filter_dead_sources(&file_a, &mut sources, &dead, None, Instant::now());
        assert_eq!(sources, vec![source_b]);

        // Quarantine is per file: another file can still try source_a.
        let mut sources = vec![source_a, source_b];
        filter_dead_sources(&file_b, &mut sources, &dead, None, Instant::now());
        assert_eq!(sources.len(), 2);

        // With every source dead the candidate set is empty (no busy retry).
        note_source_failure(&dead, &known, &file_a, source_b, &timeout);
        let mut sources = vec![source_a, source_b];
        filter_dead_sources(&file_a, &mut sources, &dead, None, Instant::now());
        assert!(sources.is_empty());

        note_source_success(&dead, &file_a, source_a);
        let mut sources = vec![source_a];
        filter_dead_sources(&file_a, &mut sources, &dead, None, Instant::now());
        assert_eq!(sources.len(), 1);
    }

    #[test]
    fn ingest_known_sources_skips_dead_and_caps_cache() {
        let file_hash = [0xAB; 16];
        let now = Instant::now();
        let dead_source = Source::plain(u32::from_le_bytes([10, 0, 0, 1]), 5100);
        let live_source = Source::plain(u32::from_le_bytes([10, 0, 0, 2]), 5101);
        let dead = Mutex::new(DeadSources::default());
        {
            let mut guard = dead.lock().unwrap();
            guard.mark_dead(&file_hash, dead_source, FailureKind::Transient, now);
        }
        let known = Mutex::new(HashMap::new());
        let live = ingest_known_sources(
            &known,
            file_hash,
            vec![dead_source, live_source],
            1,
            &dead,
            None,
            now,
        );
        assert_eq!(live, vec![live_source]);
        assert_eq!(lock(&known)[&file_hash], vec![live_source]);

        // Once the TTL expires, a server/SourceExchange reply can re-add it.
        let later = now + Duration::from_secs(61);
        let live =
            ingest_known_sources(&known, file_hash, vec![dead_source], 2, &dead, None, later);
        assert_eq!(live, vec![dead_source]);
    }

    #[test]
    fn failure_kind_separates_protocol_and_transport_errors() {
        let hard = io::Error::new(io::ErrorKind::InvalidData, "no file");
        let transient = io::Error::new(io::ErrorKind::TimedOut, "read timeout");
        assert_eq!(failure_kind(&hard), FailureKind::Hard);
        assert_eq!(failure_kind(&transient), FailureKind::Transient);
    }

    #[test]
    fn upload_peer_answers_source_exchange_without_requester() {
        let hash = [0x77; 16];
        let requester_ip = u32::from_le_bytes([10, 0, 0, 50]);
        let requester_port = 6000u16;
        let known = Source {
            ip: u32::from_le_bytes([10, 0, 0, 51]),
            port: 6001,
            crypt_options: 0,
            user_hash: Some([0x55; 16]),
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let config = Ed2kConfig::new(addr);
        let shared = Arc::new(Mutex::new(HashMap::new()));
        let sources = Arc::new(Mutex::new(HashMap::from([(
            hash,
            vec![Source::plain(requester_ip, requester_port), known],
        )])));
        let shared_generation = Arc::new(AtomicU64::new(1));
        let open_files = Arc::new(SharedOpenFileCache::default());
        let uploads = Arc::new(Mutex::new(UploadQueue::new(4)));
        let fair_uploads = Arc::new(Mutex::new(UploadFairQueue::default()));
        let credits = Arc::new(Mutex::new(CreditLedger::default()));
        let upload_stats = Arc::new(Mutex::new(UploadStats::new(
            None,
            UPLOAD_STATS_FLUSH_INTERVAL,
        )));
        let reputation = Arc::new(Mutex::new(PeerReputation::default()));
        let worker = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_upload_peer(
                stream,
                &config,
                &shared,
                &shared_generation,
                &open_files,
                &sources,
                &uploads,
                &fair_uploads,
                &credits,
                &upload_stats,
                &reputation,
            );
        });
        let mut client = Connection::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let hello = ClientHello {
            user_hash: [0x66; 16],
            user_id: requester_ip,
            tcp_port: requester_port,
            user_name: "requester".to_string(),
            udp_port: 0,
            server_ip: 0,
            server_port: 0,
            response: false,
        };
        client.send(&hello.to_packet()).unwrap();
        let answer = client.recv().unwrap();
        assert_eq!(answer.command, ClientCommand::HelloAnswer as u8);
        client
            .send(&SourcesRequest { file_hash: hash }.to_packet())
            .unwrap();
        let reply = client.recv().unwrap();
        assert_eq!(reply.protocol, ProtocolType::EMule);
        assert_eq!(reply.command, ClientCommandExt::SourcesResult as u8);
        let result = SourcesResult::parse(&reply.payload, 2).unwrap();
        assert_eq!(result.file_hash, hash);
        assert_eq!(result.sources, vec![known]);
        drop(client);
        worker.join().unwrap();
    }

    #[test]
    fn invalid_initial_source_is_filtered_before_server_lookup() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let requested = Arc::new(AtomicBool::new(false));
        let server_requested = Arc::clone(&requested);
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            let packet = Packet::read(&mut stream).unwrap();
            assert!(
                packet.command == ServerCommand::GetSourcesObfu as u8
                    || packet.command == ServerCommand::GetSources as u8
            );
            let hash = [0xEF; 16];
            assert_eq!(packet.payload, hash);
            server_requested.store(true, Ordering::Relaxed);
            let mut reply = hash.to_vec();
            reply.push(1);
            reply.extend_from_slice(&u32::from_le_bytes([10, 0, 0, 5]).to_le_bytes());
            reply.extend_from_slice(&5005u16.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, reply)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_millis(500));
        });
        let service = Ed2kService::start(Ed2kConfig::new(addr)).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));
        let hash = [0xEF; 16];
        let path = std::env::temp_dir().join(format!(
            "lphant-invalid-source-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let download = Download::new(hash, 1_000, Vec::new());
        let invalid = Source {
            ip: 0,
            port: 0,
            crypt_options: 0,
            user_hash: None,
        };
        let count = service
            .download(download, path.clone(), vec![invalid], 1)
            .expect("download");
        assert_eq!(count, 1);
        assert!(requested.load(Ordering::Relaxed));
        service.cancel_transfer(&hash);
        let _ = std::fs::remove_file(&path);
        server.join().unwrap();
    }

    #[test]
    fn service_downloads_from_a_server_source() {
        let data: Vec<u8> = (0..20_000).map(|i| (i * 31 + 7) as u8).collect();
        let hash = lphant_core::md4::md4(&data);

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = peer_listener.accept().unwrap();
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

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ServerCommand::GetSourcesObfu as u8);
            let mut payload = hash.to_vec();
            payload.push(1);
            payload.extend_from_slice(&peer_ip.to_le_bytes());
            payload.extend_from_slice(&peer_addr.port().to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, payload)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_secs(2));
        });

        let service = Ed2kService::start(Ed2kConfig::new(server_addr)).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let path = std::env::temp_dir().join(format!(
            "lphant-service-transfer-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        let sources = service
            .download(download, path.clone(), Vec::new(), 1)
            .expect("download");
        assert_eq!(sources, 1);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;
        while Instant::now() < deadline && !completed {
            for event in service.take_events() {
                if let TransferEvent::Completed { download, .. } = event {
                    assert!(download.is_complete());
                    completed = true;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(completed, "transfer did not complete");

        let mut store = PartFileStore::open(&path).unwrap();
        assert_eq!(store.read_at(0, data.len()).unwrap(), data);
        let _ = std::fs::remove_file(&path);

        drop(service);
        peer.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn transfer_worker_bounds_peer_connect_timeout() {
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
            thread::sleep(Duration::from_millis(500));
        });

        let mut config = Ed2kConfig::new(server_addr);
        assert_eq!(config.peer_connect_timeout, Duration::from_secs(3));
        config.peer_connect_timeout = Duration::from_millis(50);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let path = std::env::temp_dir().join(format!(
            "lphant-connect-timeout-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let download = Download::new([0x11; 16], 100, vec![[0x11; 16]]);
        let unreachable = Source {
            ip: u32::from_le_bytes([192, 0, 2, 1]),
            port: 9,
            crypt_options: 0,
            user_hash: None,
        };
        let started = Instant::now();
        let count = service
            .download(download, path.clone(), vec![unreachable], 1)
            .expect("download command accepted");
        assert_eq!(count, 1);

        let mut failed = None;
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline && failed.is_none() {
            for event in service.take_events() {
                if let TransferEvent::Failed { error, .. } = event {
                    failed = Some(error);
                }
            }
            if failed.is_none() {
                thread::sleep(Duration::from_millis(10));
            }
        }
        assert!(started.elapsed() < Duration::from_secs(2));
        let error = failed.expect("worker must report failure for TEST-NET source");
        assert!(error.contains("192.0.2.1:9"), "{error}");

        drop(service);
        server.join().unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn serves_shared_files_to_incoming_peers() {
        let data: Vec<u8> = (0..60_000u32).map(|i| (i * 17 + 5) as u8).collect();
        let hash = lphant_core::md4::md4(&data);
        let unique = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(format!("lphant-shared-{unique}.part"));
        let stats_path = std::env::temp_dir().join(format!("lphant-uploaded-{unique}.stats"));
        std::fs::write(&path, &data).unwrap();

        let mut config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        config.listen_port = Some(0);
        config.reconnect_delay = Duration::from_millis(50);
        config.upload_stats_path = Some(stats_path.clone());
        config.upload_stats_flush_interval = Duration::from_secs(60);
        let service = Ed2kService::start(config).unwrap();
        let listen_addr = service.listen_addr().expect("upload listener");
        service
            .share_file(hash, "shared.bin", data.len() as u64, path.clone())
            .unwrap();
        assert_eq!(service.shared_files().len(), 1);
        assert_eq!(service.shared_files()[0].name, "shared.bin");
        // The historical `share_file` API defaults to normal priority.
        assert_eq!(service.shared_files()[0].priority, PRIORITY_NORMAL);

        let expected = data.clone();
        let peer = thread::spawn(move || {
            let stream = local_connect(listen_addr);
            let mut connection = Connection::from_stream(stream);
            connection
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();

            let hello = ClientHello {
                user_hash: [9; 16],
                user_id: 0,
                tcp_port: 5000,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: false,
            }
            .to_packet();
            connection.send(&hello).unwrap();
            let answer = connection.recv().unwrap();
            assert_eq!(answer.command, ClientCommand::HelloAnswer as u8);

            let name_request = Packet::new(ClientCommand::FileRequest as u8, hash.to_vec());
            connection.send(&name_request).unwrap();
            let name_answer = connection.recv().unwrap();
            assert_eq!(name_answer.command, ClientCommand::FileRequestAnswer as u8);
            assert_eq!(&name_answer.payload[..16], &hash);
            let name_len = u16::from_le_bytes(name_answer.payload[16..18].try_into().unwrap());
            assert_eq!(
                &name_answer.payload[18..18 + name_len as usize],
                b"shared.bin"
            );

            let hashset_request = Packet::new(ClientCommand::HashSetRequest as u8, hash.to_vec());
            connection.send(&hashset_request).unwrap();
            let hashset_answer = connection.recv().unwrap();
            assert_eq!(hashset_answer.command, ClientCommand::HashSetAnswer as u8);
            let hashset = HashSetResponse::parse(&hashset_answer.payload).unwrap();
            assert_eq!(hashset.file_hash, hash);
            assert_eq!(hashset.hashes, vec![hash]);

            let set = SetRequestFileId { file_hash: hash }.to_packet();
            connection.send(&set).unwrap();
            let status_packet = connection.recv().unwrap();
            assert_eq!(status_packet.command, ClientCommand::FileState as u8);
            let status = FileStatus::parse(&status_packet.payload, true).unwrap();
            assert_eq!(status.file_hash, Some(hash));
            assert!(status.chunks.is_empty());

            let start = StartUploadRequest { file_hash: hash }.to_packet();
            connection.send(&start).unwrap();
            let accept = connection.recv().unwrap();
            assert_eq!(accept.command, ClientCommand::AcceptUploadRequest as u8);

            let request = BlockRequest {
                file_hash: hash,
                blocks: vec![(0, expected.len() as u32)],
            }
            .to_packet();
            connection.send(&request).unwrap();

            let mut received = Vec::new();
            while received.len() < expected.len() {
                let packet = connection.recv().unwrap();
                if packet.command != ClientCommand::SendingPart as u8 {
                    continue;
                }
                let part = SendingPart::parse(&packet.payload).unwrap();
                assert_eq!(part.file_hash, hash);
                received.extend_from_slice(&part.data);
            }
            assert_eq!(received, expected);
        });

        peer.join().unwrap();
        assert!(wait_for(|| service.uploaded_bytes() >= data.len() as u64));
        assert!(wait_for(
            || service.uploaded_for_file(&hash) >= data.len() as u64
        ));
        // Counters stay in memory until the debounce interval or service stop.
        assert!(!stats_path.exists());
        service.unshare_file(&hash);
        assert!(service.shared_files().is_empty());
        drop(service);
        let saved = std::fs::read_to_string(&stats_path).unwrap();
        assert!(
            saved.contains(&format!("{} {}", hex(&hash), data.len())),
            "{saved}"
        );
        let loaded = load_upload_stats(&stats_path);
        assert_eq!(loaded.get(&hash).copied(), Some(data.len() as u64));
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(stats_path);
    }

    #[test]
    fn upload_stats_debounces_and_flushes_when_due() {
        let hash = [0x9D; 16];
        let stats_path = upload_test_path("stats-debounce");
        let _ = std::fs::remove_file(&stats_path);
        let mut stats = UploadStats::new(Some(stats_path.clone()), Duration::from_millis(500));

        stats.add(hash, 100);
        assert_eq!(stats.uploaded_for(&hash), 100);
        assert!(!stats_path.exists(), "add must not persist immediately");
        let start = stats.last_save;
        stats.flush_if_due(start + Duration::from_millis(100));
        assert!(
            !stats_path.exists(),
            "flush before interval must be skipped"
        );

        stats.add(hash, 50);
        stats.flush_if_due(start + Duration::from_millis(499));
        assert!(!stats_path.exists(), "still before the debounce interval");
        stats.flush_if_due(start + Duration::from_millis(500));
        assert_eq!(
            load_upload_stats(&stats_path).get(&hash).copied(),
            Some(150)
        );

        stats.add(hash, 25);
        assert_eq!(stats.uploaded_for(&hash), 175);
        stats.flush();
        assert_eq!(
            load_upload_stats(&stats_path).get(&hash).copied(),
            Some(175)
        );
        let reloaded = UploadStats::new(Some(stats_path.clone()), Duration::from_secs(60));
        assert_eq!(reloaded.uploaded_for(&hash), 175);
        let _ = std::fs::remove_file(stats_path);
    }

    #[test]
    fn upload_stats_flushes_periodically_while_service_runs() {
        let hash = [0x9E; 16];
        let data = vec![0x5Au8; 4096];
        let path = upload_test_path("stats-periodic");
        let stats_path = upload_test_path("stats-periodic-persist");
        let _ = std::fs::remove_file(&stats_path);
        std::fs::write(&path, &data).unwrap();

        let mut config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        config.listen_port = Some(0);
        config.reconnect_delay = Duration::from_millis(50);
        config.upload_stats_path = Some(stats_path.clone());
        config.upload_stats_flush_interval = Duration::from_millis(50);
        let service = Ed2kService::start(config).unwrap();
        let addr = service.listen_addr().expect("upload listener");
        service
            .share_file(hash, "periodic.bin", data.len() as u64, path.clone())
            .unwrap();

        let mut connection = accept_upload_client(addr, [0x7A; 16]);
        send_upload_start_and_request(&mut connection, hash, (0, data.len() as u32));
        assert_eq!(recv_upload_payload(&mut connection, data.len()), data);
        assert!(wait_for(
            || service.uploaded_for_file(&hash) == data.len() as u64
        ));
        assert!(wait_for(|| stats_path.exists()));
        assert_eq!(
            load_upload_stats(&stats_path).get(&hash).copied(),
            Some(data.len() as u64)
        );

        drop(connection);
        drop(service);
        assert_eq!(
            load_upload_stats(&stats_path).get(&hash).copied(),
            Some(data.len() as u64)
        );
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(stats_path);
    }

    #[test]
    fn two_upload_peers_complete_with_fair_shared_queue() {
        let hash = [0x91; 16];
        let block = BLOCK_SIZE as usize;
        let data: Vec<u8> = (0..block * 2 + 321).map(|i| (i * 29 + 7) as u8).collect();
        let path = upload_test_path("fair-upload");
        std::fs::write(&path, &data).unwrap();
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "fair.bin", data.len() as u64, path.clone())
            .unwrap();

        let expected = data[..block * 2].to_vec();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let mut peers = Vec::new();
        for id in 0u8..2 {
            let expected = expected.clone();
            let barrier = Arc::clone(&barrier);
            peers.push(thread::spawn(move || {
                let mut connection = accept_upload_client(addr, [id + 1; 16]);
                connection
                    .send(&StartUploadRequest { file_hash: hash }.to_packet())
                    .unwrap();
                assert_eq!(
                    connection.recv().unwrap().command,
                    ClientCommand::AcceptUploadRequest as u8
                );
                let request = BlockRequest {
                    file_hash: hash,
                    blocks: vec![(0, (block * 2) as u32)],
                }
                .to_packet();
                barrier.wait();
                connection.send(&request).unwrap();
                let mut received = Vec::new();
                let mut blocks = 0usize;
                while received.len() < expected.len() {
                    let packet = connection.recv().unwrap();
                    if packet.command != ClientCommand::SendingPart as u8 {
                        continue;
                    }
                    let part = SendingPart::parse(&packet.payload).unwrap();
                    assert_eq!(part.file_hash, hash);
                    blocks += 1;
                    received.extend_from_slice(&part.data);
                }
                assert_eq!(received, expected);
                assert_eq!(blocks, 2);
            }));
        }
        for peer in peers {
            peer.join().unwrap();
        }
        let total = (block * 2) as u64;
        assert!(wait_for(|| service.uploaded_bytes() == total * 2));
        assert!(wait_for(|| service.uploaded_for_file(&hash) == total * 2));
        assert_eq!(service.uploaded_bytes(), total * 2);
        assert_eq!(service.uploaded_for_file(&hash), total * 2);
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn cancel_transfer_clears_queued_upload_blocks() {
        let hash = [0x92; 16];
        let total_blocks = 40u64;
        let size = total_blocks * BLOCK_SIZE;
        let path = upload_test_path("cancel-upload");
        let file = File::create(&path).unwrap();
        file.set_len(size).unwrap();
        drop(file);
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "cancel.bin", size, path.clone())
            .unwrap();

        let mut connection = accept_upload_client(addr, [0x55; 16]);
        connection
            .send(&StartUploadRequest { file_hash: hash }.to_packet())
            .unwrap();
        assert_eq!(
            connection.recv().unwrap().command,
            ClientCommand::AcceptUploadRequest as u8
        );
        connection
            .send(
                &BlockRequest {
                    file_hash: hash,
                    blocks: vec![(0, size as u32)],
                }
                .to_packet(),
            )
            .unwrap();
        connection.send(&CancelTransfer.to_packet()).unwrap();

        let mut received_blocks = 0usize;
        let mut received_bytes = 0u64;
        loop {
            match connection.recv() {
                Ok(packet) if packet.command == ClientCommand::SendingPart as u8 => {
                    let part = SendingPart::parse(&packet.payload).unwrap();
                    received_blocks += 1;
                    received_bytes += part.data.len() as u64;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        assert!(
            received_blocks < total_blocks as usize,
            "cancel did not stop remaining blocks ({received_blocks})"
        );
        assert!(
            received_blocks <= 2,
            "too many blocks sent after queued cancel ({received_blocks})"
        );
        assert!(wait_for(|| !service.has_upload_activity()));
        assert_eq!(service.uploaded_bytes(), received_bytes);
        assert_eq!(service.uploaded_for_file(&hash), received_bytes);
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn upload_peer_request_over_256_blocks_is_rejected() {
        let hash = [0x93; 16];
        let size = (MAX_BLOCK_REQUESTS as u64 + 1) * BLOCK_SIZE;
        let path = upload_test_path("cap-upload");
        let file = File::create(&path).unwrap();
        file.set_len(size).unwrap();
        drop(file);
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "cap.bin", size, path.clone())
            .unwrap();

        let mut connection = accept_upload_client(addr, [0x56; 16]);
        connection
            .send(&StartUploadRequest { file_hash: hash }.to_packet())
            .unwrap();
        assert_eq!(
            connection.recv().unwrap().command,
            ClientCommand::AcceptUploadRequest as u8
        );
        connection
            .send(
                &BlockRequest {
                    file_hash: hash,
                    blocks: vec![(0, size as u32)],
                }
                .to_packet(),
            )
            .unwrap();
        if let Ok(packet) = connection.recv() {
            panic!(
                "oversized upload request unexpectedly got packet 0x{:02x}",
                packet.command
            );
        }
        assert!(wait_for(|| !service.has_upload_activity()));
        assert_eq!(service.uploaded_bytes(), 0);
        assert_eq!(service.uploaded_for_file(&hash), 0);
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn multiple_request_parts_accumulate_and_complete_in_order() {
        let hash = [0x94; 16];
        let block = BLOCK_SIZE as usize;
        let data: Vec<u8> = (0..block * 2).map(|i| (i * 11 + 3) as u8).collect();
        let path = upload_test_path("multi-upload");
        std::fs::write(&path, &data).unwrap();
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "multi.bin", data.len() as u64, path.clone())
            .unwrap();

        let mut connection = accept_upload_client(addr, [0x57; 16]);
        connection
            .send(&StartUploadRequest { file_hash: hash }.to_packet())
            .unwrap();
        assert_eq!(
            connection.recv().unwrap().command,
            ClientCommand::AcceptUploadRequest as u8
        );
        for (start, end) in [(0u32, block as u32), (block as u32, (block * 2) as u32)] {
            connection
                .send(
                    &BlockRequest {
                        file_hash: hash,
                        blocks: vec![(start, end)],
                    }
                    .to_packet(),
                )
                .unwrap();
        }
        let mut received = Vec::new();
        while received.len() < data.len() {
            let packet = connection.recv().unwrap();
            if packet.command != ClientCommand::SendingPart as u8 {
                continue;
            }
            let part = SendingPart::parse(&packet.payload).unwrap();
            received.extend_from_slice(&part.data);
        }
        assert_eq!(received, data);
        assert!(wait_for(
            || service.uploaded_for_file(&hash) == data.len() as u64
        ));
        assert_eq!(service.uploaded_bytes(), data.len() as u64);
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    fn send_upload_start_and_request(
        connection: &mut Connection,
        hash: [u8; 16],
        range: (u32, u32),
    ) {
        connection
            .send(&StartUploadRequest { file_hash: hash }.to_packet())
            .unwrap();
        assert_eq!(
            connection.recv().unwrap().command,
            ClientCommand::AcceptUploadRequest as u8
        );
        connection
            .send(
                &BlockRequest {
                    file_hash: hash,
                    blocks: vec![range],
                }
                .to_packet(),
            )
            .unwrap();
    }

    fn recv_upload_payload(connection: &mut Connection, expected: usize) -> Vec<u8> {
        let mut received = Vec::new();
        while received.len() < expected {
            let packet = connection.recv().unwrap();
            if packet.command != ClientCommand::SendingPart as u8 {
                continue;
            }
            let part = SendingPart::parse(&packet.payload).unwrap();
            received.extend_from_slice(&part.data);
        }
        received
    }

    #[test]
    fn upload_blocks_reuse_open_file_cache_without_reopening() {
        let hash = [0x98; 16];
        let block = BLOCK_SIZE as usize;
        let data: Vec<u8> = (0..block + 1024).map(|i| (i * 31 + 9) as u8).collect();
        let path = upload_test_path("open-file-cache");
        std::fs::write(&path, &data).unwrap();
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "cached-open.bin", data.len() as u64, path.clone())
            .unwrap();
        assert!(service.open_files.is_empty());

        let mut connection = accept_upload_client(addr, [0x71; 16]);
        send_upload_start_and_request(&mut connection, hash, (0, data.len() as u32));
        let received = recv_upload_payload(&mut connection, data.len());
        assert_eq!(received, data);
        assert!(wait_for(
            || service.uploaded_for_file(&hash) == data.len() as u64
        ));
        assert!(service.open_files.contains(&hash));
        assert_eq!(service.open_files.len(), 1);
        assert_eq!(service.open_files.open_count(), 1);
        assert_eq!(service.open_files.hit_count(), 1);

        drop(connection);
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn upload_cache_invalidates_on_changed_file_and_path() {
        let hash = [0x99; 16];
        let path_a = upload_test_path("open-file-change-a");
        let path_b = upload_test_path("open-file-change-b");
        let data_a = vec![0x31u8; 1024];
        let changed_a = vec![0x42u8; 1200];
        let data_b = vec![0x53u8; 768];
        std::fs::write(&path_a, &data_a).unwrap();
        std::fs::write(&path_b, &data_b).unwrap();
        let (service, addr) = start_upload_test_service();
        service
            .share_file(
                hash,
                "changed-cache.bin",
                data_a.len() as u64,
                path_a.clone(),
            )
            .unwrap();
        let mut connection = accept_upload_client(addr, [0x72; 16]);
        send_upload_start_and_request(&mut connection, hash, (0, 256));
        assert_eq!(recv_upload_payload(&mut connection, 256), vec![0x31u8; 256]);
        assert_eq!(service.open_files.open_count(), 1);

        // Replacing the file contents behind the cache (size + mtime change)
        // reopens it before serving the next block.
        std::fs::write(&path_a, &changed_a).unwrap();
        connection
            .send(
                &BlockRequest {
                    file_hash: hash,
                    blocks: vec![(0, 256)],
                }
                .to_packet(),
            )
            .unwrap();
        assert_eq!(recv_upload_payload(&mut connection, 256), vec![0x42u8; 256]);
        assert_eq!(service.open_files.open_count(), 2);

        // Re-sharing the hash with a different path invalidates immediately.
        service
            .share_file(
                hash,
                "changed-cache.bin",
                data_b.len() as u64,
                path_b.clone(),
            )
            .unwrap();
        assert!(!service.open_files.contains(&hash));
        connection
            .send(
                &BlockRequest {
                    file_hash: hash,
                    blocks: vec![(0, 256)],
                }
                .to_packet(),
            )
            .unwrap();
        assert_eq!(recv_upload_payload(&mut connection, 256), vec![0x53u8; 256]);
        assert_eq!(service.open_files.open_count(), 3);

        drop(connection);
        drop(service);
        let _ = std::fs::remove_file(path_a);
        let _ = std::fs::remove_file(path_b);
    }

    #[test]
    fn unshare_invalidates_cached_open_file_and_stops_upload() {
        let hash = [0x9A; 16];
        let data = vec![0x61u8; 1024];
        let path = upload_test_path("open-file-unshare");
        std::fs::write(&path, &data).unwrap();
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "unshared.bin", data.len() as u64, path.clone())
            .unwrap();
        let mut connection = accept_upload_client(addr, [0x73; 16]);
        send_upload_start_and_request(&mut connection, hash, (0, 128));
        assert_eq!(recv_upload_payload(&mut connection, 128), vec![0x61u8; 128]);
        assert!(wait_for(|| service.uploaded_for_file(&hash) == 128));
        assert!(service.open_files.contains(&hash));

        service.unshare_file(&hash);
        assert!(!service.open_files.contains(&hash));
        connection
            .send(
                &BlockRequest {
                    file_hash: hash,
                    blocks: vec![(0, 128)],
                }
                .to_packet(),
            )
            .unwrap();
        assert!(connection.recv().is_err());
        assert_eq!(service.uploaded_for_file(&hash), 128);
        assert_eq!(service.uploaded_bytes(), 128);

        drop(connection);
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn concurrent_upload_peers_share_cached_open_file() {
        let hash = [0x9B; 16];
        let block = BLOCK_SIZE as usize;
        let data: Vec<u8> = (0..block * 2).map(|i| (i * 13 + 5) as u8).collect();
        let path = upload_test_path("open-file-concurrent");
        std::fs::write(&path, &data).unwrap();
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "concurrent.bin", data.len() as u64, path.clone())
            .unwrap();
        let generation = service.shared_generation.load(Ordering::Acquire);
        service
            .open_files
            .acquire(&hash, generation, || {
                Some((path.clone(), data.len() as u64))
            })
            .unwrap()
            .expect("prewarmed open file");
        assert_eq!(service.open_files.open_count(), 1);

        let expected = data[block..block + 4096].to_vec();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let mut peers = Vec::new();
        for id in 0u8..2 {
            let expected = expected.clone();
            let barrier = Arc::clone(&barrier);
            peers.push(thread::spawn(move || {
                let mut connection = accept_upload_client(addr, [id + 0x80; 16]);
                send_upload_start_and_request(
                    &mut connection,
                    hash,
                    (block as u32, (block + 4096) as u32),
                );
                barrier.wait();
                assert_eq!(
                    recv_upload_payload(&mut connection, expected.len()),
                    expected
                );
            }));
        }
        for peer in peers {
            peer.join().unwrap();
        }
        assert_eq!(service.open_files.open_count(), 1);
        assert!(service.open_files.hit_count() >= 2);
        assert!(wait_for(
            || service.uploaded_for_file(&hash) == (4096 * 2) as u64
        ));
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn upload_peer_above_four_gib_uses_i64_request_and_part() {
        use std::io::{Seek, SeekFrom, Write as _};

        let hash = [0x95; 16];
        let start = u32::MAX as u64 + 4_096;
        let block_len = 4_096u64;
        let end = start + block_len;
        let path = upload_test_path("i64-upload");
        let mut file = File::create(&path).unwrap();
        file.set_len(end).unwrap();
        file.seek(SeekFrom::Start(start)).unwrap();
        file.write_all(b"far-away").unwrap();
        drop(file);
        let (service, addr) = start_upload_test_service();
        service
            .share_file(hash, "i64.bin", end, path.clone())
            .unwrap();

        let mut connection = accept_upload_client(addr, [0x58; 16]);
        connection
            .send(&StartUploadRequest { file_hash: hash }.to_packet())
            .unwrap();
        assert_eq!(
            connection.recv().unwrap().command,
            ClientCommand::AcceptUploadRequest as u8
        );
        connection
            .send(
                &BlockRequestI64 {
                    file_hash: hash,
                    blocks: vec![(start, end)],
                }
                .to_packet(),
            )
            .unwrap();
        let packet = connection.recv().unwrap();
        assert_eq!(packet.protocol, ProtocolType::EMule);
        assert_eq!(packet.command, ClientCommandExt::SendingPartI64 as u8);
        let part = SendingPartI64::parse(&packet.payload).unwrap();
        assert_eq!(part.file_hash, hash);
        assert_eq!(part.start, start);
        assert_eq!(part.end, end);
        assert_eq!(&part.data[..8], b"far-away");
        assert!(part.data[8..].iter().all(|&byte| byte == 0));
        assert!(wait_for(|| service.uploaded_for_file(&hash) == block_len));
        assert_eq!(service.uploaded_bytes(), block_len);
        drop(connection);
        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn stalled_upload_peer_does_not_block_another_peer_or_locks() {
        let file_a_hash = [0x96; 16];
        let file_b_hash = [0x97; 16];
        let block = BLOCK_SIZE;
        let size_a = 200 * block;
        let data_b: Vec<u8> = (0..block).map(|i| (i * 3 + 1) as u8).collect();
        let path_a = upload_test_path("stalled-a");
        let path_b = upload_test_path("stalled-b");
        let file = File::create(&path_a).unwrap();
        file.set_len(size_a).unwrap();
        drop(file);
        std::fs::write(&path_b, &data_b).unwrap();
        let (service, addr) = start_upload_test_service();
        service
            .share_file(file_a_hash, "a.bin", size_a, path_a.clone())
            .unwrap();
        service
            .share_file(file_b_hash, "b.bin", data_b.len() as u64, path_b.clone())
            .unwrap();

        let (release_tx, release_rx) = mpsc::channel();
        let stalled = thread::spawn(move || {
            let mut connection = accept_upload_client(addr, [0x61; 16]);
            connection
                .send(
                    &StartUploadRequest {
                        file_hash: file_a_hash,
                    }
                    .to_packet(),
                )
                .unwrap();
            assert_eq!(
                connection.recv().unwrap().command,
                ClientCommand::AcceptUploadRequest as u8
            );
            connection
                .send(
                    &BlockRequest {
                        file_hash: file_a_hash,
                        blocks: vec![(0, size_a as u32)],
                    }
                    .to_packet(),
                )
                .unwrap();
            // Never read the SendingPart stream until the other peer finishes.
            let _ = release_rx.recv_timeout(Duration::from_secs(10));
            drop(connection);
        });

        assert!(wait_for(|| service.uploaded_for_file(&file_a_hash) > 0));
        thread::sleep(Duration::from_millis(200));
        assert!(
            service.uploads.try_lock().is_ok(),
            "upload queue lock held during stalled send"
        );
        assert!(
            service.credits.try_lock().is_ok(),
            "credit ledger lock held during stalled send"
        );

        let mut connection = accept_upload_client(addr, [0x62; 16]);
        connection
            .send(
                &StartUploadRequest {
                    file_hash: file_b_hash,
                }
                .to_packet(),
            )
            .unwrap();
        assert_eq!(
            connection.recv().unwrap().command,
            ClientCommand::AcceptUploadRequest as u8
        );
        connection
            .send(
                &BlockRequest {
                    file_hash: file_b_hash,
                    blocks: vec![(0, data_b.len() as u32)],
                }
                .to_packet(),
            )
            .unwrap();
        let mut received = Vec::new();
        while received.len() < data_b.len() {
            let packet = connection.recv().unwrap();
            if packet.command != ClientCommand::SendingPart as u8 {
                continue;
            }
            let part = SendingPart::parse(&packet.payload).unwrap();
            received.extend_from_slice(&part.data);
        }
        assert_eq!(received, data_b);
        assert!(wait_for(
            || service.uploaded_for_file(&file_b_hash) == data_b.len() as u64
        ));
        let _ = release_tx.send(());
        stalled.join().unwrap();
        drop(connection);
        assert!(wait_for(|| !service.has_upload_activity()));
        drop(service);
        let _ = std::fs::remove_file(path_a);
        let _ = std::fs::remove_file(path_b);
    }

    #[test]
    fn rejects_unshared_file_id_with_no_file() {
        let mut config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        config.listen_port = Some(0);
        config.reconnect_delay = Duration::from_millis(50);
        let service = Ed2kService::start(config).unwrap();
        let listen_addr = service.listen_addr().expect("upload listener");
        let missing = [0x99; 16];

        let peer = thread::spawn(move || {
            let stream = local_connect(listen_addr);
            let mut connection = Connection::from_stream(stream);
            connection
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            connection
                .send(
                    &ClientHello {
                        user_hash: [7; 16],
                        user_id: 0,
                        tcp_port: 5000,
                        user_name: "peer".to_string(),
                        udp_port: 0,
                        server_ip: 0,
                        server_port: 0,
                        response: false,
                    }
                    .to_packet(),
                )
                .unwrap();
            assert_eq!(
                connection.recv().unwrap().command,
                ClientCommand::HelloAnswer as u8
            );
            for request in [
                SetRequestFileId { file_hash: missing }.to_packet(),
                Packet::new(ClientCommand::HashSetRequest as u8, missing.to_vec()),
                Packet::new(ClientCommand::FileRequest as u8, missing.to_vec()),
            ] {
                connection.send(&request).unwrap();
                let reply = connection.recv().unwrap();
                assert_eq!(reply.command, ClientCommand::FileRequestAnswerNoFile as u8);
                assert_eq!(reply.payload, missing);
            }
        });

        peer.join().unwrap();
        drop(service);
    }

    #[test]
    fn hashset_answer_for_multi_chunk_file_contains_part_hashes() {
        let first = vec![0x11u8; PART_SIZE as usize];
        let second = vec![0x22u8; 1000];
        let mut data = first.clone();
        data.extend_from_slice(&second);
        let first_hash = md4(&first);
        let second_hash = md4(&second);
        let mut joined = first_hash.to_vec();
        joined.extend_from_slice(&second_hash);
        let file_hash = md4(&joined);

        let path = std::env::temp_dir().join(format!(
            "lphant-hashset-multi-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, &data).unwrap();
        let shared = SharedFile::new(file_hash, "multi.bin", data.len() as u64, path.clone());
        let packet = hashset_answer_packet(&shared).unwrap();
        assert_eq!(packet.command, ClientCommand::HashSetAnswer as u8);
        let parsed = HashSetResponse::parse(&packet.payload).unwrap();
        assert_eq!(parsed.file_hash, file_hash);
        assert_eq!(parsed.hashes, vec![first_hash, second_hash]);
        assert!(parsed.verify());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn hashset_answer_uses_cached_part_hashes_and_invalidates_on_changes() {
        let unique = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(format!("lphant-hashset-cache-{unique}.part"));
        let other_path = std::env::temp_dir().join(format!("lphant-hashset-other-{unique}.part"));
        let mut data = vec![0x33u8; PART_SIZE as usize];
        data.extend_from_slice(&[0x44u8; 512]);
        std::fs::write(&path, &data).unwrap();
        let actual = lphant_core::ed2k::hash_file_parts(&path).unwrap();
        assert_eq!(actual.part_hashes.len(), 2);

        // Seed deliberately different hashes: a cache hit must return them
        // without reading the file again.
        let cached = vec![[0xAAu8; 16], [0xBBu8; 16]];
        let mut shared = SharedFile::new(
            actual.file_hash,
            "cached.bin",
            data.len() as u64,
            path.clone(),
        );
        let modified = std::fs::metadata(&path)
            .ok()
            .and_then(|metadata| metadata.modified().ok());
        shared.seed_part_hashes(cached.clone(), data.len() as u64, modified);
        let packet = hashset_answer_packet(&shared).unwrap();
        let parsed = HashSetResponse::parse(&packet.payload).unwrap();
        assert_eq!(parsed.hashes, cached);
        assert!(!parsed.verify());

        // Touching/modifying the file invalidates by mtime and rehashes.
        std::thread::sleep(Duration::from_millis(20));
        let mut changed = vec![0x55u8; PART_SIZE as usize];
        changed.extend_from_slice(&[0x66u8; 512]);
        changed[PART_SIZE as usize] = 0x77;
        std::fs::write(&path, &changed).unwrap();
        let changed_hashes = lphant_core::ed2k::hash_file_parts(&path).unwrap();
        let (packet, new_cache) = hashset_answer_packet_with_cache(&shared).unwrap();
        let parsed = HashSetResponse::parse(&packet.payload).unwrap();
        assert_eq!(parsed.hashes, changed_hashes.part_hashes);
        assert_ne!(parsed.hashes, cached);
        assert!(new_cache.is_some());
        shared.part_hashes = new_cache;

        // Changing the path invalidates the previous cached metadata too.
        let other_data = vec![0x88u8; PART_SIZE as usize + 32];
        std::fs::write(&other_path, &other_data).unwrap();
        let other_hashes = lphant_core::ed2k::hash_file_parts(&other_path).unwrap();
        shared.path = other_path.clone();
        shared.size = other_data.len() as u64;
        let packet = hashset_answer_packet(&shared).unwrap();
        let parsed = HashSetResponse::parse(&packet.payload).unwrap();
        assert_eq!(parsed.hashes, other_hashes.part_hashes);

        // Changing only the registered size also invalidates.
        shared.part_hashes = Some(SharedPartHashCache {
            path: other_path.clone(),
            shared_size: shared.size,
            file_size: other_data.len() as u64,
            modified: std::fs::metadata(&other_path)
                .ok()
                .and_then(|metadata| metadata.modified().ok()),
            hashes: std::sync::Arc::from(cached.clone()),
        });
        shared.size = other_data.len() as u64 + 1;
        let packet = hashset_answer_packet(&shared).unwrap();
        let parsed = HashSetResponse::parse(&packet.payload).unwrap();
        assert_eq!(parsed.hashes, other_hashes.part_hashes);

        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(other_path);
    }

    #[test]
    fn hashset_request_caches_parts_from_shared_folder_seed() {
        let unique = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(format!("lphant-hashset-service-{unique}.part"));
        let mut data = vec![0x12u8; PART_SIZE as usize];
        data.extend_from_slice(&[0x34u8; 64]);
        std::fs::write(&path, &data).unwrap();
        let actual = lphant_core::ed2k::hash_file_parts(&path).unwrap();

        let mut config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        config.listen_port = Some(0);
        let service = Ed2kService::start(config).unwrap();
        let listen_addr = service.listen_addr().expect("upload listener");
        // Seed a fake part hash to prove OP_HASHSETREQUEST reuses the
        // SharedFolders cache instead of reading the file.
        let seeded = vec![[0xCCu8; 16], [0xDDu8; 16]];
        service
            .share_file_with_hashes(
                actual.file_hash,
                "seeded.bin",
                data.len() as u64,
                path.clone(),
                PRIORITY_NORMAL,
                seeded.clone(),
            )
            .unwrap();

        let ask = |addr: SocketAddr, hash: [u8; 16]| -> HashSetResponse {
            let stream = local_connect(addr);
            let mut connection = Connection::from_stream(stream);
            connection
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            connection
                .send(
                    &ClientHello {
                        user_hash: [8; 16],
                        user_id: 0,
                        tcp_port: 5000,
                        user_name: "peer".to_string(),
                        udp_port: 0,
                        server_ip: 0,
                        server_port: 0,
                        response: false,
                    }
                    .to_packet(),
                )
                .unwrap();
            assert_eq!(
                connection.recv().unwrap().command,
                ClientCommand::HelloAnswer as u8
            );
            connection
                .send(&Packet::new(
                    ClientCommand::HashSetRequest as u8,
                    hash.to_vec(),
                ))
                .unwrap();
            let answer = connection.recv().unwrap();
            assert_eq!(answer.command, ClientCommand::HashSetAnswer as u8);
            HashSetResponse::parse(&answer.payload).unwrap()
        };

        let first = ask(listen_addr, actual.file_hash);
        assert_eq!(first.hashes, seeded);
        // A second request keeps using the cached parts.
        let second = ask(listen_addr, actual.file_hash);
        assert_eq!(second.hashes, seeded);

        // After modifying the file, the cached parts are invalidated and the
        // service rehashes the new content.
        std::thread::sleep(Duration::from_millis(20));
        let mut changed = vec![0x56u8; PART_SIZE as usize];
        changed.extend_from_slice(&[0x78u8; 64]);
        std::fs::write(&path, &changed).unwrap();
        let changed_hashes = lphant_core::ed2k::hash_file_parts(&path).unwrap();
        let third = ask(listen_addr, actual.file_hash);
        assert_eq!(third.hashes, changed_hashes.part_hashes);

        let _ = std::fs::remove_file(path);
        drop(service);
    }

    #[test]
    fn shared_file_inherits_upload_priority_from_download() {
        use crate::download::PRIORITY_HIGH;

        let path = std::env::temp_dir().join(format!(
            "lphant-shared-priority-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, b"data").unwrap();

        let service = Ed2kService::start(Ed2kConfig::new("127.0.0.1:1".parse().unwrap())).unwrap();

        let mut download = Download::new([0x77; 16], 4, Vec::new());
        download.name = "prioritised.bin".to_string();
        download.up_priority = PRIORITY_HIGH;
        service.share_download(&download, path.clone()).unwrap();

        let shared = service.shared_files();
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].priority, PRIORITY_HIGH);
        assert_eq!(shared[0].name, "prioritised.bin");

        assert!(service.set_shared_priority(&[0x77; 16], crate::download::PRIORITY_LOW));
        assert_eq!(
            service.shared_files()[0].priority,
            crate::download::PRIORITY_LOW
        );
        assert!(!service.set_shared_priority(&[0x78; 16], PRIORITY_HIGH));

        // And the priority travels to peers enqueued for this file.
        let mut queue = UploadQueue::new(1);
        queue.enqueue(UploadPeer::new([1; 16], "peer-1", 4));
        queue.enqueue_with_priority(
            UploadPeer::new([2; 16], "peer-2", 4),
            service.shared_files()[0].priority,
        );
        queue.enqueue_with_priority(UploadPeer::new([3; 16], "peer-3", 4), PRIORITY_HIGH);
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [3; 16]);

        drop(service);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn retry_uses_the_next_source_after_a_failure() {
        let data: Vec<u8> = (0..20_000u32).map(|i| (i * 7 + 1) as u8).collect();
        let hash = lphant_core::md4::md4(&data);

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = peer_listener.accept().unwrap();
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
                    SendingPart {
                        file_hash: hash,
                        start,
                        end,
                        data: peer_data[start as usize..end as usize].to_vec(),
                    }
                    .to_packet()
                    .write(&mut stream)
                    .unwrap();
                }
            }
        });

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
            thread::sleep(Duration::from_secs(2));
        });

        let service = Ed2kService::start(Ed2kConfig::new(server_addr)).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let path = std::env::temp_dir().join(format!(
            "lphant-retry-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dead = Source {
            ip: u32::from_le_bytes([127, 0, 0, 1]),
            port: 1,
            crypt_options: 0,
            user_hash: None,
        };
        let working = Source {
            ip: peer_ip,
            port: peer_addr.port(),
            crypt_options: 0,
            user_hash: None,
        };
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        let sources = service
            .download(download, path.clone(), vec![dead, working], 1)
            .expect("download");
        assert_eq!(sources, 2);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;
        while Instant::now() < deadline && !completed {
            for event in service.take_events() {
                if matches!(event, TransferEvent::Completed { .. }) {
                    completed = true;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(completed, "retry did not complete");
        let _ = std::fs::remove_file(&path);
        drop(service);
        peer.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn retry_refreshes_sources_from_server() {
        let data: Vec<u8> = (0..20_000u32).map(|i| (i * 13 + 3) as u8).collect();
        let hash = lphant_core::md4::md4(&data);

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let working = Source {
            ip: peer_ip,
            port: peer_addr.port(),
            crypt_options: 0,
            user_hash: None,
        };
        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = peer_listener.accept().unwrap();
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
                    SendingPart {
                        file_hash: hash,
                        start,
                        end,
                        data: peer_data[start as usize..end as usize].to_vec(),
                    }
                    .to_packet()
                    .write(&mut stream)
                    .unwrap();
                }
            }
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

            // The only GetSources request is the retry refresh: the
            // download started with a dead initial source, so the server
            // thread is asked for sources between attempts.
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ServerCommand::GetSourcesObfu as u8);
            assert_eq!(request.payload, hash);
            let mut payload = hash.to_vec();
            payload.push(1);
            payload.extend_from_slice(&peer_ip.to_le_bytes());
            payload.extend_from_slice(&peer_addr.port().to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, payload)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_secs(2));
        });

        let mut config = Ed2kConfig::new(server_addr);
        config.retry_delay = Duration::from_millis(20);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let path = std::env::temp_dir().join(format!(
            "lphant-refresh-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dead = Source {
            ip: u32::from_le_bytes([127, 0, 0, 1]),
            port: 1,
            crypt_options: 0,
            user_hash: None,
        };
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        let sources = service
            .download(download, path.clone(), vec![dead], 2)
            .expect("download");
        assert_eq!(sources, 1);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;
        while Instant::now() < deadline && !completed {
            for event in service.take_events() {
                completed |= matches!(event, TransferEvent::Completed { .. });
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(completed, "download did not complete after source refresh");
        assert_eq!(service.sources(&hash), vec![working]);

        let mut store = PartFileStore::open(&path).unwrap();
        assert_eq!(store.read_at(0, data.len()).unwrap(), data);
        let _ = std::fs::remove_file(&path);

        drop(service);
        peer.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn cancel_stops_a_running_transfer() {
        let data = vec![0u8; 100];
        let hash = lphant_core::md4::md4(&data);

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer = thread::spawn(move || {
            peer_listener.set_nonblocking(true).unwrap();
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                match peer_listener.accept() {
                    Ok((stream, _)) => {
                        thread::sleep(Duration::from_millis(800));
                        drop(stream);
                        return;
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        if Instant::now() >= deadline {
                            return;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => return,
                }
            }
        });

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
            thread::sleep(Duration::from_secs(1));
        });

        let mut config = Ed2kConfig::new(server_addr);
        config.peer_read_timeout = Duration::from_millis(200);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let path = std::env::temp_dir().join(format!(
            "lphant-cancel-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = Source {
            ip: peer_ip,
            port: peer_addr.port(),
            crypt_options: 0,
            user_hash: None,
        };
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        service
            .download(download, path.clone(), vec![source], 1)
            .expect("download");
        assert!(wait_for(|| service.is_transferring(&hash)));
        assert!(service.cancel_transfer(&hash));

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut cancelled = false;
        while Instant::now() < deadline && !cancelled {
            for event in service.take_events() {
                if matches!(event, TransferEvent::Cancelled { .. }) {
                    cancelled = true;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(cancelled, "transfer was not cancelled");
        assert!(wait_for(|| !service.is_transferring(&hash)));
        let _ = std::fs::remove_file(&path);
        drop(service);
        peer.join().unwrap();
        server.join().unwrap();
    }

    fn spawn_id_change_server() -> (SocketAddr, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x7F00_0001u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            while Packet::read(&mut stream).is_ok() {}
        });
        (addr, handle)
    }

    fn temp_part_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "lphant-{tag}-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn active_source_tracks_and_clears_on_cancel() {
        let data = vec![0u8; 100];
        let hash = lphant_core::md4::md4(&data);
        let (server_addr, server) = spawn_id_change_server();

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer = thread::spawn(move || {
            let (stream, _) = peer_listener.accept().unwrap();
            thread::sleep(Duration::from_millis(800));
            drop(stream);
        });

        let mut config = Ed2kConfig::new(server_addr);
        config.peer_read_timeout = Duration::from_millis(200);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let path = temp_part_path("active-cancel");
        let dead = Source {
            ip: u32::from_le_bytes([127, 0, 0, 1]),
            port: 1,
            crypt_options: 0,
            user_hash: None,
        };
        let active = Source {
            ip: peer_ip,
            port: peer_addr.port(),
            crypt_options: 0,
            user_hash: None,
        };
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        let count = service
            .download(download, path.clone(), vec![dead, active], 1)
            .expect("download");
        assert_eq!(count, 2);
        assert!(wait_for(|| service.active_source(&hash) == Some(active)));
        assert_ne!(service.active_source(&hash), Some(dead));
        assert!(service.cancel_transfer(&hash));

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut cancelled = false;
        while Instant::now() < deadline && !cancelled {
            for event in service.take_events() {
                cancelled |= matches!(event, TransferEvent::Cancelled { .. });
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(cancelled, "transfer was not cancelled");
        assert!(wait_for(|| service.active_source(&hash).is_none()));
        let _ = std::fs::remove_file(&path);
        drop(service);
        peer.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn active_source_is_cleared_on_completion() {
        let data: Vec<u8> = (0..100u32).map(|i| (i * 5) as u8).collect();
        let hash = lphant_core::md4::md4(&data);
        let (server_addr, server) = spawn_id_change_server();

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = peer_listener.accept().unwrap();
            thread::sleep(Duration::from_millis(200));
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
                    SendingPart {
                        file_hash: hash,
                        start,
                        end,
                        data: peer_data[start as usize..end as usize].to_vec(),
                    }
                    .to_packet()
                    .write(&mut stream)
                    .unwrap();
                }
            }
        });

        let service = Ed2kService::start(Ed2kConfig::new(server_addr)).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));
        let path = temp_part_path("active-complete");
        let active = Source {
            ip: peer_ip,
            port: peer_addr.port(),
            crypt_options: 0,
            user_hash: None,
        };
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        service
            .download(download, path.clone(), vec![active], 1)
            .expect("download");
        assert!(wait_for(|| service.active_source(&hash) == Some(active)));

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;
        while Instant::now() < deadline && !completed {
            for event in service.take_events() {
                completed |= matches!(event, TransferEvent::Completed { .. });
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(completed, "transfer did not complete");
        assert!(wait_for(|| service.active_source(&hash).is_none()));
        let _ = std::fs::remove_file(&path);
        drop(service);
        peer.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn active_source_is_cleared_on_failure() {
        let data = vec![0u8; 100];
        let hash = lphant_core::md4::md4(&data);
        let (server_addr, server) = spawn_id_change_server();

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer = thread::spawn(move || {
            let (stream, _) = peer_listener.accept().unwrap();
            thread::sleep(Duration::from_millis(200));
            drop(stream);
        });

        let service = Ed2kService::start(Ed2kConfig::new(server_addr)).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));
        let path = temp_part_path("active-fail");
        let active = Source {
            ip: peer_ip,
            port: peer_addr.port(),
            crypt_options: 0,
            user_hash: None,
        };
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        service
            .download(download, path.clone(), vec![active], 1)
            .expect("download");
        assert!(wait_for(|| service.active_source(&hash) == Some(active)));

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut failed = false;
        while Instant::now() < deadline && !failed {
            for event in service.take_events() {
                failed |= matches!(event, TransferEvent::Failed { .. });
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(failed, "transfer did not fail");
        assert!(wait_for(|| service.active_source(&hash).is_none()));
        let _ = std::fs::remove_file(&path);
        drop(service);
        peer.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn join_until_does_not_block_on_a_straggler() {
        let handle = thread::spawn(|| thread::sleep(Duration::from_millis(500)));
        let start = Instant::now();
        join_until(handle, Instant::now() + Duration::from_millis(20));
        assert!(start.elapsed() < Duration::from_millis(300));
    }

    #[test]
    fn drop_cancels_active_transfers_without_waiting_for_the_peer_timeout() {
        let data = vec![0u8; 100];
        let hash = lphant_core::md4::md4(&data);

        let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer_addr = peer_listener.local_addr().unwrap();
        let peer_ip = match peer_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let peer = thread::spawn(move || {
            peer_listener.set_nonblocking(true).unwrap();
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                match peer_listener.accept() {
                    Ok((stream, _)) => {
                        thread::sleep(Duration::from_millis(300));
                        drop(stream);
                        return;
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        if Instant::now() >= deadline {
                            return;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => return,
                }
            }
        });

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
            thread::sleep(Duration::from_secs(1));
        });

        let mut config = Ed2kConfig::new(server_addr);
        config.peer_read_timeout = Duration::from_secs(10);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));

        let path = std::env::temp_dir().join(format!(
            "lphant-drop-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = Source {
            ip: peer_ip,
            port: peer_addr.port(),
            crypt_options: 0,
            user_hash: None,
        };
        let download = Download::new(hash, data.len() as u64, vec![hash]);
        service
            .download(download, path.clone(), vec![source], 1)
            .expect("download");
        assert!(wait_for(|| service.is_transferring(&hash)));

        let start = Instant::now();
        drop(service);
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "Drop took {:?}",
            start.elapsed()
        );

        peer.join().unwrap();
        server.join().unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn reports_low_id_at_the_limit() {
        let low_id_limit = crate::server::LOW_ID_LIMIT;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            // 1 initial LowID + MAX_LOW_ID_RETRIES retries, then accept LowID.
            for index in 0..=crate::server::MAX_LOW_ID_RETRIES {
                let (mut stream, _) = listener.accept().unwrap();
                let login = Packet::read(&mut stream).unwrap();
                assert_eq!(login.command, ServerCommand::LoginRequest as u8);
                let mut payload = low_id_limit.to_le_bytes().to_vec();
                payload.extend_from_slice(&0u32.to_le_bytes());
                Packet::new(ServerCommand::IDChange as u8, payload)
                    .write(&mut stream)
                    .unwrap();
                if index == crate::server::MAX_LOW_ID_RETRIES {
                    thread::sleep(Duration::from_millis(300));
                }
            }
        });

        let mut config = Ed2kConfig::new(addr);
        config.reconnect_delay = Duration::from_millis(10);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().client_id == Some(low_id_limit)));
        let status = service.status();
        assert!(status.connected);
        assert!(!status.high_id);
        drop(service);
        server.join().unwrap();
    }

    #[test]
    fn retries_low_id_after_a_previous_high_id() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for index in 0..5 {
                let (mut stream, _) = listener.accept().unwrap();
                let login = Packet::read(&mut stream).unwrap();
                assert_eq!(login.command, ServerCommand::LoginRequest as u8);
                let id: u32 = if index == 0 { 0x7F00_0001 } else { 5 };
                let mut payload = id.to_le_bytes().to_vec();
                payload.extend_from_slice(&0u32.to_le_bytes());
                Packet::new(ServerCommand::IDChange as u8, payload)
                    .write(&mut stream)
                    .unwrap();
                if index == 0 {
                    thread::sleep(Duration::from_millis(40));
                } else if index < 4 {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(1)))
                        .unwrap();
                    let mut byte = [0u8; 1];
                    let _ = std::io::Read::read(&mut stream, &mut byte);
                } else {
                    thread::sleep(Duration::from_millis(200));
                }
            }
            5
        });

        let mut config = Ed2kConfig::new(addr);
        config.reconnect_delay = Duration::from_millis(10);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| {
            let status = service.status();
            status.client_id == Some(5) && !status.high_id
        }));
        assert!(service.status().connected);
        assert_eq!(server.join().unwrap(), 5);
        drop(service);
    }

    #[test]
    fn requests_callback_from_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x7F00_0001u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ServerCommand::CallBackRequest as u8);
            assert_eq!(request.command, 0x1C);
            assert_eq!(request.payload, 0x00AB_CDEFu32.to_le_bytes());

            let response = CallbackResponse {
                ip: u32::from_le_bytes([127, 0, 0, 9]),
                port: 5000,
            };
            response.to_packet().write(&mut stream).unwrap();
            thread::sleep(Duration::from_millis(150));
        });

        let service = Ed2kService::start(Ed2kConfig::new(addr)).unwrap();
        assert!(wait_for(|| service.status().client_id.is_some()));
        let callback = service
            .request_callback(0x00AB_CDEF, Duration::from_secs(3))
            .expect("callback");
        assert_eq!(
            callback,
            CallbackResponse {
                ip: u32::from_le_bytes([127, 0, 0, 9]),
                port: 5000,
            }
        );
        assert_eq!(callback.socket_addr().to_string(), "127.0.0.9:5000");
        drop(service);
        server.join().unwrap();
    }

    #[test]
    fn publishes_shared_files_to_server_after_id_change() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let normal_hash = [0x11; 16];
        let large_hash = [0x22; 16];
        let (seen_tx, seen_rx) = mpsc::channel();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
            payload.extend_from_slice(
                &(crate::server::SRV_TCPFLG_LARGEFILES | crate::server::SRV_TCPFLG_TYPETAGINTEGER)
                    .to_le_bytes(),
            );
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            let offer = Packet::read(&mut stream).unwrap();
            assert_eq!(offer.command, ServerCommand::OfferFiles as u8);
            let mut cursor = std::io::Cursor::new(offer.payload.as_slice());
            let count = crate::tags::read_u32(&mut cursor).unwrap();
            assert_eq!(count, 2);
            let mut seen = Vec::new();
            for _ in 0..count {
                let mut hash = [0u8; 16];
                cursor.read_exact(&mut hash).unwrap();
                let client_id = crate::tags::read_u32(&mut cursor).unwrap();
                let port = crate::tags::read_u16(&mut cursor).unwrap();
                assert_eq!(client_id, 0x1234_5678);
                assert_eq!(port, 4662);
                let tags = crate::tags::read_u32(&mut cursor).unwrap();
                let mut name = None;
                let mut size_hi = None;
                for _ in 0..tags {
                    let tag = crate::tags::Tag::read(&mut cursor).unwrap();
                    match (tag.id, tag.value) {
                        (crate::tags::TagId::Id(1), crate::tags::TagValue::String(value)) => {
                            name = Some(value)
                        }
                        (crate::tags::TagId::Id(0x3A), crate::tags::TagValue::Uint32(value)) => {
                            size_hi = Some(value)
                        }
                        _ => {}
                    }
                }
                seen.push((hash, name, size_hi));
            }
            seen_tx.send(seen).unwrap();
            thread::sleep(Duration::from_millis(300));
        });

        let mut config = Ed2kConfig::new(addr);
        config.tcp_port = 4662;
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().client_id == Some(0x1234_5678)));
        let normal_path = temp_part_path("offer-normal");
        let large_path = temp_part_path("offer-large");
        std::fs::write(&normal_path, b"n").unwrap();
        std::fs::write(&large_path, b"l").unwrap();
        service
            .share_file(normal_hash, "ubuntu.iso", 1234, normal_path.clone())
            .unwrap();
        service
            .share_file(
                large_hash,
                "movie.mkv",
                (4u64 << 30) + 1,
                large_path.clone(),
            )
            .unwrap();
        let seen = seen_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(service.status().offered_files, 2);
        drop(service);
        server.join().unwrap();
        let _ = std::fs::remove_file(normal_path);
        let _ = std::fs::remove_file(large_path);
        assert!(seen.iter().any(|(hash, name, hi)| {
            *hash == normal_hash && name.as_deref() == Some("ubuntu.iso") && hi.is_none()
        }));
        assert!(seen.iter().any(|(hash, name, hi)| {
            *hash == large_hash && name.as_deref() == Some("movie.mkv") && *hi == Some(1)
        }));
    }

    #[test]
    fn ip_filter_blocks_server_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let filter = IpFilterHandle::new(lphant_ipfilter::IpFilter::from_text(
            "127.0.0.0 - 127.0.0.255 , 100 , local\n",
            lphant_ipfilter::DEFAULT_FILTER_LEVEL,
        ));
        let mut config = Ed2kConfig::new(addr);
        config.reconnect_delay = Duration::from_millis(20);
        config.ip_filter = Some(filter);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| {
            service
                .status()
                .last_error
                .as_deref()
                .is_some_and(|error| error.contains("blocked by IP filter"))
        }));
        assert!(!service.status().connected);
        drop(service);
    }

    #[test]
    fn ip_filter_filters_known_and_dead_sources() {
        let filter = IpFilterHandle::new(lphant_ipfilter::IpFilter::from_text(
            "10.0.0.0 - 10.0.0.255 , 100 , blocked\n",
            lphant_ipfilter::DEFAULT_FILTER_LEVEL,
        ));
        let file_hash = [0xAB; 16];
        let blocked = Source::plain(u32::from_le_bytes([10, 0, 0, 1]), 5000);
        let allowed = Source::plain(u32::from_le_bytes([10, 0, 1, 1]), 5001);
        let dead = Mutex::new(DeadSources::default());
        let mut sources = vec![blocked, allowed];
        filter_dead_sources(
            &file_hash,
            &mut sources,
            &dead,
            Some(&filter),
            Instant::now(),
        );
        assert_eq!(sources, vec![allowed]);
        let known = Mutex::new(HashMap::new());
        let live = ingest_known_sources(
            &known,
            file_hash,
            vec![blocked, allowed],
            10,
            &dead,
            Some(&filter),
            Instant::now(),
        );
        assert_eq!(live, vec![allowed]);
    }

    #[test]
    fn search_without_connection_fails() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        // No accept: the service will be stuck reconnecting.
        let mut config = Ed2kConfig::new(addr);
        config.reconnect_delay = Duration::from_millis(50);
        let service = Ed2kService::start(config).unwrap();
        let error = service
            .search("mock", Duration::from_millis(200))
            .unwrap_err();
        assert!(matches!(
            error.kind(),
            io::ErrorKind::NotConnected | io::ErrorKind::TimedOut
        ));
        drop(listener);
    }

    #[test]
    fn normalizes_ipv4_mapped_peer_addresses() {
        let mapped: SocketAddr = "[::ffff:192.0.2.10]:4662".parse().unwrap();
        assert_eq!(
            normalize_peer_addr(mapped),
            SocketAddr::from(([192, 0, 2, 10], 4662))
        );
        let native_v6: SocketAddr = "[2001:db8::1]:4662".parse().unwrap();
        assert_eq!(normalize_peer_addr(native_v6), native_v6);
        assert_eq!(
            normalize_peer_ip("::ffff:127.0.0.1".parse().unwrap()),
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        );
    }

    #[test]
    fn dual_stack_upload_listener_accepts_local_ipv4_and_ipv6() {
        let (service, addr) = start_upload_test_service();
        assert_ne!(addr.port(), 0);

        let mut ipv4 = Connection::from_stream(local_connect(addr));
        ipv4.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        ipv4.send(
            &ClientHello {
                user_hash: [0x71; 16],
                user_id: 0,
                tcp_port: 5000,
                user_name: "peer-v4".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: false,
            }
            .to_packet(),
        )
        .unwrap();
        assert_eq!(
            ipv4.recv().unwrap().command,
            ClientCommand::HelloAnswer as u8
        );
        drop(ipv4);

        if addr.is_ipv6() {
            let stream = std::net::TcpStream::connect((Ipv6Addr::LOCALHOST, addr.port()))
                .expect("IPv6 loopback connection");
            let mut ipv6 = Connection::from_stream(stream);
            ipv6.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            ipv6.send(
                &ClientHello {
                    user_hash: [0x72; 16],
                    user_id: 0,
                    tcp_port: 5001,
                    user_name: "peer-v6".to_string(),
                    udp_port: 0,
                    server_ip: 0,
                    server_port: 0,
                    response: false,
                }
                .to_packet(),
            )
            .unwrap();
            assert_eq!(
                ipv6.recv().unwrap().command,
                ClientCommand::HelloAnswer as u8
            );
        }
        drop(service);
    }

    #[test]
    fn upload_listener_applies_ip_filter_to_mapped_ipv4_peer() {
        let filter = IpFilterHandle::new(lphant_ipfilter::IpFilter::from_text(
            "127.0.0.0 - 127.0.0.255 , 100 , local\n",
            lphant_ipfilter::DEFAULT_FILTER_LEVEL,
        ));
        let mut config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        config.listen_port = Some(0);
        config.reconnect_delay = Duration::from_millis(50);
        config.ip_filter = Some(filter);
        let service = Ed2kService::start(config).unwrap();
        let addr = service.listen_addr().expect("upload listener");

        let mut connection = Connection::from_stream(local_connect(addr));
        connection
            .set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        let sent = connection.send(
            &ClientHello {
                user_hash: [0x73; 16],
                user_id: 0,
                tcp_port: 5002,
                user_name: "filtered".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: false,
            }
            .to_packet(),
        );
        if sent.is_ok() {
            assert!(
                connection.recv().is_err(),
                "filtered IPv4 peer must not receive HelloAnswer"
            );
        }
        drop(connection);
        drop(service);
    }

    #[test]
    fn upload_peer_reputation_uses_normalized_ipv4_for_mapped_peer() {
        let listener = bind_upload_listener(0).unwrap();
        let addr = listener.local_addr().unwrap();
        let config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        let shared = Arc::new(Mutex::new(HashMap::new()));
        let sources = Arc::new(Mutex::new(HashMap::new()));
        let shared_generation = Arc::new(AtomicU64::new(1));
        let open_files = Arc::new(SharedOpenFileCache::default());
        let uploads = Arc::new(Mutex::new(UploadQueue::new(4)));
        let fair_uploads = Arc::new(Mutex::new(UploadFairQueue::default()));
        let credits = Arc::new(Mutex::new(CreditLedger::default()));
        let upload_stats = Arc::new(Mutex::new(UploadStats::new(
            None,
            UPLOAD_STATS_FLUSH_INTERVAL,
        )));
        let mut reputation = PeerReputation::default();
        let banned_ip = u32::from_le_bytes(Ipv4Addr::LOCALHOST.octets());
        assert!(reputation.record_bad(banned_ip, 10_000, Instant::now()));
        let reputation = Arc::new(Mutex::new(reputation));
        let worker = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_upload_peer(
                stream,
                &config,
                &shared,
                &shared_generation,
                &open_files,
                &sources,
                &uploads,
                &fair_uploads,
                &credits,
                &upload_stats,
                &reputation,
            );
        });
        let mut connection = Connection::from_stream(local_connect(addr));
        connection
            .set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        let sent = connection.send(
            &ClientHello {
                user_hash: [0x74; 16],
                user_id: 0,
                tcp_port: 5003,
                user_name: "banned".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: false,
            }
            .to_packet(),
        );
        if sent.is_ok() {
            assert!(
                connection.recv().is_err(),
                "banned IPv4 peer must not receive HelloAnswer"
            );
        }
        drop(connection);
        worker.join().unwrap();
    }

    #[test]
    fn upload_listener_falls_back_to_ipv4_when_dual_stack_is_unavailable() {
        let Ok(blocker) = socket2::Socket::new(
            socket2::Domain::IPV6,
            socket2::Type::STREAM,
            Some(socket2::Protocol::TCP),
        ) else {
            return;
        };
        if blocker.set_only_v6(true).is_err() {
            return;
        }
        let v6 = SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0));
        if blocker.bind(&v6.into()).is_err() || blocker.listen(1).is_err() {
            return;
        }
        let port = blocker
            .local_addr()
            .ok()
            .and_then(|addr| addr.as_socket())
            .expect("blocker address")
            .port();
        let listener = bind_upload_listener(port).expect("ipv4 fallback bind");
        let local = listener.local_addr().unwrap();
        assert!(local.is_ipv4(), "expected IPv4 fallback, got {local}");
        assert_eq!(local.port(), port);
    }
    #[test]
    fn a4af_reuses_queued_peer_connection_for_pending_file() {
        let data_b: Vec<u8> = (0..20_000u32).map(|i| (i * 29 + 11) as u8).collect();
        let hash_a = [0xA4; 16];
        let hash_b = lphant_core::md4::md4(&data_b);

        let p_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let p_addr = p_listener.local_addr().unwrap();
        let p_ip = match p_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let p_data_b = data_b.clone();
        let peer_p = thread::spawn(move || {
            let (mut stream, _) = p_listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x31; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer-p".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            let source_request = Packet::read(&mut stream).unwrap();
            assert_eq!(source_request.protocol, ProtocolType::EMule);
            assert_eq!(
                source_request.command,
                ClientCommandExt::SourcesRequest as u8
            );
            assert_eq!(source_request.payload, hash_a);
            SourcesResult {
                file_hash: hash_a,
                sources: Vec::new(),
            }
            .to_packet(2)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(hash_a),
                chunks: vec![false],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            Packet::with_protocol(
                ClientCommandExt::QueueRanking as u8,
                ProtocolType::EMule,
                7u16.to_le_bytes().to_vec(),
            )
            .write(&mut stream)
            .unwrap();

            let switched = Packet::read(&mut stream).unwrap();
            assert_eq!(switched.command, ClientCommand::SetRequestFileID as u8);
            assert_eq!(switched.payload, hash_b);
            FileStatus {
                file_hash: Some(hash_b),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            let start = Packet::read(&mut stream).unwrap();
            assert_eq!(start.command, ClientCommand::StartUploadRequest as u8);
            assert_eq!(start.payload, hash_b);
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();

            loop {
                let request = match Packet::read(&mut stream) {
                    Ok(packet) => packet,
                    Err(_) => break,
                };
                if request.command != ClientCommand::RequestParts as u8 {
                    continue;
                }
                let request = BlockRequest::parse(&request.payload).unwrap();
                assert_eq!(request.file_hash, hash_b);
                for (start, end) in request.blocks {
                    SendingPart {
                        file_hash: hash_b,
                        start,
                        end,
                        data: p_data_b[start as usize..end as usize].to_vec(),
                    }
                    .to_packet()
                    .write(&mut stream)
                    .unwrap();
                }
            }
        });

        let q_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let q_addr = q_listener.local_addr().unwrap();
        let q_ip = match q_addr {
            SocketAddr::V4(address) => u32::from_le_bytes(address.ip().octets()),
            _ => unreachable!(),
        };
        let (q_ready_tx, q_ready_rx) = mpsc::channel();
        let peer_q = thread::spawn(move || {
            let (mut stream, _) = q_listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x32; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer-q".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            let sources = Packet::read(&mut stream).unwrap();
            assert_eq!(sources.command, ClientCommandExt::SourcesRequest as u8);
            assert_eq!(sources.payload, hash_b);
            SourcesResult {
                file_hash: hash_b,
                sources: vec![Source::plain(p_ip, p_addr.port())],
            }
            .to_packet(2)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(hash_b),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            Packet::with_protocol(
                ClientCommandExt::QueueRanking as u8,
                ProtocolType::EMule,
                5u16.to_le_bytes().to_vec(),
            )
            .write(&mut stream)
            .unwrap();
            let _ = q_ready_tx.send(());
            while Packet::read(&mut stream).is_ok() {}
        });

        let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_addr = server_listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = server_listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = 0x7F00_0004u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            while Packet::read(&mut stream).is_ok() {}
        });

        let mut config = Ed2kConfig::new(server_addr);
        config.peer_read_timeout = Duration::from_millis(200);
        config.retry_delay = Duration::from_millis(20);
        let service = Ed2kService::start(config).unwrap();
        assert!(wait_for(|| service.status().connected));

        let path_b = std::env::temp_dir().join(format!(
            "lphant-a4af-b-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path_a = std::env::temp_dir().join(format!(
            "lphant-a4af-a-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let download_b = Download::new(hash_b, data_b.len() as u64, vec![hash_b]);
        let count = service
            .download(
                download_b,
                path_b.clone(),
                vec![Source::plain(q_ip, q_addr.port())],
                2,
            )
            .expect("download b");
        assert_eq!(count, 1);
        q_ready_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(wait_for(|| {
            service
                .sources(&hash_b)
                .iter()
                .any(|source| source.ip == p_ip && source.port == p_addr.port())
        }));
        assert!(wait_for(|| service.active_transfer_target_count() >= 1));

        let download_a = Download::new(hash_a, 100, vec![hash_a]);
        let count = service
            .download(
                download_a,
                path_a.clone(),
                vec![Source::plain(p_ip, p_addr.port())],
                1,
            )
            .expect("download a");
        assert_eq!(count, 1);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed_b = false;
        while Instant::now() < deadline && !completed_b {
            for event in service.take_events() {
                if let TransferEvent::Completed { file_hash, .. } = event {
                    if file_hash == hash_b {
                        completed_b = true;
                    }
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(completed_b, "A4AF did not complete the pending file");
        assert_eq!(service.a4af_swaps_for(p_ip, p_addr.port()), 1);
        let mut store = PartFileStore::open(&path_b).unwrap();
        assert_eq!(store.read_at(0, data_b.len()).unwrap(), data_b);

        drop(service);
        let _ = std::fs::remove_file(&path_a);
        let _ = std::fs::remove_file(&path_b);
        peer_p.join().unwrap();
        peer_q.join().unwrap();
        server.join().unwrap();
    }
}

#[cfg(test)]
mod reputation_integration_tests {
    use super::*;

    #[test]
    fn banned_peer_is_removed_from_source_lists() {
        let now = Instant::now();
        let bad_ip = u32::from_le_bytes([10, 0, 0, 1]);
        let good_ip = u32::from_le_bytes([10, 0, 0, 2]);
        let mut reputation = PeerReputation::default();
        assert!(reputation.record_bad(bad_ip, 10_000, now));
        let reputation = Mutex::new(reputation);
        let mut sources = vec![Source::plain(bad_ip, 5000), Source::plain(good_ip, 5001)];
        filter_reputation_sources(&mut sources, &reputation, now);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].ip, good_ip);
        assert!(source_banned(
            &reputation,
            &Source::plain(bad_ip, 5000),
            now
        ));
        assert!(!source_banned(
            &reputation,
            &Source::plain(good_ip, 5001),
            now
        ));
        assert_eq!(lock(&reputation).stats(now).corrupt_bytes, 10_000);
    }
    #[test]
    fn upload_peer_sends_file_description_to_new_clients() {
        let hash = [0x91; 16];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let config = Ed2kConfig::new(addr);
        let mut shared_file =
            SharedFile::new(hash, "rated.bin", 10, std::path::PathBuf::from("/dev/null"));
        shared_file.comment = "muy bueno".into();
        shared_file.rating = 4;
        let shared = Arc::new(Mutex::new(HashMap::from([(hash, shared_file)])));
        let sources = Arc::new(Mutex::new(HashMap::new()));
        let shared_generation = Arc::new(AtomicU64::new(1));
        let open_files = Arc::new(SharedOpenFileCache::default());
        let uploads = Arc::new(Mutex::new(UploadQueue::new(4)));
        let fair_uploads = Arc::new(Mutex::new(UploadFairQueue::default()));
        let credits = Arc::new(Mutex::new(CreditLedger::default()));
        let upload_stats = Arc::new(Mutex::new(UploadStats::new(
            None,
            UPLOAD_STATS_FLUSH_INTERVAL,
        )));
        let reputation = Arc::new(Mutex::new(PeerReputation::default()));
        let worker = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle_upload_peer(
                stream,
                &config,
                &shared,
                &shared_generation,
                &open_files,
                &sources,
                &uploads,
                &fair_uploads,
                &credits,
                &upload_stats,
                &reputation,
            );
        });
        let mut client = Connection::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let hello = ClientHello {
            user_hash: [0x66; 16],
            user_id: u32::from_le_bytes([10, 0, 0, 50]),
            tcp_port: 6000,
            user_name: "requester".into(),
            udp_port: 0,
            server_ip: 0,
            server_port: 0,
            response: false,
        };
        client.send(&hello.to_packet()).unwrap();
        let answer = client.recv().unwrap();
        assert_eq!(answer.command, ClientCommand::HelloAnswer as u8);
        client
            .send(&SetRequestFileId { file_hash: hash }.to_packet())
            .unwrap();
        assert_eq!(
            client.recv().unwrap().command,
            ClientCommand::FileState as u8
        );
        client
            .send(&StartUploadRequest { file_hash: hash }.to_packet())
            .unwrap();
        let mut description = None;
        for _ in 0..2 {
            let packet = client.recv().unwrap();
            if packet.protocol == ProtocolType::EMule
                && packet.command == ClientCommandExt::FileDescription as u8
            {
                description = Some(crate::client::parse_file_description(&packet.payload).unwrap());
            }
        }
        assert_eq!(description, Some((4, "muy bueno".to_string())));
        drop(client);
        worker.join().unwrap();
    }

    #[test]
    fn write_limited_store_charges_shared_write_bucket() {
        let path = std::env::temp_dir().join(format!(
            "lphant-write-limit-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let limiter = Arc::new(TokenBucket::new(Some(64 * 1024)));
        let mut store = WriteLimitedStore {
            inner: Box::new(PartFileStore::open(&path).unwrap()),
            limiter: Some(Arc::clone(&limiter)),
        };
        store.write_at(0, &[7u8; 1000]).unwrap();
        assert_eq!(limiter.consumed_bytes(), 1000);
        assert_eq!(store.read_at(0, 1000).unwrap(), vec![7u8; 1000]);
        drop(store);
        let _ = std::fs::remove_file(&path);
    }
}
