//! Blocking TCP connection to an eDonkey server.

use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::packet::Packet;
use crate::server::{LoginRequest, SearchRequest};

pub struct ServerConnection {
    stream: TcpStream,
}

impl ServerConnection {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ServerCommand;
    use crate::server::{IdChange, SearchResultItem};
    use crate::tags::{Tag, TagId, TagValue};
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
}
