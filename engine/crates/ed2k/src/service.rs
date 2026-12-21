//! Background eDonkey server service.
//!
//! Keeps one server connection alive on a dedicated thread: login,
//! `IDChange`/`ServerIdent`, searches and automatic reconnection. The CLI
//! talks to it through a command channel and reads a shared status
//! snapshot, so `status`/`search` never block on the socket for long.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lphant_core::ed2k::PART_SIZE;
use lphant_core::md4::md4;
use lphant_core::partfile::PartFileStore;
use lphant_core::rate_limit::TokenBucket;

use crate::client::{
    parse_found_sources, AcceptUploadRequest, BlockRequest, ClientHello, FileStatus, HelloInfo,
    SetRequestFileId, Source, StartUploadRequest,
};
use crate::connection::{Connection, ServerConnection};
use crate::download::{Download, PRIORITY_NORMAL};
use crate::downloader::download_from_peer_cancellable;
use crate::packet::Packet;
use crate::protocol::{ClientCommand, ServerCommand};
use crate::server::{
    is_high_id, parse_server_list, CallbackResponse, IdChange, LoginRequest, LowIdRetryHelper,
    SearchResultItem, ServerIdent, ServerListEntry,
};
use crate::tags::{TagId, TagValue};
use crate::upload::{CreditLedger, UploadPeer, UploadQueue, UploadSlot};
use crate::uploader::upload_file_to_peer;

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
            peer_read_timeout: Duration::from_secs(10),
            peer_connect_timeout: Duration::from_secs(5),
            retry_delay: Duration::from_secs(1),
            download_limiter: None,
            upload_limiter: None,
        }
    }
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
}

impl SharedFile {
    pub fn new(file_hash: [u8; 16], name: impl Into<String>, size: u64, path: PathBuf) -> Self {
        Self {
            file_hash,
            name: name.into(),
            size,
            path,
            priority: PRIORITY_NORMAL,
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
        }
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
        reply: SyncSender<io::Result<usize>>,
    },
    Shutdown,
}

#[derive(Debug, Clone)]
struct ActiveSource {
    source: Source,
    cancel: Arc<AtomicBool>,
}

/// Handle to the background server thread.
pub struct Ed2kService {
    status: Arc<Mutex<Ed2kStatus>>,
    sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], ActiveSource>>>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    transfers: Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    workers: Arc<Mutex<HashMap<[u8; 16], JoinHandle<()>>>>,
    shared: Arc<Mutex<HashMap<[u8; 16], SharedFile>>>,
    uploads: Arc<Mutex<UploadQueue>>,
    credits: Arc<Mutex<CreditLedger>>,
    listen_addr: Option<SocketAddr>,
    commands: Sender<Command>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    listener_thread: Option<JoinHandle<()>>,
}

impl Ed2kService {
    /// Spawns the thread; it connects to `config.server` immediately.
    pub fn start(config: Ed2kConfig) -> io::Result<Self> {
        let status = Arc::new(Mutex::new(Ed2kStatus {
            server: Some(config.server),
            ..Ed2kStatus::default()
        }));
        let sources = Arc::new(Mutex::new(HashMap::new()));
        let active_sources = Arc::new(Mutex::new(HashMap::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let transfers = Arc::new(Mutex::new(HashMap::new()));
        let workers = Arc::new(Mutex::new(HashMap::new()));
        let shared = Arc::new(Mutex::new(HashMap::new()));
        let uploads = Arc::new(Mutex::new(UploadQueue::new(4)));
        let credits = Arc::new(Mutex::new(CreditLedger::default()));
        let (commands, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));

        let mut listen_addr = None;
        let mut listener_thread = None;
        if let Some(port) = config.listen_port {
            // A busy port disables uploads but must not stop Kad/BT/server
            // downloads from starting.
            if let Ok(listener) = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)) {
                let _ = listener.set_nonblocking(true);
                listen_addr = listener.local_addr().ok();
                let listener_stop = Arc::clone(&stop);
                let listener_config = config.clone();
                let listener_shared = Arc::clone(&shared);
                let listener_uploads = Arc::clone(&uploads);
                let listener_credits = Arc::clone(&credits);
                listener_thread = Some(
                    thread::Builder::new()
                        .name("lphant-ed2k-uploads".to_string())
                        .spawn(move || {
                            upload_listener(
                                listener,
                                listener_stop,
                                listener_config,
                                listener_shared,
                                listener_uploads,
                                listener_credits,
                            )
                        })?,
                );
            }
        }

        let thread_status = Arc::clone(&status);
        let thread_sources = Arc::clone(&sources);
        let thread_active_sources = Arc::clone(&active_sources);
        let thread_events = Arc::clone(&events);
        let thread_transfers = Arc::clone(&transfers);
        let thread_workers = Arc::clone(&workers);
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
                    thread_events,
                    thread_transfers,
                    thread_workers,
                    receiver,
                    thread_commands,
                    thread_stop,
                )
            })?;

        Ok(Self {
            status,
            sources,
            active_sources,
            events,
            transfers,
            workers,
            shared,
            uploads,
            credits,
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

    /// Whether any upload slot is active or waiting for service.
    pub fn has_upload_activity(&self) -> bool {
        let uploads = lock(&self.uploads);
        !uploads.active().is_empty() || !uploads.waiting().is_empty()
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
        let metadata = std::fs::metadata(&path)?;
        let mut shared = SharedFile::new(
            file_hash,
            name,
            if size == 0 { metadata.len() } else { size },
            path,
        );
        shared.priority = priority;
        lock(&self.shared).insert(file_hash, shared);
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
        lock(&self.shared).insert(shared.file_hash, shared);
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

    /// Stops sharing `file_hash`.
    pub fn unshare_file(&self, file_hash: &[u8; 16]) {
        lock(&self.shared).remove(file_hash);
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
        let (reply, response) = mpsc::sync_channel(1);
        self.send(Command::Download {
            download,
            part_path,
            initial_sources,
            attempts,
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

    /// Source currently connected/downloading for `file_hash`, if any.
    pub fn active_source(&self, file_hash: &[u8; 16]) -> Option<Source> {
        lock(&self.active_sources)
            .get(file_hash)
            .map(|active| active.source)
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

fn upload_listener(
    listener: TcpListener,
    stop: Arc<AtomicBool>,
    config: Ed2kConfig,
    shared: Arc<Mutex<HashMap<[u8; 16], SharedFile>>>,
    uploads: Arc<Mutex<UploadQueue>>,
    credits: Arc<Mutex<CreditLedger>>,
) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let config = config.clone();
                let shared = Arc::clone(&shared);
                let uploads = Arc::clone(&uploads);
                let credits = Arc::clone(&credits);
                let _ = thread::Builder::new()
                    .name("lphant-ed2k-upload".to_string())
                    .spawn(move || {
                        handle_upload_peer(stream, &config, &shared, &uploads, &credits)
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

fn hashset_answer_packet(shared: &SharedFile) -> io::Result<Packet> {
    let mut payload = shared.file_hash.to_vec();
    if shared.size <= PART_SIZE {
        payload.extend_from_slice(&0u16.to_le_bytes());
        return Ok(Packet::new(ClientCommand::HashSetAnswer as u8, payload));
    }
    let count = shared.size.div_ceil(PART_SIZE);
    if count > u16::MAX as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file has too many eDonkey parts for a hashset",
        ));
    }
    let mut file = File::open(&shared.path)?;
    let mut remaining = shared.size;
    let mut hashes = Vec::with_capacity(count as usize);
    while remaining > 0 {
        let len = remaining.min(PART_SIZE) as usize;
        let mut data = vec![0u8; len];
        file.read_exact(&mut data)?;
        hashes.push(md4(&data));
        remaining -= len as u64;
    }
    payload.extend_from_slice(&(hashes.len() as u16).to_le_bytes());
    for hash in hashes {
        payload.extend_from_slice(&hash);
    }
    Ok(Packet::new(ClientCommand::HashSetAnswer as u8, payload))
}

fn handle_upload_peer(
    stream: std::net::TcpStream,
    config: &Ed2kConfig,
    shared: &Mutex<HashMap<[u8; 16], SharedFile>>,
    uploads: &Mutex<UploadQueue>,
    credits: &Mutex<CreditLedger>,
) {
    let mut connection = Connection::from_stream(stream);
    connection.set_rate_limiters(
        config.download_limiter.clone(),
        config.upload_limiter.clone(),
    );
    let _ = connection.set_read_timeout(Some(Duration::from_secs(30)));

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
    let user_name = hello
        .tags
        .iter()
        .find_map(|tag| match (&tag.id, &tag.value) {
            (TagId::Id(1), TagValue::String(name)) => Some(name.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "peer".to_string());
    let mut requested: Option<[u8; 16]> = None;

    while let Ok(packet) = connection.recv() {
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
                if let Some(shared_file) = lock(shared).get(&file_hash).cloned() {
                    let Ok(answer) = hashset_answer_packet(&shared_file) else {
                        break;
                    };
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
                if !lock(shared).contains_key(&start.file_hash) {
                    let _ = connection.send(&no_file_packet(start.file_hash));
                    break;
                }
                requested = Some(start.file_hash);
                if connection.send(&AcceptUploadRequest.to_packet()).is_err() {
                    break;
                }
            }
            Some(ClientCommand::RequestParts) => {
                let Ok(request) = BlockRequest::parse(&packet.payload) else {
                    break;
                };
                let file_hash = requested.unwrap_or(request.file_hash);
                let Some(shared_file) = lock(shared).get(&file_hash).cloned() else {
                    break;
                };
                let Ok(mut file) = File::open(&shared_file.path) else {
                    break;
                };
                let mut uploads = lock(uploads);
                uploads.enqueue_with_priority(
                    UploadPeer::new(user_hash, user_name.clone(), shared_file.size)
                        .with_file_hash(shared_file.file_hash),
                    shared_file.priority,
                );
                uploads.grant_next();
                let mut credits = lock(credits);
                if upload_file_to_peer(
                    &mut connection,
                    &mut uploads,
                    &mut credits,
                    &user_hash,
                    file_hash,
                    &mut file,
                    shared_file.size,
                    &request.blocks,
                )
                .is_err()
                {
                    break;
                }
            }
            Some(ClientCommand::CancelTransfer) => break,
            _ => {}
        }
    }

    lock(uploads).complete(&user_hash);
}

#[allow(clippy::too_many_arguments)]
fn run(
    config: Ed2kConfig,
    status: Arc<Mutex<Ed2kStatus>>,
    sources: Arc<Mutex<HashMap<[u8; 16], Vec<Source>>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], ActiveSource>>>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    transfers: Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    workers: Arc<Mutex<HashMap<[u8; 16], JoinHandle<()>>>>,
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
                    status.last_error = Some(format!("connect {server}: {error}"));
                });
                wait_before_retry(&config, &commands, &stop, &status, &mut server, &mut wanted);
                continue;
            }
        };

        update(&status, |status| {
            status.server = Some(server);
            status.connected = true;
            status.last_error = None;
        });

        let reason = session_loop(
            &mut connection,
            &status,
            &sources,
            &active_sources,
            &events,
            &transfers,
            &workers,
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
    sources: &Mutex<HashMap<[u8; 16], Vec<Source>>>,
    active_sources: &Arc<Mutex<HashMap<[u8; 16], ActiveSource>>>,
    events: &Arc<Mutex<Vec<TransferEvent>>>,
    transfers: &Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    workers: &Arc<Mutex<HashMap<[u8; 16], JoinHandle<()>>>>,
    config: &Ed2kConfig,
    commands: &Receiver<Command>,
    worker_commands: &Sender<Command>,
    stop: &AtomicBool,
    server: &mut SocketAddr,
    wanted: &mut bool,
    low_id_retry: &mut LowIdRetryHelper,
) -> Option<String> {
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
                    if let Ok(found) = &result {
                        if !found.is_empty() {
                            lock(sources).insert(file_hash, found.clone());
                        }
                    }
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
                    reply,
                } => {
                    let file_hash = download.file_hash;
                    let mut peers = initial_sources;
                    peers.extend(lock(sources).get(&file_hash).cloned().unwrap_or_default());
                    if peers.is_empty() {
                        match run_sources(
                            connection,
                            status,
                            &file_hash,
                            stop,
                            low_id_retry,
                            config,
                        ) {
                            Ok(found) => {
                                if !found.is_empty() {
                                    lock(sources).insert(file_hash, found.clone());
                                }
                                peers = found;
                            }
                            Err(error) => {
                                let retry = is_low_id_retry_error(&error);
                                let _ = reply.send(Err(error));
                                if retry {
                                    return Some("retrying connection after low ID".to_string());
                                }
                                continue;
                            }
                        }
                    }
                    dedupe_sources(&mut peers);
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
                        let worker_transfers = Arc::clone(transfers);
                        let worker_commands = worker_commands.clone();
                        let read_timeout = config.peer_read_timeout;
                        let connect_timeout = config.peer_connect_timeout;
                        let retry_delay = config.retry_delay;
                        let download_limiter = config.download_limiter.clone();
                        let upload_limiter = config.upload_limiter.clone();
                        let handle = thread::Builder::new()
                            .name(format!("lphant-transfer-{}", hex(&file_hash)))
                            .spawn(move || {
                                transfer_worker(
                                    download,
                                    part_path,
                                    peers,
                                    attempts,
                                    cancel,
                                    worker_events,
                                    worker_active_sources,
                                    worker_transfers,
                                    worker_commands,
                                    read_timeout,
                                    connect_timeout,
                                    retry_delay,
                                    download_limiter,
                                    upload_limiter,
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
    connection.get_sources(file_hash)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut sources = Vec::new();
    while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        match connection.recv() {
            Ok(packet) => match ServerCommand::from_u8(packet.command) {
                Some(ServerCommand::FoundSources) => {
                    for entry in parse_found_sources(&packet.payload)? {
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

fn dedupe_sources(sources: &mut Vec<Source>) {
    let mut seen = std::collections::HashSet::new();
    sources.retain(|source| seen.insert((source.ip, source.port)));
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

fn push_event(events: &Mutex<Vec<TransferEvent>>, event: TransferEvent) {
    lock(events).push(event);
}

#[allow(clippy::too_many_arguments)]
fn transfer_worker(
    mut download: Download,
    part_path: PathBuf,
    mut sources: Vec<Source>,
    attempts: usize,
    cancel: Arc<AtomicBool>,
    events: Arc<Mutex<Vec<TransferEvent>>>,
    active_sources: Arc<Mutex<HashMap<[u8; 16], ActiveSource>>>,
    transfers: Arc<Mutex<HashMap<[u8; 16], Arc<AtomicBool>>>>,
    commands: Sender<Command>,
    read_timeout: Duration,
    connect_timeout: Duration,
    retry_delay: Duration,
    download_limiter: Option<Arc<TokenBucket>>,
    upload_limiter: Option<Arc<TokenBucket>>,
) {
    let file_hash = download.file_hash;
    let mut store = match PartFileStore::open(&part_path) {
        Ok(mut store) => {
            let _ = store.set_len(download.size);
            store
        }
        Err(error) => {
            clear_active_source(&active_sources, file_hash, &cancel);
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
    };

    let mut last_error = "no sources".to_string();
    for attempt in 0..attempts.max(1) {
        if cancel.load(Ordering::Relaxed) {
            return cancel_transfer(&events, &active_sources, &transfers, file_hash, &cancel);
        }
        for source in &sources {
            if cancel.load(Ordering::Relaxed) {
                return cancel_transfer(&events, &active_sources, &transfers, file_hash, &cancel);
            }
            let address = SocketAddrV4::new(Ipv4Addr::from(source.ip.to_le_bytes()), source.port);
            let mut connection = match ServerConnection::connect_timeout(address, connect_timeout) {
                Ok(connection) => connection,
                Err(error) => {
                    last_error = format!("{address}: {error}");
                    continue;
                }
            };
            connection.set_rate_limiters(download_limiter.clone(), upload_limiter.clone());
            let _ = connection.set_read_timeout(Some(read_timeout));
            lock(&active_sources).insert(
                file_hash,
                ActiveSource {
                    source: *source,
                    cancel: Arc::clone(&cancel),
                },
            );

            let result = download_from_peer_cancellable(
                &mut connection,
                &mut download,
                &mut store,
                |progress| {
                    push_event(
                        &events,
                        TransferEvent::Progress {
                            file_hash,
                            download: progress.clone(),
                        },
                    );
                },
                || cancel.load(Ordering::Relaxed),
            );
            clear_active_source(&active_sources, file_hash, &cancel);

            match result {
                Ok(_) => {
                    push_event(
                        &events,
                        TransferEvent::Completed {
                            file_hash,
                            download: download.clone(),
                        },
                    );
                    finish_transfer(&transfers, file_hash, &cancel);
                    return;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                    return cancel_transfer(
                        &events,
                        &active_sources,
                        &transfers,
                        file_hash,
                        &cancel,
                    );
                }
                Err(error) => {
                    if cancel.load(Ordering::Relaxed) {
                        return cancel_transfer(
                            &events,
                            &active_sources,
                            &transfers,
                            file_hash,
                            &cancel,
                        );
                    }
                    last_error = format!("{address}: {error}");
                }
            }
        }
        if attempt + 1 < attempts.max(1) {
            if cancel.load(Ordering::Relaxed) {
                return cancel_transfer(&events, &active_sources, &transfers, file_hash, &cancel);
            }
            thread::sleep(retry_delay);
            if cancel.load(Ordering::Relaxed) {
                return cancel_transfer(&events, &active_sources, &transfers, file_hash, &cancel);
            }
            // Ask the server thread for fresh sources between attempts
            // instead of retrying only the initial list. A failed or
            // empty refresh keeps the previous sources.
            if let Some(fresh) = refresh_sources(&commands, &file_hash, &cancel) {
                if cancel.load(Ordering::Relaxed) {
                    return cancel_transfer(
                        &events,
                        &active_sources,
                        &transfers,
                        file_hash,
                        &cancel,
                    );
                }
                if !fresh.is_empty() {
                    sources = merge_sources(fresh, sources);
                }
            }
        }
    }

    clear_active_source(&active_sources, file_hash, &cancel);
    push_event(
        &events,
        TransferEvent::Failed {
            file_hash,
            error: last_error,
        },
    );
    finish_transfer(&transfers, file_hash, &cancel);
}

fn clear_active_source(
    active_sources: &Mutex<HashMap<[u8; 16], ActiveSource>>,
    file_hash: [u8; 16],
    cancel: &Arc<AtomicBool>,
) {
    let mut active = lock(active_sources);
    let is_current = active
        .get(&file_hash)
        .is_some_and(|entry| Arc::ptr_eq(&entry.cancel, cancel));
    if is_current {
        active.remove(&file_hash);
    }
}

fn cancel_transfer(
    events: &Mutex<Vec<TransferEvent>>,
    active_sources: &Mutex<HashMap<[u8; 16], ActiveSource>>,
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
    use crate::client::{BlockRequest, ClientHello, FileStatus, HashSetResponse, SendingPart};
    use crate::packet::Packet;
    use crate::protocol::{ClientCommand, ServerCommand};
    use crate::server::SearchRequest;
    use crate::tags::{Tag, TagId, TagValue};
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
            assert_eq!(sources.command, ServerCommand::GetSources as u8);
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
                port: 5000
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
            assert_eq!(request.command, ServerCommand::GetSources as u8);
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
        assert_eq!(config.peer_connect_timeout, Duration::from_secs(5));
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
        let path = std::env::temp_dir().join(format!(
            "lphant-shared-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, &data).unwrap();

        let mut config = Ed2kConfig::new("127.0.0.1:1".parse().unwrap());
        config.listen_port = Some(0);
        config.reconnect_delay = Duration::from_millis(50);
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
            let stream = std::net::TcpStream::connect(listen_addr).unwrap();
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
        service.unshare_file(&hash);
        assert!(service.shared_files().is_empty());
        drop(service);
        let _ = std::fs::remove_file(path);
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
            let stream = std::net::TcpStream::connect(listen_addr).unwrap();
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
        let shared = SharedFile {
            file_hash,
            name: "multi.bin".into(),
            size: data.len() as u64,
            path: path.clone(),
            priority: PRIORITY_NORMAL,
        };
        let packet = hashset_answer_packet(&shared).unwrap();
        assert_eq!(packet.command, ClientCommand::HashSetAnswer as u8);
        let parsed = HashSetResponse::parse(&packet.payload).unwrap();
        assert_eq!(parsed.file_hash, file_hash);
        assert_eq!(parsed.hashes, vec![first_hash, second_hash]);
        assert!(parsed.verify());
        let _ = std::fs::remove_file(path);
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
        };
        let working = Source {
            ip: peer_ip,
            port: peer_addr.port(),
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
            assert_eq!(request.command, ServerCommand::GetSources as u8);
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
        };
        let active = Source {
            ip: peer_ip,
            port: peer_addr.port(),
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
            let (mut stream, _) = listener.accept().unwrap();
            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);
            let mut payload = low_id_limit.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();
            thread::sleep(Duration::from_millis(300));
        });

        let service = Ed2kService::start(Ed2kConfig::new(addr)).unwrap();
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
}
