//! Blocking TCP connection to an eDonkey server or peer.

use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::packet::Packet;
use crate::server::{GetSourcesRequest, LoginRequest, SearchRequest};

pub struct Connection {
    stream: TcpStream,
}

/// A connection to an eDonkey server.
pub type ServerConnection = Connection;
/// A connection to an eDonkey peer.
pub type PeerConnection = Connection;

impl Connection {
    pub fn connect(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        let _ = stream.set_nodelay(true);
        Ok(Self { stream })
    }

    pub fn from_stream(stream: TcpStream) -> Self {
        Self { stream }
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)
    }

    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_write_timeout(timeout)
    }

    pub fn send(&mut self, packet: &Packet) -> io::Result<()> {
        packet.write(&mut self.stream)
    }

    pub fn recv(&mut self) -> io::Result<Packet> {
        Packet::read(&mut self.stream)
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
}
