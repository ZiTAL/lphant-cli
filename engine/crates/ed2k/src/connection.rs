//! Blocking TCP connection to an eDonkey server or peer.

use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lphant_core::rate_limit::TokenBucket;

use crate::client::{parse_found_sources, Source};
use crate::packet::Packet;
use crate::protocol::ServerCommand;
use crate::server::{
    CallbackRequest, GetServerListRequest, GetSourcesRequest, LoginRequest, SearchRequest,
};

/// Default TCP connect timeout used by [`Connection::connect`].
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Connection {
    stream: TcpStream,
    download_limiter: Option<Arc<TokenBucket>>,
    upload_limiter: Option<Arc<TokenBucket>>,
}

/// A connection to an eDonkey server.
pub type ServerConnection = Connection;
/// A connection to an eDonkey peer.
pub type PeerConnection = Connection;

impl Connection {
    pub fn connect(addr: impl ToSocketAddrs) -> io::Result<Self> {
        Self::connect_timeout(addr, DEFAULT_CONNECT_TIMEOUT)
    }

    /// Connects with a bounded timeout across all resolved addresses.
    pub fn connect_timeout(addr: impl ToSocketAddrs, timeout: Duration) -> io::Result<Self> {
        let addresses: Vec<SocketAddr> = addr.to_socket_addrs()?.collect();
        if addresses.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no socket addresses to connect",
            ));
        }

        let deadline = Instant::now() + timeout;
        let mut last_error: Option<(SocketAddr, io::Error)> = None;
        for address in addresses {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("connect to {address} timed out"),
                ));
            }
            match TcpStream::connect_timeout(&address, remaining) {
                Ok(stream) => {
                    let _ = stream.set_nodelay(true);
                    return Ok(Self {
                        stream,
                        download_limiter: None,
                        upload_limiter: None,
                    });
                }
                Err(error) => last_error = Some((address, error)),
            }
        }

        let (address, error) = last_error.expect("non-empty address list");
        let kind = if matches!(
            error.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
        ) {
            io::ErrorKind::TimedOut
        } else {
            error.kind()
        };
        Err(io::Error::new(
            kind,
            format!("connect to {address}: {error}"),
        ))
    }

    pub fn from_stream(stream: TcpStream) -> Self {
        Self {
            stream,
            download_limiter: None,
            upload_limiter: None,
        }
    }

    /// Attaches shared download/upload bandwidth limiters to this peer
    /// connection. Server connections leave them unset.
    pub fn set_rate_limiters(
        &mut self,
        download: Option<Arc<TokenBucket>>,
        upload: Option<Arc<TokenBucket>>,
    ) {
        self.download_limiter = download;
        self.upload_limiter = upload;
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)
    }

    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_write_timeout(timeout)
    }

    pub fn send(&mut self, packet: &Packet) -> io::Result<()> {
        let frame_bytes = packet.payload.len() + 5;
        if frame_bytes >= 512 {
            if let Some(limiter) = &self.upload_limiter {
                limiter.acquire(frame_bytes as u64);
            }
        }
        packet.write(&mut self.stream)
    }

    pub fn recv(&mut self) -> io::Result<Packet> {
        let packet = Packet::read(&mut self.stream)?;
        let frame_bytes = packet.payload.len() + 5;
        if frame_bytes >= 512 {
            if let Some(limiter) = &self.download_limiter {
                limiter.acquire(frame_bytes as u64);
            }
        }
        Ok(packet)
    }

    pub fn login(&mut self, request: &LoginRequest) -> io::Result<()> {
        self.send(&request.to_packet())
    }

    pub fn search(&mut self, query: &str) -> io::Result<()> {
        self.send(&SearchRequest::new(query).to_packet())
    }

    pub fn get_sources(&mut self, file_hash: &[u8; 16]) -> io::Result<()> {
        self.send(&GetSourcesRequest::new(*file_hash).to_packet())
    }

    /// Asks the server for file sources and waits up to `timeout` for a
    /// matching `FoundSources` reply. An empty result on timeout is not an
    /// error so callers can keep their previous source list.
    pub fn request_sources(
        &mut self,
        file_hash: &[u8; 16],
        timeout: Duration,
    ) -> io::Result<Vec<Source>> {
        self.get_sources(file_hash)?;
        let previous_timeout = self.stream.read_timeout().ok().flatten();
        let _ = self.set_read_timeout(Some(timeout));
        let deadline = Instant::now() + timeout;
        let mut sources = Vec::new();
        let result = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break Ok(sources);
            }
            let _ = self.set_read_timeout(Some(remaining));
            match self.recv() {
                Ok(packet) if packet.command == ServerCommand::FoundSources as u8 => {
                    match parse_found_sources(&packet.payload) {
                        Ok(entries) => {
                            for entry in entries {
                                if entry.file_hash == *file_hash {
                                    sources.extend(entry.sources);
                                }
                            }
                            if !sources.is_empty() {
                                break Ok(sources);
                            }
                        }
                        Err(error) => break Err(error),
                    }
                }
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    break Ok(sources);
                }
                Err(error) => break Err(error),
            }
        };
        let _ = self.set_read_timeout(previous_timeout);
        result
    }

    /// Asks the server to arrange a callback for a LowID client
    /// (`CallBackRequest`, 0x1C); the server answers with
    /// `CallBackRequested` (0x35) carrying the routable address.
    pub fn request_callback(&mut self, client_id: u32) -> io::Result<()> {
        self.send(&CallbackRequest::new(client_id).to_packet())
    }

    /// Asks the server for its server list (`GetServerList`, 0x14); the
    /// answer arrives as a `ServerList` (0x32) packet.
    pub fn get_server_list(&mut self) -> io::Result<()> {
        self.send(&GetServerListRequest::new().to_packet())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::{BlockRequest, FileRequest, FileStatus, SendingPart};
    use crate::download::Download;
    use crate::protocol::{ClientCommand, ServerCommand};
    use crate::server::{IdChange, SearchResultItem};
    use crate::tags::{Tag, TagId, TagValue};
    use lphant_core::partfile::PartFileStore;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn login_and_search_against_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

            let login = Packet::read(&mut stream).unwrap();
            assert_eq!(login.command, ServerCommand::LoginRequest as u8);

            let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&0u32.to_le_bytes());
            Packet::new(ServerCommand::IDChange as u8, payload)
                .write(&mut stream)
                .unwrap();

            let search = Packet::read(&mut stream).unwrap();
            assert_eq!(search.command, ServerCommand::SearchRequest as u8);

            let mut payload = 1u32.to_le_bytes().to_vec();
            payload.extend_from_slice(&[0xCC; 16]);
            payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
            payload.extend_from_slice(&5000u16.to_le_bytes());
            payload.extend_from_slice(&2u32.to_le_bytes());
            Tag::new(TagId::Id(1), TagValue::String("mock.bin".into()))
                .write(&mut payload)
                .unwrap();
            Tag::new(TagId::Id(2), TagValue::Uint32(1234))
                .write(&mut payload)
                .unwrap();
            Packet::new(ServerCommand::SearchResult as u8, payload)
                .write(&mut stream)
                .unwrap();
        });

        let mut client = ServerConnection::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        client
            .login(&LoginRequest::new([0xAA; 16], 0, 4662, "tester"))
            .unwrap();

        let id_packet = client.recv().unwrap();
        let id = IdChange::parse(&id_packet.payload).unwrap();
        assert_eq!(id.id, 0x1234_5678);

        client.search("mock").unwrap();
        let result_packet = client.recv().unwrap();
        let results = SearchResultItem::parse_all(&result_packet.payload).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name(), Some("mock.bin"));
        assert_eq!(results[0].size(), Some(1234));

        server.join().unwrap();
    }

    #[test]
    fn get_server_list_against_mock_server() {
        use crate::server::{parse_server_list, ServerListEntry};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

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
        });

        let mut client = ServerConnection::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        client.get_server_list().unwrap();

        let packet = client.recv().unwrap();
        assert_eq!(packet.command, ServerCommand::ServerList as u8);
        let servers = parse_server_list(&packet.payload).unwrap();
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

        server.join().unwrap();
    }

    #[test]
    fn download_one_block_from_mock_peer() {
        let hash = [0x5A; 16];
        let data = vec![0x7Bu8; 4096];

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::FileRequest as u8);
            let request = FileRequest::parse(&request.payload).unwrap();
            assert_eq!(request.file_hash, hash);

            // The peer has the whole (single-chunk) file.
            let status = FileStatus {
                file_hash: Some(hash),
                chunks: vec![true],
            };
            status
                .to_packet(ClientCommand::FileState as u8)
                .write(&mut stream)
                .unwrap();

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::RequestParts as u8);
            let request = BlockRequest::parse(&request.payload).unwrap();
            assert_eq!(request.blocks, vec![(0, 4096)]);

            let part = SendingPart {
                file_hash: hash,
                start: 0,
                end: 4096,
                data: peer_data,
            };
            part.to_packet().write(&mut stream).unwrap();
        });

        let mut client = PeerConnection::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();

        client
            .send(
                &FileRequest {
                    file_hash: hash,
                    chunk_status: Some(vec![false]),
                }
                .to_packet(),
            )
            .unwrap();

        let status_packet = client.recv().unwrap();
        let status = FileStatus::parse(&status_packet.payload, true).unwrap();
        assert_eq!(status.chunks, vec![true]);

        client
            .send(
                &BlockRequest {
                    file_hash: hash,
                    blocks: vec![(0, 4096)],
                }
                .to_packet(),
            )
            .unwrap();

        let part_packet = client.recv().unwrap();
        assert_eq!(part_packet.command, ClientCommand::SendingPart as u8);
        let part = SendingPart::parse(&part_packet.payload).unwrap();
        assert_eq!(part.data, data);

        let path = std::env::temp_dir().join(format!(
            "lphant-transfer-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = PartFileStore::open(&path).unwrap();
        store.write_at(part.start as u64, &part.data).unwrap();
        assert_eq!(store.len(), 4096);

        let mut download = Download::new(hash, 4096, Vec::new());
        download.receive(part.start as u64, part.end as u64);
        assert!(download.is_complete());
        assert_eq!(download.progress_bytes(), 4096);

        std::fs::remove_file(&path).ok();
        peer.join().unwrap();
    }

    struct NoAddresses;

    impl ToSocketAddrs for NoAddresses {
        type Iter = std::iter::Empty<SocketAddr>;

        fn to_socket_addrs(&self) -> io::Result<Self::Iter> {
            Ok(std::iter::empty())
        }
    }

    #[test]
    fn connect_timeout_reaches_local_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let _ = listener.accept().unwrap();
        });
        let connection = Connection::connect_timeout(addr, Duration::from_secs(1)).unwrap();
        drop(connection);
        server.join().unwrap();
    }

    #[test]
    fn connect_rejects_empty_and_closed_targets() {
        let error = Connection::connect_timeout(NoAddresses, Duration::from_secs(1))
            .err()
            .expect("empty address list must fail");
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let error = Connection::connect_timeout(addr, Duration::from_secs(1))
            .err()
            .expect("closed port must fail");
        assert!(error.to_string().contains(&addr.to_string()));
    }

    #[test]
    fn connect_timeout_bounds_unreachable_target() {
        let addr: SocketAddr = "192.0.2.1:9".parse().unwrap();
        let started = Instant::now();
        let error = Connection::connect_timeout(addr, Duration::from_millis(50))
            .err()
            .expect("unreachable target must fail");
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(error.to_string().contains("192.0.2.1:9"));
    }

    #[test]
    fn request_sources_parses_matching_found_sources() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let hash = [0xAB; 16];

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ServerCommand::GetSources as u8);
            assert_eq!(request.payload, hash);

            // Ignore an unrelated packet before the actual reply.
            Packet::new(ServerCommand::ServerMessage as u8, vec![0, 0])
                .write(&mut stream)
                .unwrap();
            let mut payload = hash.to_vec();
            payload.push(1);
            payload.extend_from_slice(&u32::from_le_bytes([127, 0, 0, 9]).to_le_bytes());
            payload.extend_from_slice(&5000u16.to_le_bytes());
            Packet::new(ServerCommand::FoundSources as u8, payload)
                .write(&mut stream)
                .unwrap();
        });

        let mut connection = Connection::connect(addr).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let sources = connection
            .request_sources(&hash, Duration::from_secs(2))
            .unwrap();
        assert_eq!(
            sources,
            vec![Source {
                ip: u32::from_le_bytes([127, 0, 0, 9]),
                port: 5000,
            }]
        );
        server.join().unwrap();
    }

    #[test]
    fn peer_connection_applies_shared_rate_limiters() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = vec![0x5A; 600];
        let expected = payload.clone();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.payload, expected);
            Packet::new(ClientCommand::SendingPart as u8, payload)
                .write(&mut stream)
                .unwrap();
        });

        let upload = Arc::new(TokenBucket::new(None));
        let download = Arc::new(TokenBucket::new(None));
        let mut connection = Connection::connect(addr).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        connection.set_rate_limiters(Some(Arc::clone(&download)), Some(Arc::clone(&upload)));
        connection
            .send(&Packet::new(
                ClientCommand::RequestParts as u8,
                vec![0x5A; 600],
            ))
            .unwrap();
        let reply = connection.recv().unwrap();
        assert_eq!(reply.payload.len(), 600);
        assert_eq!(upload.consumed_bytes(), 605);
        assert_eq!(download.consumed_bytes(), 605);
        server.join().unwrap();
    }
}
