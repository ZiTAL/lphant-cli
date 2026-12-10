//! Real UDP transport for the file reask exchange.
//!
//! The UDP mirror of [`crate::connection`] (TCP) / [`crate::downloader`]:
//! [`reask_file`] sends one [`FileReask`] (`0xC5 0x90`) datagram to a peer
//! and waits for its [`FileReaskResponse`] (`ReaskAck` / `QueueFull` /
//! `FileNotFound`), replying to the Lphant 1.01 `CUDPListener` flow.
//! Read/write timeouts stay with the caller via the socket itself
//! (`UdpSocket::set_read_timeout`), as with `Connection`.

use std::io;
use std::net::{SocketAddr, UdpSocket};

use crate::client::{FileReask, FileReaskResponse};

/// Datagram buffer for a single reask exchange. Reask packets are tiny
/// (2-byte header + hash + bitfield + queue rank); 5000 matches the
/// `m_UDPReceivePacket` size of the 1.01 `CUDPListener`.
const BUFFER_SIZE: usize = 5000;

/// Sends `reask` as a single datagram to `target`. Returns the number of
/// bytes sent.
pub fn send_file_reask(
    socket: &UdpSocket,
    target: SocketAddr,
    reask: &FileReask,
) -> io::Result<usize> {
    socket.send_to(&reask.to_udp_bytes(), target)
}

/// Receives the next datagram on `socket` and parses it as a
/// [`FileReaskResponse`], returning it together with the sender address.
pub fn recv_file_reask_response(socket: &UdpSocket) -> io::Result<(FileReaskResponse, SocketAddr)> {
    let mut buffer = [0u8; BUFFER_SIZE];
    let (received, sender) = socket.recv_from(&mut buffer)?;
    Ok((FileReaskResponse::parse_udp(&buffer[..received])?, sender))
}

/// Sends `reask` to `target` and waits for that peer's answer.
///
/// Datagrams from any other sender are ignored while waiting (the socket
/// read timeout bounds the wait); a malformed datagram *from `target`*
/// is returned as an error instead of being silently dropped.
pub fn reask_file(
    socket: &UdpSocket,
    target: SocketAddr,
    reask: &FileReask,
) -> io::Result<FileReaskResponse> {
    send_file_reask(socket, target, reask)?;
    loop {
        let (response, sender) = recv_file_reask_response(socket)?;
        if sender == target {
            return Ok(response);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::ReaskAck;
    use std::thread;
    use std::time::Duration;

    /// Spawns a mock peer: checks the incoming reask datagram and replies
    /// with `response`. Returns the peer's address.
    fn mock_peer(
        reask: FileReask,
        response: FileReaskResponse,
    ) -> (SocketAddr, thread::JoinHandle<()>) {
        let peer_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        peer_socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let address = peer_socket.local_addr().unwrap();

        let handle = thread::spawn(move || {
            let mut buffer = [0u8; BUFFER_SIZE];
            let (received, sender) = peer_socket.recv_from(&mut buffer).unwrap();
            let bytes = &buffer[..received];
            assert_eq!(bytes, reask.to_udp_bytes().as_slice());
            assert_eq!(FileReask::parse_udp(bytes).unwrap(), reask);
            peer_socket
                .send_to(&response.to_udp_bytes(), sender)
                .unwrap();
        });
        (address, handle)
    }

    fn client_socket() -> UdpSocket {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        socket
    }

    #[test]
    fn reask_file_returns_ack_with_chunks_and_queue() {
        let reask = FileReask {
            file_hash: [0x11; 16],
            chunk_status: Some(vec![true, false, true]),
        };
        let ack = ReaskAck {
            queue_position: 42,
            chunk_status: Some(vec![true, true, false, true]),
        };
        let (peer, handle) = mock_peer(reask.clone(), FileReaskResponse::Ack(ack.clone()));
        let socket = client_socket();

        let response = reask_file(&socket, peer, &reask).unwrap();
        assert_eq!(response, FileReaskResponse::Ack(ack));
        handle.join().unwrap();
    }

    #[test]
    fn reask_file_returns_queue_full() {
        let reask = FileReask {
            file_hash: [0x22; 16],
            chunk_status: None,
        };
        let (peer, handle) = mock_peer(reask.clone(), FileReaskResponse::QueueFull);
        let socket = client_socket();

        let response = reask_file(&socket, peer, &reask).unwrap();
        assert_eq!(response, FileReaskResponse::QueueFull);
        handle.join().unwrap();
    }

    #[test]
    fn reask_file_returns_file_not_found() {
        let reask = FileReask {
            file_hash: [0x33; 16],
            chunk_status: Some(vec![false]),
        };
        let (peer, handle) = mock_peer(reask.clone(), FileReaskResponse::FileNotFound);
        let socket = client_socket();

        let response = reask_file(&socket, peer, &reask).unwrap();
        assert_eq!(response, FileReaskResponse::FileNotFound);
        handle.join().unwrap();
    }
}
