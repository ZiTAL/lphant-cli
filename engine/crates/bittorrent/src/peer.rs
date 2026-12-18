//! BitTorrent peer wire protocol (BEP 3): the 68-byte handshake and the
//! length-prefixed messages (`choke`, `unchoke`, `interested`, `have`,
//! `bitfield`, `request`, `piece`, `cancel`, `port`, keep-alive), plus
//! the sequential block download built on top of them.
//!
//! A download is one block at a time: send `interested`, wait for
//! `unchoke`, then `request`/`piece` until the piece manager reports
//! the piece complete (SHA-1 verified).

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use crate::piece::{PieceError, PieceManager};

pub const PROTOCOL: &[u8; 19] = b"BitTorrent protocol";
pub const HANDSHAKE_LEN: usize = 68;
/// Upper bound accepted for one framed message (piece blocks are 16 KiB
/// by convention; this leaves room for large bitfields).
pub const MAX_MESSAGE_LEN: u32 = 2 * 1024 * 1024;
/// Default block size requested from a peer.
pub const DEFAULT_BLOCK_SIZE: u32 = 16 * 1024;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handshake {
    pub reserved: [u8; 8],
    pub info_hash: [u8; 20],
    pub peer_id: [u8; 20],
}

impl Handshake {
    pub fn new(info_hash: [u8; 20], peer_id: [u8; 20]) -> Self {
        Self {
            reserved: [0u8; 8],
            info_hash,
            peer_id,
        }
    }

    pub fn encode(&self) -> [u8; HANDSHAKE_LEN] {
        let mut out = [0u8; HANDSHAKE_LEN];
        out[0] = PROTOCOL.len() as u8;
        out[1..20].copy_from_slice(PROTOCOL);
        out[20..28].copy_from_slice(&self.reserved);
        out[28..48].copy_from_slice(&self.info_hash);
        out[48..68].copy_from_slice(&self.peer_id);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, PeerError> {
        if bytes.len() != HANDSHAKE_LEN {
            return Err(PeerError::InvalidHandshake("handshake length"));
        }
        if bytes[0] as usize != PROTOCOL.len() || &bytes[1..20] != PROTOCOL.as_slice() {
            return Err(PeerError::InvalidHandshake("protocol string"));
        }
        let mut reserved = [0u8; 8];
        reserved.copy_from_slice(&bytes[20..28]);
        let mut info_hash = [0u8; 20];
        info_hash.copy_from_slice(&bytes[28..48]);
        let mut peer_id = [0u8; 20];
        peer_id.copy_from_slice(&bytes[48..68]);
        Ok(Self {
            reserved,
            info_hash,
            peer_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    KeepAlive,
    Choke,
    Unchoke,
    Interested,
    NotInterested,
    Have(u32),
    Bitfield(Vec<u8>),
    Request {
        index: u32,
        begin: u32,
        length: u32,
    },
    Piece {
        index: u32,
        begin: u32,
        data: Vec<u8>,
    },
    Cancel {
        index: u32,
        begin: u32,
        length: u32,
    },
    Port(u16),
}

const ID_CHOKE: u8 = 0;
const ID_UNCHOKE: u8 = 1;
const ID_INTERESTED: u8 = 2;
const ID_NOT_INTERESTED: u8 = 3;
const ID_HAVE: u8 = 4;
const ID_BITFIELD: u8 = 5;
const ID_REQUEST: u8 = 6;
const ID_PIECE: u8 = 7;
const ID_CANCEL: u8 = 8;
const ID_PORT: u8 = 9;

impl Message {
    /// Full wire frame: 4-byte big-endian length prefix (0 for keep-alive).
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::new();
        match self {
            Self::KeepAlive => {}
            Self::Choke => body.push(ID_CHOKE),
            Self::Unchoke => body.push(ID_UNCHOKE),
            Self::Interested => body.push(ID_INTERESTED),
            Self::NotInterested => body.push(ID_NOT_INTERESTED),
            Self::Have(index) => {
                body.push(ID_HAVE);
                body.extend_from_slice(&index.to_be_bytes());
            }
            Self::Bitfield(bits) => {
                body.push(ID_BITFIELD);
                body.extend_from_slice(bits);
            }
            Self::Request {
                index,
                begin,
                length,
            } => {
                body.push(ID_REQUEST);
                body.extend_from_slice(&index.to_be_bytes());
                body.extend_from_slice(&begin.to_be_bytes());
                body.extend_from_slice(&length.to_be_bytes());
            }
            Self::Piece { index, begin, data } => {
                body.push(ID_PIECE);
                body.extend_from_slice(&index.to_be_bytes());
                body.extend_from_slice(&begin.to_be_bytes());
                body.extend_from_slice(data);
            }
            Self::Cancel {
                index,
                begin,
                length,
            } => {
                body.push(ID_CANCEL);
                body.extend_from_slice(&index.to_be_bytes());
                body.extend_from_slice(&begin.to_be_bytes());
                body.extend_from_slice(&length.to_be_bytes());
            }
            Self::Port(port) => {
                body.push(ID_PORT);
                body.extend_from_slice(&port.to_be_bytes());
            }
        }
        let mut out = Vec::with_capacity(4 + body.len());
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&body);
        out
    }

    /// Decodes the body of one frame (everything after the length prefix).
    pub fn decode(body: &[u8]) -> Result<Self, PeerError> {
        if body.is_empty() {
            return Ok(Self::KeepAlive);
        }
        let id = body[0];
        let rest = &body[1..];
        let triple = |rest: &[u8]| -> Result<(u32, u32, u32), PeerError> {
            if rest.len() != 12 {
                return Err(PeerError::InvalidMessageLength);
            }
            let read =
                |offset: usize| u32::from_be_bytes(rest[offset..offset + 4].try_into().unwrap());
            Ok((read(0), read(4), read(8)))
        };
        match id {
            ID_CHOKE if rest.is_empty() => Ok(Self::Choke),
            ID_UNCHOKE if rest.is_empty() => Ok(Self::Unchoke),
            ID_INTERESTED if rest.is_empty() => Ok(Self::Interested),
            ID_NOT_INTERESTED if rest.is_empty() => Ok(Self::NotInterested),
            ID_HAVE => {
                if rest.len() != 4 {
                    return Err(PeerError::InvalidMessageLength);
                }
                Ok(Self::Have(u32::from_be_bytes(rest.try_into().unwrap())))
            }
            ID_BITFIELD => Ok(Self::Bitfield(rest.to_vec())),
            ID_REQUEST => {
                let (index, begin, length) = triple(rest)?;
                Ok(Self::Request {
                    index,
                    begin,
                    length,
                })
            }
            ID_PIECE => {
                if rest.len() < 8 {
                    return Err(PeerError::InvalidMessageLength);
                }
                let index = u32::from_be_bytes(rest[0..4].try_into().unwrap());
                let begin = u32::from_be_bytes(rest[4..8].try_into().unwrap());
                Ok(Self::Piece {
                    index,
                    begin,
                    data: rest[8..].to_vec(),
                })
            }
            ID_CANCEL => {
                let (index, begin, length) = triple(rest)?;
                Ok(Self::Cancel {
                    index,
                    begin,
                    length,
                })
            }
            ID_PORT => {
                if rest.len() != 2 {
                    return Err(PeerError::InvalidMessageLength);
                }
                Ok(Self::Port(u16::from_be_bytes(rest.try_into().unwrap())))
            }
            ID_CHOKE | ID_UNCHOKE | ID_INTERESTED | ID_NOT_INTERESTED => {
                Err(PeerError::InvalidMessageLength)
            }
            other => Err(PeerError::UnknownMessageId(other)),
        }
    }
}

#[derive(Debug)]
pub enum PeerError {
    Io(io::Error),
    InvalidHandshake(&'static str),
    InfoHashMismatch,
    InvalidMessageLength,
    MessageTooLarge(u32),
    UnknownMessageId(u8),
    UnexpectedMessage(&'static str),
    Choked,
    InvalidBlockSize,
    Piece(PieceError),
}

impl fmt::Display for PeerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "peer io error: {error}"),
            Self::InvalidHandshake(field) => write!(f, "invalid handshake: {field}"),
            Self::InfoHashMismatch => write!(f, "peer handshake info_hash mismatch"),
            Self::InvalidMessageLength => write!(f, "invalid peer message length"),
            Self::MessageTooLarge(len) => write!(f, "peer message too large: {len} bytes"),
            Self::UnknownMessageId(id) => write!(f, "unknown peer message id: {id}"),
            Self::UnexpectedMessage(what) => write!(f, "unexpected peer message: {what}"),
            Self::Choked => write!(f, "peer choked the download"),
            Self::InvalidBlockSize => write!(f, "invalid block size"),
            Self::Piece(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for PeerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Piece(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for PeerError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<PieceError> for PeerError {
    fn from(error: PieceError) -> Self {
        Self::Piece(error)
    }
}

pub fn write_handshake<W: Write>(writer: &mut W, handshake: &Handshake) -> Result<(), PeerError> {
    writer.write_all(&handshake.encode())?;
    writer.flush()?;
    Ok(())
}

pub fn read_handshake<R: Read>(reader: &mut R) -> Result<Handshake, PeerError> {
    let mut bytes = [0u8; HANDSHAKE_LEN];
    reader.read_exact(&mut bytes)?;
    Handshake::decode(&bytes)
}

/// Writes our handshake and reads the peer's, checking its `info_hash`.
pub fn exchange_handshake<S: Read + Write>(
    stream: &mut S,
    info_hash: [u8; 20],
    peer_id: [u8; 20],
) -> Result<Handshake, PeerError> {
    write_handshake(stream, &Handshake::new(info_hash, peer_id))?;
    let remote = read_handshake(stream)?;
    if remote.info_hash != info_hash {
        return Err(PeerError::InfoHashMismatch);
    }
    Ok(remote)
}

pub fn write_message<W: Write>(writer: &mut W, message: &Message) -> Result<(), PeerError> {
    writer.write_all(&message.encode())?;
    writer.flush()?;
    Ok(())
}

pub fn read_message<R: Read>(reader: &mut R) -> Result<Message, PeerError> {
    let mut prefix = [0u8; 4];
    reader.read_exact(&mut prefix)?;
    let len = u32::from_be_bytes(prefix);
    if len == 0 {
        return Ok(Message::KeepAlive);
    }
    if len > MAX_MESSAGE_LEN {
        return Err(PeerError::MessageTooLarge(len));
    }
    let mut body = vec![0u8; len as usize];
    reader.read_exact(&mut body)?;
    Message::decode(&body)
}

/// Connects to a peer, exchanges handshakes and returns the stream with
/// the peer's handshake (its `peer_id` is the interesting part).
pub fn connect(
    addr: SocketAddr,
    info_hash: [u8; 20],
    peer_id: [u8; 20],
    timeout: Duration,
) -> Result<(TcpStream, Handshake), PeerError> {
    let mut stream = TcpStream::connect_timeout(&addr, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let remote = exchange_handshake(&mut stream, info_hash, peer_id)?;
    Ok((stream, remote))
}

/// Downloads one piece block by block into `manager`, verifying its
/// SHA-1 hash. Sequential (no pipelining / rarest-first): enough for
/// the mock-peer integration and single-peer transfers.
pub fn download_piece<S: Read + Write>(
    stream: &mut S,
    manager: &mut PieceManager,
    index: u32,
    block_size: u32,
) -> Result<(), PeerError> {
    if block_size == 0 || block_size > MAX_MESSAGE_LEN {
        return Err(PeerError::InvalidBlockSize);
    }
    // Validates the index even when the piece is already complete.
    let _ = manager.piece_len(index)?;
    if manager.is_complete(index) {
        return Ok(());
    }

    write_message(stream, &Message::Interested)?;
    wait_unchoke(stream)?;

    while !manager.is_complete(index) {
        let (begin, length) =
            manager
                .next_block(index, block_size)?
                .ok_or(PeerError::UnexpectedMessage(
                    "piece not complete but no block left",
                ))?;
        write_message(
            stream,
            &Message::Request {
                index,
                begin,
                length,
            },
        )?;
        // Await this block, tolerating asynchronous keep-alives/haves.
        loop {
            match read_message(stream)? {
                Message::Piece {
                    index: got_index,
                    begin: got_begin,
                    data,
                } => {
                    if got_index != index || got_begin != begin {
                        return Err(PeerError::UnexpectedMessage("piece block mismatch"));
                    }
                    manager.insert_block(index, begin, &data)?;
                    break;
                }
                Message::Choke => return Err(PeerError::Choked),
                Message::KeepAlive | Message::Have(_) | Message::Bitfield(_) => continue,
                _ => return Err(PeerError::UnexpectedMessage("while awaiting piece block")),
            }
        }
    }
    Ok(())
}

fn wait_unchoke<S: Read>(stream: &mut S) -> Result<(), PeerError> {
    loop {
        match read_message(stream)? {
            Message::Unchoke => return Ok(()),
            Message::Choke => continue,
            Message::KeepAlive
            | Message::Have(_)
            | Message::Bitfield(_)
            | Message::Interested
            | Message::NotInterested => continue,
            _ => return Err(PeerError::UnexpectedMessage("while awaiting unchoke")),
        }
    }
}

/// Downloads every piece the manager still misses, in index order.
pub fn download_all<S: Read + Write>(
    stream: &mut S,
    manager: &mut PieceManager,
    block_size: u32,
) -> Result<usize, PeerError> {
    let mut downloaded = 0usize;
    for index in manager.missing_pieces() {
        download_piece(stream, manager, index, block_size)?;
        downloaded += 1;
    }
    Ok(downloaded)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::while_let_loop)]

    use super::*;
    use crate::sha1::sha1;
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    struct MockPeer {
        addr: SocketAddr,
        handle: JoinHandle<Vec<Message>>,
    }

    /// One-shot mock peer: validates the client handshake, sends its own,
    /// answers `interested` with a bitfield + `unchoke`, and serves
    /// `request` blocks from `data` (`piece_length` bytes per piece).
    /// Returns every message the client sent (handshake excluded).
    fn mock_peer(
        data: Vec<u8>,
        piece_length: usize,
        info_hash: [u8; 20],
        peer_id: [u8; 20],
    ) -> MockPeer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let client = read_handshake(&mut stream).unwrap();
            assert_eq!(client.info_hash, info_hash);
            assert_eq!(client.peer_id, *b"-LT0001-CLIENT000001");
            write_handshake(&mut stream, &Handshake::new(info_hash, peer_id)).unwrap();

            let piece_count = data.len().div_ceil(piece_length);
            let mut bitfield = vec![0u8; piece_count.div_ceil(8)];
            for index in 0..piece_count {
                bitfield[index / 8] |= 0x80 >> (index % 8);
            }

            let mut seen = Vec::new();
            loop {
                let message = match read_message(&mut stream) {
                    Ok(message) => message,
                    Err(_) => break, // client went away: download finished
                };
                seen.push(message.clone());
                match message {
                    Message::Interested => {
                        write_message(&mut stream, &Message::Bitfield(bitfield.clone())).unwrap();
                        write_message(&mut stream, &Message::Unchoke).unwrap();
                    }
                    Message::Request {
                        index,
                        begin,
                        length,
                    } => {
                        let start = index as usize * piece_length + begin as usize;
                        let end = start + length as usize;
                        assert!(
                            end <= data.len(),
                            "request {index}/{begin}/{length} out of data"
                        );
                        let block = data[start..end].to_vec();
                        write_message(
                            &mut stream,
                            &Message::Piece {
                                index,
                                begin,
                                data: block,
                            },
                        )
                        .unwrap();
                    }
                    Message::NotInterested => {}
                    _ => panic!("unexpected client message: {message:?}"),
                }
            }
            seen
        });
        MockPeer { addr, handle }
    }

    fn sample_data() -> Vec<u8> {
        (0..40_000u32).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn handshake_round_trip_and_rejects_bad_protocol() {
        let handshake = Handshake::new([0xAB; 20], *b"-LT0001-1234567890AB");
        let bytes = handshake.encode();
        assert_eq!(bytes.len(), HANDSHAKE_LEN);
        assert_eq!(bytes[0], 19);
        assert_eq!(&bytes[1..20], PROTOCOL.as_slice());
        assert_eq!(Handshake::decode(&bytes).unwrap(), handshake);

        let mut bad = bytes;
        bad[1] = b'X';
        assert!(matches!(
            Handshake::decode(&bad),
            Err(PeerError::InvalidHandshake("protocol string"))
        ));
        assert!(matches!(
            Handshake::decode(&bytes[..67]),
            Err(PeerError::InvalidHandshake("handshake length"))
        ));
    }

    #[test]
    fn message_round_trip() {
        let messages = vec![
            Message::KeepAlive,
            Message::Choke,
            Message::Unchoke,
            Message::Interested,
            Message::NotInterested,
            Message::Have(7),
            Message::Bitfield(vec![0xF0, 0x80]),
            Message::Request {
                index: 3,
                begin: 16_384,
                length: 16_384,
            },
            Message::Piece {
                index: 3,
                begin: 16_384,
                data: vec![1, 2, 3],
            },
            Message::Cancel {
                index: 3,
                begin: 16_384,
                length: 16_384,
            },
            Message::Port(6881),
        ];
        for message in messages {
            let frame = message.encode();
            let len = u32::from_be_bytes(frame[0..4].try_into().unwrap()) as usize;
            assert_eq!(len, frame.len() - 4);
            assert_eq!(Message::decode(&frame[4..]).unwrap(), message);
        }
        // Keep-alive is a bare zero length prefix.
        assert_eq!(Message::KeepAlive.encode(), vec![0, 0, 0, 0]);
        // Spot-check big-endian fields on the wire.
        let frame = Message::Request {
            index: 1,
            begin: 2,
            length: 3,
        }
        .encode();
        assert_eq!(
            &frame[4..],
            b"\x06\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x03"
        );
    }

    #[test]
    fn message_decode_rejects_malformed() {
        assert!(matches!(
            Message::decode(&[99]),
            Err(PeerError::UnknownMessageId(99))
        ));
        assert!(matches!(
            Message::decode(&[ID_REQUEST, 0, 0, 0, 1]),
            Err(PeerError::InvalidMessageLength)
        ));
        assert!(matches!(
            Message::decode(&[ID_PIECE, 0, 0]),
            Err(PeerError::InvalidMessageLength)
        ));
        assert!(matches!(
            Message::decode(&[ID_UNCHOKE, 9]),
            Err(PeerError::InvalidMessageLength)
        ));
        assert_eq!(Message::decode(&[]).unwrap(), Message::KeepAlive);
    }

    #[test]
    fn downloads_piece_and_verifies_sha1_against_mock_peer() {
        let piece_length = 16_384usize;
        let data = sample_data();
        let hashes: Vec<[u8; 20]> = data.chunks(piece_length).map(sha1).collect();
        let info_hash = [0x42u8; 20];
        let remote_id = *b"-LT0001-REMOTE000001";
        let mock = mock_peer(data.clone(), piece_length, info_hash, remote_id);

        let mut manager =
            PieceManager::new(piece_length as u64, data.len() as u64, hashes.clone()).unwrap();
        let (mut stream, remote) = connect(
            mock.addr,
            info_hash,
            *b"-LT0001-CLIENT000001",
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(remote.peer_id, remote_id);
        assert_eq!(remote.info_hash, info_hash);

        // First piece only, in 4 KiB blocks.
        download_piece(&mut stream, &mut manager, 0, 4_096).unwrap();
        assert!(manager.is_complete(0));
        assert!(!manager.is_complete(1));
        assert_eq!(manager.piece_data(0).unwrap(), &data[..piece_length]);
        assert_eq!(sha1(manager.piece_data(0).unwrap()), hashes[0]);

        // Rest of the torrent (last piece is short).
        assert_eq!(download_all(&mut stream, &mut manager, 16_384).unwrap(), 2);
        assert!(manager.all_complete());
        assert_eq!(manager.data(), data.as_slice());
        drop(stream);

        let seen = mock.handle.join().unwrap();
        assert_eq!(
            seen.iter()
                .filter(|message| matches!(message, Message::Interested))
                .count(),
            3,
            "one interested per downloaded piece"
        );
        let requests: Vec<Message> = seen
            .into_iter()
            .filter(|message| matches!(message, Message::Request { .. }))
            .collect();
        assert_eq!(
            requests,
            vec![
                Message::Request {
                    index: 0,
                    begin: 0,
                    length: 4_096
                },
                Message::Request {
                    index: 0,
                    begin: 4_096,
                    length: 4_096
                },
                Message::Request {
                    index: 0,
                    begin: 8_192,
                    length: 4_096
                },
                Message::Request {
                    index: 0,
                    begin: 12_288,
                    length: 4_096
                },
                Message::Request {
                    index: 1,
                    begin: 0,
                    length: 16_384
                },
                Message::Request {
                    index: 2,
                    begin: 0,
                    length: 40_000 - 32_768
                },
            ]
        );
    }

    #[test]
    fn download_piece_rejects_bad_block_size_and_index() {
        let data = sample_data();
        let hashes: Vec<[u8; 20]> = data.chunks(16_384).map(sha1).collect();
        let mut manager = PieceManager::new(16_384, data.len() as u64, hashes).unwrap();
        let mut cursor = std::io::Cursor::new(Vec::new());
        assert!(matches!(
            download_piece(&mut cursor, &mut manager, 0, 0),
            Err(PeerError::InvalidBlockSize)
        ));
        assert!(matches!(
            download_piece(&mut cursor, &mut manager, 99, 4_096),
            Err(PeerError::Piece(PieceError::PieceOutOfRange(99)))
        ));
    }

    #[test]
    fn malformed_peer_frames_are_rejected_without_panic() {
        let mut state = 0x55AA_33CCu32;
        for length in 0..128u32 {
            for _ in 0..6 {
                let mut bytes = Vec::with_capacity(length as usize);
                for _ in 0..length {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    bytes.push(state as u8);
                }
                let _ = Message::decode(&bytes);
                let _ = Handshake::decode(&bytes);
                let _ = read_message(&mut std::io::Cursor::new(&bytes));
            }
        }
        let oversized = 0u32.to_be_bytes();
        let too_big = (MAX_MESSAGE_LEN + 1).to_be_bytes();
        assert!(matches!(
            read_message(&mut std::io::Cursor::new(too_big)),
            Err(PeerError::MessageTooLarge(_))
        ));
        assert!(matches!(
            read_message(&mut std::io::Cursor::new(oversized)),
            Ok(Message::KeepAlive)
        ));
    }
}
