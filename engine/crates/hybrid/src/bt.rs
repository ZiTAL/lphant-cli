//! Minimal multi-peer BitTorrent worker for hybrid downloads.
//!
//! It uses the wire primitives from `lphant-bittorrent` (HTTP tracker, peer
//! handshake/messages) and writes blocks into [`HybridFile`], where SHA-1
//! pieces and eDonkey MD4 chunks are verified together. Normal torrents keep
//! using librqbit; this worker is only attached to hybrid files.

use std::collections::{HashSet, VecDeque};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lphant_bittorrent::peer::{
    connect, read_handshake, read_message, write_handshake, write_message, Handshake, Message,
    PeerError, DEFAULT_TIMEOUT as PEER_TIMEOUT,
};
use lphant_bittorrent::tracker::{AnnounceEvent, AnnounceRequest};
use lphant_bittorrent::udp_tracker::announce_tracker_with_timeout;

use crate::file::HybridFile;

const MAX_PEERS: usize = 8;

pub type DhtPeerLookup = Arc<dyn Fn([u8; 20], Duration) -> Vec<SocketAddr> + Send + Sync>;

#[derive(Clone)]
pub struct HybridBtConfig {
    pub info_hash: [u8; 20],
    pub peer_id: [u8; 20],
    pub trackers: Vec<String>,
    pub initial_peers: Vec<SocketAddr>,
    /// Bind port for the incoming seeding listener (`None` = ephemeral).
    pub listen_port: Option<u16>,
    pub timeout: Duration,
    pub cancel: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub dht_lookup: Option<DhtPeerLookup>,
}

impl HybridBtConfig {
    pub fn new(info_hash: [u8; 20], peer_id: [u8; 20]) -> Self {
        Self {
            info_hash,
            peer_id,
            trackers: Vec::new(),
            initial_peers: Vec::new(),
            listen_port: None,
            timeout: PEER_TIMEOUT,
            cancel: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            dht_lookup: None,
        }
    }
}

pub struct BtHybridWorker {
    cancel: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    listen_addr: Option<SocketAddr>,
    listen_error: Option<String>,
    handle: Option<JoinHandle<()>>,
}

impl BtHybridWorker {
    pub fn spawn(file: Arc<HybridFile>, config: HybridBtConfig) -> Self {
        let cancel = Arc::clone(&config.cancel);
        let paused = Arc::clone(&config.paused);
        let socket = SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.listen_port.unwrap_or(0)));
        let (listener, listen_error) = match TcpListener::bind(socket) {
            Ok(listener) => {
                let _ = listener.set_nonblocking(true);
                (Some(listener), None)
            }
            Err(error) => (None, Some(format!("bind {socket}: {error}"))),
        };
        let listen_addr = listener.as_ref().and_then(|l| l.local_addr().ok());
        let announce_port = listen_addr.map(|addr| addr.port()).unwrap_or(0);
        let handle = thread::Builder::new()
            .name("lphant-hybrid-bt".to_string())
            .spawn(move || run_worker(file, config, listener, announce_port))
            .ok();
        Self {
            cancel,
            paused,
            listen_addr,
            listen_error,
            handle,
        }
    }

    pub fn listen_addr(&self) -> Option<SocketAddr> {
        self.listen_addr
    }

    pub fn listen_error(&self) -> Option<&str> {
        self.listen_error.as_deref()
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::Relaxed);
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn take_handle(&mut self) -> Option<JoinHandle<()>> {
        self.handle.take()
    }
}

impl Drop for BtHybridWorker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn run_worker(
    file: Arc<HybridFile>,
    config: HybridBtConfig,
    listener: Option<TcpListener>,
    announce_port: u16,
) {
    let mut peers: VecDeque<SocketAddr> = config.initial_peers.iter().copied().collect();
    let mut known: HashSet<SocketAddr> = HashSet::new();
    let mut download_handles: Vec<JoinHandle<()>> = Vec::new();
    let mut seed_handles: Vec<JoinHandle<()>> = Vec::new();
    let mut next_announce = Instant::now();
    let mut next_dht = Instant::now();
    let mut started_announced = false;
    let mut completed_announced = false;
    loop {
        if config.cancel.load(Ordering::Relaxed) || file.error().is_some() {
            break;
        }
        let complete = file.is_complete();
        if !config.paused.load(Ordering::Relaxed) && Instant::now() >= next_announce {
            let event = if complete {
                if completed_announced {
                    None
                } else {
                    completed_announced = true;
                    Some(AnnounceEvent::Completed)
                }
            } else if started_announced {
                None
            } else {
                started_announced = true;
                Some(AnnounceEvent::Started)
            };
            let left = file.spec().size.saturating_sub(file.progress_bytes());
            let request = AnnounceRequest {
                info_hash: config.info_hash,
                peer_id: config.peer_id,
                port: announce_port,
                uploaded: 0,
                downloaded: file.progress_bytes(),
                left,
                event,
                compact: true,
                numwant: None,
            };
            let mut interval = 30u64;
            for tracker in &config.trackers {
                if let Ok(response) =
                    announce_tracker_with_timeout(tracker, &request, Duration::from_secs(3))
                {
                    interval = interval.min(response.interval.clamp(5, 600));
                    if !complete {
                        for peer in response.peers {
                            let addr = SocketAddr::V4(SocketAddrV4::new(peer.ip, peer.port));
                            if !known.contains(&addr) && !peers.contains(&addr) {
                                peers.push_back(addr);
                            }
                        }
                    }
                }
            }
            next_announce = Instant::now() + Duration::from_secs(interval);
        }
        if !complete {
            while download_handles.len() < MAX_PEERS {
                let Some(addr) = peers.pop_front() else {
                    break;
                };
                if !known.insert(addr) {
                    continue;
                }
                let worker_file = Arc::clone(&file);
                let worker_info_hash = config.info_hash;
                let worker_peer_id = config.peer_id;
                let worker_timeout = config.timeout;
                let worker_cancel = Arc::clone(&config.cancel);
                let worker_paused = Arc::clone(&config.paused);
                if let Ok(handle) = thread::Builder::new()
                    .name(format!("lphant-hybrid-peer-{addr}"))
                    .spawn(move || {
                        run_peer(
                            worker_file,
                            addr,
                            worker_info_hash,
                            worker_peer_id,
                            worker_timeout,
                            worker_cancel,
                            worker_paused,
                        )
                    })
                {
                    download_handles.push(handle);
                }
            }
        }
        let mut remaining = Vec::new();
        for handle in download_handles {
            if handle.is_finished() {
                let _ = handle.join();
            } else {
                remaining.push(handle);
            }
        }
        download_handles = remaining;
        if !complete && !config.paused.load(Ordering::Relaxed) && Instant::now() >= next_dht {
            next_dht = Instant::now() + Duration::from_secs(30);
            if let Some(lookup) = &config.dht_lookup {
                for addr in lookup(config.info_hash, Duration::from_secs(3)) {
                    if !known.contains(&addr) && !peers.contains(&addr) {
                        peers.push_back(addr);
                    }
                }
            }
        }

        if let Some(listener) = &listener {
            loop {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let incoming_file = Arc::clone(&file);
                        let info_hash = config.info_hash;
                        let peer_id = config.peer_id;
                        let timeout = config.timeout;
                        let cancel = Arc::clone(&config.cancel);
                        if let Ok(handle) = thread::Builder::new()
                            .name("lphant-hybrid-seed".to_string())
                            .spawn(move || {
                                run_incoming_peer(
                                    stream,
                                    incoming_file,
                                    info_hash,
                                    peer_id,
                                    timeout,
                                    cancel,
                                )
                            })
                        {
                            seed_handles.push(handle);
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
        }
        let mut remaining_seed = Vec::new();
        for handle in seed_handles {
            if handle.is_finished() {
                let _ = handle.join();
            } else {
                remaining_seed.push(handle);
            }
        }
        seed_handles = remaining_seed;
        thread::sleep(Duration::from_millis(50));
    }
    config.cancel.store(true, Ordering::Relaxed);
    for handle in download_handles {
        let _ = handle.join();
    }
    for handle in seed_handles {
        let _ = handle.join();
    }
}

fn run_incoming_peer(
    mut stream: TcpStream,
    file: Arc<HybridFile>,
    info_hash: [u8; 20],
    peer_id: [u8; 20],
    timeout: Duration,
    cancel: Arc<AtomicBool>,
) {
    let _ = stream.set_read_timeout(Some(timeout.max(Duration::from_secs(1))));
    let _ = stream.set_write_timeout(Some(timeout));
    let remote = match read_handshake(&mut stream) {
        Ok(handshake) => handshake,
        Err(_) => return,
    };
    if remote.info_hash != info_hash {
        return;
    }
    if write_handshake(&mut stream, &Handshake::new(info_hash, peer_id)).is_err() {
        return;
    }
    let piece_count = file.spec().piece_count();
    let mut bitfield = vec![0u8; piece_count.div_ceil(8)];
    for (index, byte) in bitfield.iter_mut().enumerate() {
        let piece = index * 8;
        for offset in 0..8 {
            let piece_index = piece + offset;
            if piece_index < piece_count && file.is_bt_piece_verified(piece_index) {
                *byte |= 0x80 >> offset;
            }
        }
    }
    if write_message(&mut stream, &Message::Bitfield(bitfield)).is_err() {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
    loop {
        if cancel.load(Ordering::Relaxed) || file.error().is_some() {
            break;
        }
        match read_message(&mut stream) {
            Ok(Message::Interested) => {
                if write_message(&mut stream, &Message::Unchoke).is_err() {
                    break;
                }
            }
            Ok(Message::Request {
                index,
                begin,
                length,
            }) => {
                if !serve_upload(&mut stream, &file, index, begin, length) {
                    break;
                }
            }
            Ok(Message::KeepAlive)
            | Ok(Message::NotInterested)
            | Ok(Message::Bitfield(_))
            | Ok(Message::Have(_))
            | Ok(Message::Unchoke)
            | Ok(Message::Choke)
            | Ok(Message::Cancel { .. })
            | Ok(Message::Port(_))
            | Ok(Message::Piece { .. }) => {}
            Err(PeerError::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if write_message(&mut stream, &Message::KeepAlive).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

fn run_peer(
    file: Arc<HybridFile>,
    addr: SocketAddr,
    info_hash: [u8; 20],
    peer_id: [u8; 20],
    timeout: Duration,
    cancel: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
) {
    while !cancel.load(Ordering::Relaxed) && !file.is_complete() && file.error().is_none() {
        if paused.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(50));
            continue;
        }
        let (mut stream, _handshake) = match connect(addr, info_hash, peer_id, timeout) {
            Ok(connection) => connection,
            Err(_) => {
                thread::sleep(Duration::from_millis(200));
                continue;
            }
        };
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        if write_message(&mut stream, &Message::Interested).is_err() {
            thread::sleep(Duration::from_millis(200));
            continue;
        }
        let piece_count = file.spec().piece_count();
        let mut peer_has = vec![false; piece_count];
        let mut saw_bitfield = false;
        let mut unchoked = false;
        let deadline = Instant::now() + timeout.max(Duration::from_secs(2));
        while Instant::now() < deadline {
            match read_message(&mut stream) {
                Ok(Message::Unchoke) => {
                    unchoked = true;
                    break;
                }
                Ok(Message::Bitfield(bytes)) => {
                    saw_bitfield = true;
                    for (index, has) in peer_has.iter_mut().enumerate().take(piece_count) {
                        if bytes
                            .get(index / 8)
                            .is_some_and(|byte| byte & (0x80 >> (index % 8)) != 0)
                        {
                            *has = true;
                        }
                    }
                }
                Ok(Message::Have(index)) => {
                    saw_bitfield = true;
                    if let Some(slot) = peer_has.get_mut(index as usize) {
                        *slot = true;
                    }
                }
                Ok(Message::Request {
                    index,
                    begin,
                    length,
                }) => {
                    if !serve_upload(&mut stream, &file, index, begin, length) {
                        break;
                    }
                }
                Ok(Message::Choke) => {
                    unchoked = false;
                }
                Ok(Message::KeepAlive)
                | Ok(Message::Interested)
                | Ok(Message::NotInterested)
                | Ok(Message::Cancel { .. })
                | Ok(Message::Port(_))
                | Ok(Message::Piece { .. }) => {}
                Err(_) => break,
            }
        }
        if !saw_bitfield {
            peer_has.fill(true);
        }
        if !unchoked {
            thread::sleep(Duration::from_millis(200));
            continue;
        }
        let mut connected = true;
        while connected
            && !cancel.load(Ordering::Relaxed)
            && !file.is_complete()
            && file.error().is_none()
        {
            if paused.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(50));
                continue;
            }
            let Some((piece, begin, length)) =
                file.next_bt_work_for(|index| peer_has.get(index).copied().unwrap_or(false))
            else {
                thread::sleep(Duration::from_millis(20));
                continue;
            };
            let request = Message::Request {
                index: piece,
                begin,
                length,
            };
            if write_message(&mut stream, &request).is_err() {
                file.release_bt_claim(piece, begin, length);
                break;
            }
            let mut awaiting = true;
            while awaiting {
                match read_message(&mut stream) {
                    Ok(Message::Piece {
                        index,
                        begin: got_begin,
                        data,
                    }) if index == piece && got_begin == begin => {
                        if data.len() != length as usize {
                            file.release_bt_claim(piece, begin, length);
                            connected = false;
                        } else if file.write_bt_block(piece, begin, &data).is_err() {
                            connected = false;
                        }
                        awaiting = false;
                    }
                    Ok(Message::Piece { .. })
                    | Ok(Message::KeepAlive)
                    | Ok(Message::Unchoke)
                    | Ok(Message::Bitfield(_)) => {}
                    Ok(Message::Have(index)) => {
                        if let Some(slot) = peer_has.get_mut(index as usize) {
                            *slot = true;
                        }
                    }
                    Ok(Message::Request {
                        index,
                        begin: upload_begin,
                        length: upload_len,
                    }) => {
                        if !serve_upload(&mut stream, &file, index, upload_begin, upload_len) {
                            file.release_bt_claim(piece, begin, length);
                            connected = false;
                            awaiting = false;
                        }
                    }
                    Ok(Message::Choke) => {
                        file.release_bt_claim(piece, begin, length);
                        connected = false;
                        awaiting = false;
                    }
                    Ok(Message::Interested)
                    | Ok(Message::NotInterested)
                    | Ok(Message::Cancel { .. })
                    | Ok(Message::Port(_)) => {}
                    Err(_) => {
                        file.release_bt_claim(piece, begin, length);
                        connected = false;
                        awaiting = false;
                    }
                }
            }
        }
        if !cancel.load(Ordering::Relaxed) && !file.is_complete() && file.error().is_none() {
            thread::sleep(Duration::from_millis(100));
        }
    }
}

fn serve_upload(
    stream: &mut std::net::TcpStream,
    file: &HybridFile,
    index: u32,
    begin: u32,
    length: u32,
) -> bool {
    let piece_index = index as usize;
    if !file.is_bt_piece_verified(piece_index) {
        return true;
    }
    let piece_count = file.spec().piece_count();
    if piece_index >= piece_count {
        return true;
    }
    let (piece_start, piece_end) = file.spec().piece_range(piece_index);
    let offset = piece_start + begin as u64;
    let end = offset.saturating_add(length as u64);
    if end > piece_end || length == 0 {
        return true;
    }
    let Ok(data) = file.read_at(offset, length as usize) else {
        return true;
    };
    write_message(stream, &Message::Piece { index, begin, data }).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HybridSpec;
    use lphant_bittorrent::bencode::{self, Value};
    use lphant_bittorrent::peer::{
        read_handshake, read_message as peer_read_message, write_handshake,
        write_message as peer_write_message, Handshake,
    };
    use lphant_bittorrent::torrent::{TorrentFile, TorrentInfo};
    use lphant_core::md4::md4;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "lphant-hybrid-bt-{tag}-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn torrent_for(
        name: &str,
        data: &[u8],
        piece_length: u64,
        announce: String,
        info_hash: [u8; 20],
    ) -> TorrentInfo {
        let announce = if announce.is_empty() {
            None
        } else {
            Some(announce)
        };
        TorrentInfo {
            announce: announce.clone(),
            trackers: announce.into_iter().collect(),
            info_hash,
            name: name.to_string(),
            piece_length,
            pieces: data
                .chunks(piece_length as usize)
                .map(lphant_bittorrent::sha1::sha1)
                .collect(),
            total_length: data.len() as u64,
            files: vec![TorrentFile {
                path: name.to_string(),
                length: data.len() as u64,
            }],
            single_file: true,
        }
    }

    fn spawn_tracker(peer: SocketAddr, info_hash: [u8; 20]) -> (String, JoinHandle<()>) {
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
            let encoded_hash: String = info_hash
                .iter()
                .map(|byte| format!("%{byte:02X}"))
                .collect();
            assert!(
                request_text.contains(&format!("info_hash={encoded_hash}"))
                    || request_text.contains("info_hash="),
                "tracker request missing info_hash: {request_text}"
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
        (format!("http://{}/announce", addr), handle)
    }

    fn spawn_seeder(
        data: Vec<u8>,
        piece_length: u64,
        info_hash: [u8; 20],
    ) -> (SocketAddr, JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let client = read_handshake(&mut stream).unwrap();
            assert_eq!(client.info_hash, info_hash);
            write_handshake(&mut stream, &Handshake::new(info_hash, [0x99; 20])).unwrap();
            let piece_count = data.len().div_ceil(piece_length as usize);
            let mut bitfield = vec![0u8; piece_count.div_ceil(8)];
            for index in 0..piece_count {
                bitfield[index / 8] |= 0x80 >> (index % 8);
            }
            let mut sent_bitfield = false;
            while let Ok(message) = peer_read_message(&mut stream) {
                match message {
                    Message::Interested if !sent_bitfield => {
                        peer_write_message(&mut stream, &Message::Bitfield(bitfield.clone()))
                            .unwrap();
                        peer_write_message(&mut stream, &Message::Unchoke).unwrap();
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
                            peer_write_message(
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
    fn bt_worker_downloads_and_cross_verifies_through_tracker() {
        let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 29 + 7) as u8).collect();
        let info_hash = [0x42; 20];
        let (peer_addr, peer_handle) = spawn_seeder(data.clone(), 16 * 1024, info_hash);
        let (announce, tracker_handle) = spawn_tracker(peer_addr, info_hash);
        let torrent = torrent_for("hybrid.bin", &data, 16 * 1024, announce, info_hash);
        let spec =
            HybridSpec::from_parts("hybrid.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let path = temp_path("worker");
        let file = HybridFile::open(spec, &path).unwrap();
        let mut config = HybridBtConfig::new(info_hash, *b"-TEST01-000000000001");
        config.trackers = torrent.trackers.clone();
        config.timeout = Duration::from_secs(3);
        let mut worker = BtHybridWorker::spawn(Arc::clone(&file), config);

        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline && !file.is_complete() && file.error().is_none() {
            thread::sleep(Duration::from_millis(20));
        }
        let stats = file.stats();
        assert!(stats.complete, "stats: {stats:?}");
        assert_eq!(stats.edk_chunks_verified, 1);
        assert_eq!(stats.bt_pieces_verified, 4);
        assert_eq!(std::fs::read(&path).unwrap(), data);
        worker.cancel();
        let _ = worker.take_handle().map(JoinHandle::join);
        tracker_handle.join().unwrap();
        peer_handle.join().unwrap();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    fn spawn_udp_tracker(peer: SocketAddr, info_hash: [u8; 20]) -> (String, JoinHandle<()>) {
        use std::net::UdpSocket;

        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let mut buffer = [0u8; 512];
            let (size, from) = socket.recv_from(&mut buffer).unwrap();
            assert_eq!(size, 16);
            let tx = u32::from_be_bytes(buffer[12..16].try_into().unwrap());
            let mut response = Vec::new();
            response.extend_from_slice(&0u32.to_be_bytes());
            response.extend_from_slice(&tx.to_be_bytes());
            response.extend_from_slice(&0x1122_3344_5566_7788u64.to_be_bytes());
            socket.send_to(&response, from).unwrap();

            let (size, from) = socket.recv_from(&mut buffer).unwrap();
            assert_eq!(size, 98);
            assert_eq!(&buffer[16..36], &info_hash);
            let announce_tx = u32::from_be_bytes(buffer[12..16].try_into().unwrap());
            let SocketAddr::V4(peer_v4) = peer else {
                panic!("IPv4 peer required");
            };
            let mut response = Vec::new();
            response.extend_from_slice(&1u32.to_be_bytes());
            response.extend_from_slice(&announce_tx.to_be_bytes());
            response.extend_from_slice(&5u32.to_be_bytes());
            response.extend_from_slice(&1u32.to_be_bytes());
            response.extend_from_slice(&1u32.to_be_bytes());
            response.extend_from_slice(&peer_v4.ip().octets());
            response.extend_from_slice(&peer_v4.port().to_be_bytes());
            socket.send_to(&response, from).unwrap();
        });
        (format!("udp://{addr}/announce"), handle)
    }

    #[test]
    fn bt_worker_uses_udp_tracker_and_dht_provider() {
        // UDP tracker path.
        let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 31 + 9) as u8).collect();
        let info_hash = [0x44; 20];
        let (peer_addr, peer_handle) = spawn_seeder(data.clone(), 16 * 1024, info_hash);
        let (announce, tracker_handle) = spawn_udp_tracker(peer_addr, info_hash);
        let torrent = torrent_for("udp.bin", &data, 16 * 1024, announce, info_hash);
        let spec =
            HybridSpec::from_parts("udp.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let path = temp_path("udp-tracker");
        let file = HybridFile::open(spec, &path).unwrap();
        let mut config = HybridBtConfig::new(info_hash, *b"-TEST01-000000000002");
        config.trackers = torrent.trackers.clone();
        config.timeout = Duration::from_secs(3);
        let mut worker = BtHybridWorker::spawn(Arc::clone(&file), config);
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline && !file.is_complete() && file.error().is_none() {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            file.is_complete(),
            "udp tracker transfer failed: {:?}",
            file.stats()
        );
        worker.cancel();
        let _ = worker.take_handle().map(JoinHandle::join);
        tracker_handle.join().unwrap();
        peer_handle.join().unwrap();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());

        // DHT provider path (no tracker at all).
        let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 17 + 3) as u8).collect();
        let info_hash = [0x45; 20];
        let (peer_addr, peer_handle) = spawn_seeder(data.clone(), 16 * 1024, info_hash);
        let torrent = torrent_for("dht.bin", &data, 16 * 1024, String::new(), info_hash);
        let spec =
            HybridSpec::from_parts("dht.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let path = temp_path("dht");
        let file = HybridFile::open(spec, &path).unwrap();
        let mut config = HybridBtConfig::new(info_hash, *b"-TEST01-000000000003");
        config.timeout = Duration::from_secs(3);
        config.dht_lookup = Some(Arc::new(move |hash, _| {
            if hash == info_hash {
                vec![peer_addr]
            } else {
                Vec::new()
            }
        }));
        let mut worker = BtHybridWorker::spawn(Arc::clone(&file), config);
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline && !file.is_complete() && file.error().is_none() {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            file.is_complete(),
            "dht transfer failed: {:?}",
            file.stats()
        );
        worker.cancel();
        let _ = worker.take_handle().map(JoinHandle::join);
        peer_handle.join().unwrap();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    #[test]
    fn completed_worker_seeds_through_own_listener() {
        let data: Vec<u8> = (0..64 * 1024).map(|index| (index * 13 + 5) as u8).collect();
        let info_hash = [0x46; 20];
        let torrent = torrent_for("seed.bin", &data, 16 * 1024, String::new(), info_hash);
        let spec =
            HybridSpec::from_parts("seed.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let path = temp_path("seed");
        let file = HybridFile::open(spec, &path).unwrap();
        file.write_source(crate::HybridSource::Edk, 0, &data)
            .unwrap();
        assert!(file.is_complete());
        let config = HybridBtConfig::new(info_hash, *b"-TEST01-000000000004");
        let mut worker = BtHybridWorker::spawn(Arc::clone(&file), config);
        let addr = worker.listen_addr().expect("hybrid listener");
        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write_handshake(&mut stream, &Handshake::new(info_hash, [0x77; 20])).unwrap();
        let handshake = read_handshake(&mut stream).unwrap();
        assert_eq!(handshake.info_hash, info_hash);
        let bitfield = match peer_read_message(&mut stream).unwrap() {
            Message::Bitfield(bytes) => bytes,
            other => panic!("expected bitfield, got {other:?}"),
        };
        assert_eq!(bitfield.len(), 1);
        assert_eq!(bitfield[0], 0xF0); // four verified pieces
        peer_write_message(&mut stream, &Message::Interested).unwrap();
        assert_eq!(peer_read_message(&mut stream).unwrap(), Message::Unchoke);
        peer_write_message(
            &mut stream,
            &Message::Request {
                index: 0,
                begin: 0,
                length: 16 * 1024,
            },
        )
        .unwrap();
        let packet = peer_read_message(&mut stream).unwrap();
        assert_eq!(
            packet,
            Message::Piece {
                index: 0,
                begin: 0,
                data: data[..16 * 1024].to_vec(),
            }
        );
        drop(stream);
        worker.cancel();
        let _ = worker.take_handle().map(JoinHandle::join);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    #[test]
    fn worker_binds_configured_port_and_reports_bind_conflict() {
        let data: Vec<u8> = (0..16 * 1024).map(|index| (index * 5 + 1) as u8).collect();
        let info_hash = [0x47; 20];
        let torrent = torrent_for("port.bin", &data, 16 * 1024, String::new(), info_hash);
        let spec =
            HybridSpec::from_parts("port.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let path = temp_path("port");
        let file = HybridFile::open(spec, &path).unwrap();

        let probe = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
        let mut config = HybridBtConfig::new(info_hash, *b"-TEST01-000000000005");
        config.listen_port = Some(port);
        let mut worker = BtHybridWorker::spawn(Arc::clone(&file), config);
        assert_eq!(
            worker.listen_addr().map(|addr| addr.port()),
            Some(port),
            "bind error: {:?}",
            worker.listen_error()
        );
        assert_eq!(worker.listen_error(), None);
        worker.cancel();
        let _ = worker.take_handle().map(JoinHandle::join);

        let blocker = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let blocked_port = blocker.local_addr().unwrap().port();
        let mut config = HybridBtConfig::new(info_hash, *b"-TEST01-000000000006");
        config.listen_port = Some(blocked_port);
        let mut blocked = BtHybridWorker::spawn(Arc::clone(&file), config);
        assert_eq!(blocked.listen_addr(), None);
        let error = blocked.listen_error().expect("bind conflict reported");
        assert!(
            error.contains("bind") && error.contains(&blocked_port.to_string()),
            "{error}"
        );
        blocked.cancel();
        let _ = blocked.take_handle().map(JoinHandle::join);
        drop(blocker);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }
}
