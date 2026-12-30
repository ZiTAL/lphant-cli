//! eDonkey client-to-client `Hello`/`HelloAnswer` (and related basics).
//!
//! Ported from Lphant 1.09 `CSendHello`/`CReceiveHello`.

use std::io::{self, Cursor, Read};

use lphant_core::md4::md4;

use crate::packet::Packet;
use crate::protocol::{ClientCommand, ClientCommandExt, ClientCommandExtUdp, ProtocolType};
use crate::tags::{read_u16, read_u32, read_u8, Tag, TagId, TagValue};

const MAX_TAGS: usize = 1_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ClientHello {
    pub user_hash: [u8; 16],
    pub user_id: u32,
    pub tcp_port: u16,
    pub user_name: String,
    pub udp_port: u16,
    pub server_ip: u32,
    pub server_port: u16,
    pub response: bool,
}

impl ClientHello {
    pub fn to_packet(&self) -> Packet {
        let mut payload = Vec::new();
        if !self.response {
            payload.push(16); // hash size
        }
        payload.extend_from_slice(&self.user_hash);
        payload.extend_from_slice(&self.user_id.to_le_bytes());
        payload.extend_from_slice(&self.tcp_port.to_le_bytes());
        payload.extend_from_slice(&7u32.to_le_bytes());

        let mut name = self.user_name.clone();
        if !name.to_ascii_lowercase().contains("lphant") {
            name.push_str(" (Lphant.com)");
        }

        let tags = [
            Tag::new(TagId::Id(1), TagValue::String(name)),
            Tag::new(TagId::Id(17), TagValue::Uint32(60)),
            Tag::new(TagId::Id(251), TagValue::Uint32(335_815_680)),
            Tag::new(TagId::Id(249), TagValue::Uint32(self.udp_port as u32)),
            Tag::new(TagId::Id(250), TagValue::Uint32(0x1410_2112)),
            Tag::new(TagId::Id(105), TagValue::Uint32(1_095_910_196)),
            Tag::new(TagId::Id(106), TagValue::Uint32(2)),
        ];
        for tag in &tags {
            tag.write(&mut payload).expect("in-memory write");
        }

        payload.extend_from_slice(&self.server_ip.to_le_bytes());
        payload.extend_from_slice(&self.server_port.to_le_bytes());

        Packet::new(
            if self.response {
                ClientCommand::HelloAnswer as u8
            } else {
                ClientCommand::Hello as u8
            },
            payload,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HelloInfo {
    pub user_hash: [u8; 16],
    pub user_id: u32,
    pub tcp_port: u16,
    pub tags: Vec<Tag>,
    pub server_ip: u32,
    pub server_port: u16,
}

impl HelloInfo {
    pub fn parse(payload: &[u8], response: bool) -> io::Result<Self> {
        let mut cursor = Cursor::new(payload);
        if !response {
            let hash_size = read_u8(&mut cursor)? as usize;
            if hash_size != 16 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unexpected hash size {hash_size}"),
                ));
            }
        }

        let mut user_hash = [0u8; 16];
        cursor.read_exact(&mut user_hash)?;
        let user_id = read_u32(&mut cursor)?;
        let tcp_port = read_u16(&mut cursor)?;

        let tag_count = read_u32(&mut cursor)? as usize;
        if tag_count > MAX_TAGS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "too many hello tags",
            ));
        }
        let mut tags = Vec::with_capacity(tag_count);
        for _ in 0..tag_count {
            tags.push(Tag::read(&mut cursor)?);
        }

        let server_ip = read_u32(&mut cursor)?;
        let server_port = read_u16(&mut cursor)?;

        Ok(Self {
            user_hash,
            user_id,
            tcp_port,
            tags,
            server_ip,
            server_port,
        })
    }

    pub fn tag_value(&self, id: u8) -> Option<&TagValue> {
        self.tags
            .iter()
            .find(|tag| tag.id == TagId::Id(id))
            .map(|tag| &tag.value)
    }

    pub fn name(&self) -> Option<&str> {
        match self.tag_value(1)? {
            TagValue::String(name) => Some(name),
            _ => None,
        }
    }

    pub fn udp_port(&self) -> Option<u16> {
        match self.tag_value(249)? {
            TagValue::Uint32(port) => Some(*port as u16),
            _ => None,
        }
    }

    /// eMule SourceExchange version advertised in hello tag `0xFA`
    /// (`Emule_MiscOptions1`, nibble 3). Zero when absent/unsupported.
    pub fn source_exchange_version(&self) -> u32 {
        match self.tag_value(0xFA) {
            Some(TagValue::Uint32(value)) => (value >> 12) & 0xF,
            _ => 0,
        }
    }

    /// eMule comment/rating exchange version advertised in hello tag `0xFA`
    /// (`Emule_MiscOptions1`, nibble 1). Zero when absent/unsupported.
    pub fn comments_version(&self) -> u32 {
        match self.tag_value(0xFA) {
            Some(TagValue::Uint32(value)) => (value >> 4) & 0xF,
            _ => 0,
        }
    }
}

/// Maximum accepted remote comment length (bytes), matching eMule's cap.
const MAX_FILE_DESCRIPTION_BYTES: usize = 4096;

/// Builds an eMule `OP_FILEDESC` packet: rating (0..5) followed by a
/// UTF-8 string with a 32-bit byte length.
pub fn file_description_packet(rating: u8, comment: &str) -> Packet {
    let bytes = comment.as_bytes();
    let length = bytes.len().min(MAX_FILE_DESCRIPTION_BYTES);
    let mut payload = Vec::with_capacity(5 + length);
    payload.push(rating.min(5));
    payload.extend_from_slice(&(length as u32).to_le_bytes());
    payload.extend_from_slice(&bytes[..length]);
    Packet::with_protocol(
        ClientCommandExt::FileDescription as u8,
        ProtocolType::EMule,
        payload,
    )
}

/// Parses an eMule `OP_FILEDESC` payload. Strings are UTF-8 when valid and
/// otherwise decoded as Latin-1 (legacy clients without Unicode support).
pub fn parse_file_description(payload: &[u8]) -> io::Result<(u8, String)> {
    if payload.len() < 5 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file description shorter than 5 bytes",
        ));
    }
    let rating = if payload[0] <= 5 { payload[0] } else { 0 };
    let declared = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]) as usize;
    let available = &payload[5..];
    let length = declared
        .min(available.len())
        .min(MAX_FILE_DESCRIPTION_BYTES);
    let raw = &available[..length];
    let comment = match std::str::from_utf8(raw) {
        Ok(text) => text.to_string(),
        Err(_) => raw.iter().map(|byte| char::from(*byte)).collect(),
    };
    Ok((rating, comment))
}

/// `SetRequestFileID` (client command 0x4F): ask the peer to select a shared
/// file and report its `FileStatus` (0x50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetRequestFileId {
    pub file_hash: [u8; 16],
}

impl SetRequestFileId {
    pub fn to_packet(&self) -> Packet {
        Packet::new(
            ClientCommand::SetRequestFileID as u8,
            self.file_hash.to_vec(),
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() != 16 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "SetRequestFileID payload must be 16 bytes, got {}",
                    payload.len()
                ),
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(payload);
        Ok(Self { file_hash })
    }
}

/// `FileRequest` (client command 0x58): hash + optional extended request
/// metadata. Real eMule/aMule peers use `SetRequestFileID` (0x4F) for the
/// plain download status exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRequest {
    pub file_hash: [u8; 16],
    pub chunk_status: Option<Vec<bool>>,
}

impl FileRequest {
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        if let Some(chunks) = &self.chunk_status {
            payload.extend_from_slice(&encode_chunks(chunks));
        }
        Packet::new(ClientCommand::FileRequest as u8, payload)
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 16 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "FileRequest shorter than 16 bytes",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);
        let chunk_status = if payload.len() > 16 {
            Some(decode_chunks(&mut Cursor::new(&payload[16..]))?)
        } else {
            None
        };
        Ok(Self {
            file_hash,
            chunk_status,
        })
    }
}

/// `FileState`/`FileRequestAnswer` (client commands 0x50/0x59).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStatus {
    pub file_hash: Option<[u8; 16]>,
    pub chunks: Vec<bool>,
}

impl FileStatus {
    pub fn to_packet(&self, command: u8) -> Packet {
        let mut payload = Vec::new();
        if let Some(hash) = &self.file_hash {
            payload.extend_from_slice(hash);
        }
        payload.extend_from_slice(&encode_chunks(&self.chunks));
        Packet::new(command, payload)
    }

    pub fn parse(payload: &[u8], read_hash: bool) -> io::Result<Self> {
        let mut cursor = Cursor::new(payload);
        let file_hash = if read_hash {
            let mut hash = [0u8; 16];
            cursor.read_exact(&mut hash)?;
            Some(hash)
        } else {
            None
        };
        let chunks = decode_chunks(&mut cursor)?;
        Ok(Self { file_hash, chunks })
    }
}

/// `RequestParts` (client command 0x47): up to three `[start, end)` blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRequest {
    pub file_hash: [u8; 16],
    pub blocks: Vec<(u32, u32)>,
}

impl BlockRequest {
    /// Legacy `OP_REQUESTPARTS` wire layout: `hash:16`, then all three
    /// `start:u32 LE` fields, then all three `end:u32 LE` fields.
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        for index in 0..3 {
            let (start, _) = self.blocks.get(index).copied().unwrap_or((0, 0));
            payload.extend_from_slice(&start.to_le_bytes());
        }
        for index in 0..3 {
            let (_, end) = self.blocks.get(index).copied().unwrap_or((0, 0));
            payload.extend_from_slice(&end.to_le_bytes());
        }
        Packet::new(ClientCommand::RequestParts as u8, payload)
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 40 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "BlockRequest shorter than 40 bytes",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);

        let mut blocks = Vec::new();
        for index in 0..3 {
            let start_offset = 16 + index * 4;
            let end_offset = 28 + index * 4;
            let start =
                u32::from_le_bytes(payload[start_offset..start_offset + 4].try_into().unwrap());
            let end = u32::from_le_bytes(payload[end_offset..end_offset + 4].try_into().unwrap());
            if end > start {
                blocks.push((start, end));
            }
        }
        Ok(Self { file_hash, blocks })
    }
}

/// 64-bit `OP_REQUESTPARTS_I64` (eMule extended command `0xA3`):
/// `hash:16`, three `start:u64 LE`, three `end:u64 LE` (64 bytes total).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRequestI64 {
    pub file_hash: [u8; 16],
    pub blocks: Vec<(u64, u64)>,
}

impl BlockRequestI64 {
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        for index in 0..3 {
            let (start, _) = self.blocks.get(index).copied().unwrap_or((0, 0));
            payload.extend_from_slice(&start.to_le_bytes());
        }
        for index in 0..3 {
            let (_, end) = self.blocks.get(index).copied().unwrap_or((0, 0));
            payload.extend_from_slice(&end.to_le_bytes());
        }
        Packet::with_protocol(
            ClientCommandExt::RequestPartsI64 as u8,
            ProtocolType::EMule,
            payload,
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() != 64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "RequestPartsI64 payload must be 64 bytes, got {}",
                    payload.len()
                ),
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);
        let mut blocks = Vec::new();
        for index in 0..3 {
            let start_offset = 16 + index * 8;
            let end_offset = 40 + index * 8;
            let start =
                u64::from_le_bytes(payload[start_offset..start_offset + 8].try_into().unwrap());
            let end = u64::from_le_bytes(payload[end_offset..end_offset + 8].try_into().unwrap());
            if end > start {
                blocks.push((start, end));
            }
        }
        Ok(Self { file_hash, blocks })
    }
}

/// `CompressedPart` (eMule extended command 0x40): one fragment of a
/// zlib-compressed block. `start` is the original uncompressed block offset
/// and `compressed_size` is the total compressed size of the whole block;
/// concatenating every fragment's `data` yields one zlib stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedPart {
    pub file_hash: [u8; 16],
    pub start: u32,
    pub compressed_size: u32,
    pub data: Vec<u8>,
}

impl CompressedPart {
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        payload.extend_from_slice(&self.start.to_le_bytes());
        payload.extend_from_slice(&self.compressed_size.to_le_bytes());
        payload.extend_from_slice(&self.data);
        Packet::with_protocol(
            ClientCommandExt::CompressedPart as u8,
            ProtocolType::EMule,
            payload,
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 24 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "CompressedPart shorter than 24 bytes",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);
        let start = u32::from_le_bytes(payload[16..20].try_into().unwrap());
        let compressed_size = u32::from_le_bytes(payload[20..24].try_into().unwrap());
        if compressed_size == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "CompressedPart has zero compressed size",
            ));
        }
        Ok(Self {
            file_hash,
            start,
            compressed_size,
            data: payload[24..].to_vec(),
        })
    }
}

/// 64-bit compressed part (`0xA1`, eMule extended protocol):
/// `hash:16`, `start:u64`, `compressed_size:u32`, data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedPartI64 {
    pub file_hash: [u8; 16],
    pub start: u64,
    pub compressed_size: u32,
    pub data: Vec<u8>,
}

impl CompressedPartI64 {
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        payload.extend_from_slice(&self.start.to_le_bytes());
        payload.extend_from_slice(&self.compressed_size.to_le_bytes());
        payload.extend_from_slice(&self.data);
        Packet::with_protocol(
            ClientCommandExt::CompressedPartI64 as u8,
            ProtocolType::EMule,
            payload,
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 28 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "CompressedPartI64 shorter than 28 bytes",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);
        let start = u64::from_le_bytes(payload[16..24].try_into().unwrap());
        let compressed_size = u32::from_le_bytes(payload[24..28].try_into().unwrap());
        if compressed_size == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "CompressedPartI64 has zero compressed size",
            ));
        }
        Ok(Self {
            file_hash,
            start,
            compressed_size,
            data: payload[28..].to_vec(),
        })
    }
}

/// `SendingPart` (client command 0x46): hash + start + end + data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendingPart {
    pub file_hash: [u8; 16],
    pub start: u32,
    pub end: u32,
    pub data: Vec<u8>,
}

impl SendingPart {
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        payload.extend_from_slice(&self.start.to_le_bytes());
        payload.extend_from_slice(&self.end.to_le_bytes());
        payload.extend_from_slice(&self.data);
        Packet::new(ClientCommand::SendingPart as u8, payload)
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 24 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SendingPart shorter than 24 bytes",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);
        let start = u32::from_le_bytes(payload[16..20].try_into().unwrap());
        let end = u32::from_le_bytes(payload[20..24].try_into().unwrap());
        let expected = end.checked_sub(start).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "SendingPart end precedes start")
        })?;
        if payload.len() - 24 != expected as usize {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SendingPart data length does not match range",
            ));
        }
        let data = payload[24..].to_vec();
        Ok(Self {
            file_hash,
            start,
            end,
            data,
        })
    }
}

/// 64-bit `SendingPart` (`0xA2`, eMule extended protocol):
/// `hash:16`, `start:u64`, `end:u64`, data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendingPartI64 {
    pub file_hash: [u8; 16],
    pub start: u64,
    pub end: u64,
    pub data: Vec<u8>,
}

impl SendingPartI64 {
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        payload.extend_from_slice(&self.start.to_le_bytes());
        payload.extend_from_slice(&self.end.to_le_bytes());
        payload.extend_from_slice(&self.data);
        Packet::with_protocol(
            ClientCommandExt::SendingPartI64 as u8,
            ProtocolType::EMule,
            payload,
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 32 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SendingPartI64 shorter than 32 bytes",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);
        let start = u64::from_le_bytes(payload[16..24].try_into().unwrap());
        let end = u64::from_le_bytes(payload[24..32].try_into().unwrap());
        let expected = end.checked_sub(start).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "SendingPartI64 end precedes start",
            )
        })?;
        if payload.len() - 32 != expected as usize {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SendingPartI64 data length does not match range",
            ));
        }
        Ok(Self {
            file_hash,
            start,
            end,
            data: payload[32..].to_vec(),
        })
    }
}

/// `HashSetRequest` (client command 0x51).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HashSetRequest {
    pub file_hash: [u8; 16],
}

impl HashSetRequest {
    pub fn to_packet(&self) -> Packet {
        Packet::new(ClientCommand::HashSetRequest as u8, self.file_hash.to_vec())
    }
}

/// `HashSetAnswer` (client command 0x52).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashSetResponse {
    pub file_hash: [u8; 16],
    pub hashes: Vec<[u8; 16]>,
}

impl HashSetResponse {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 18 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "HashSetResponse shorter than 18 bytes",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&payload[..16]);
        let count = u16::from_le_bytes(payload[16..18].try_into().unwrap()) as usize;

        let hashes = if count == 0 {
            // Single-chunk file: the file hash is its chunk hash.
            vec![file_hash]
        } else {
            if payload.len() < 18 + count * 16 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "short hashset"));
            }
            payload[18..18 + count * 16].as_chunks::<16>().0.to_vec()
        };

        Ok(Self { file_hash, hashes })
    }

    /// The hashset must hash back to the file hash.
    pub fn verify(&self) -> bool {
        if self.hashes.len() == 1 && self.hashes[0] == self.file_hash {
            return true;
        }
        let mut joined = Vec::with_capacity(self.hashes.len() * 16);
        for hash in &self.hashes {
            joined.extend_from_slice(hash);
        }
        md4(&joined) == self.file_hash
    }
}

/// `StartUploadRequest` (client command 0x54): ask a peer to start uploading
/// the file identified by its hash.
///
/// Ported from Lphant 1.01/1.09 `CStartDownload`, which writes the 16-byte
/// file hash as the whole payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartUploadRequest {
    pub file_hash: [u8; 16],
}

impl StartUploadRequest {
    pub fn to_packet(&self) -> Packet {
        Packet::new(
            ClientCommand::StartUploadRequest as u8,
            self.file_hash.to_vec(),
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() != 16 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "StartUploadRequest payload must be 16 bytes, got {}",
                    payload.len()
                ),
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(payload);
        Ok(Self { file_hash })
    }
}

/// `AcceptUploadRequest` (client command 0x55): grant an upload slot.
///
/// Ported from Lphant 1.01/1.09 `CStartUpload`, which sends an empty payload:
/// the file is identified by the preceding `SetRequestFileID`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcceptUploadRequest;

impl AcceptUploadRequest {
    pub fn to_packet(&self) -> Packet {
        Packet::new(ClientCommand::AcceptUploadRequest as u8, Vec::new())
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if !payload.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "AcceptUploadRequest payload must be empty, got {} bytes",
                    payload.len()
                ),
            ));
        }
        Ok(Self)
    }
}

/// `CancelTransfer` (client command 0x56): abort the current transfer.
///
/// Ported from Lphant 1.01/1.09 `CCancelTransfer`, which sends an empty
/// payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancelTransfer;

impl CancelTransfer {
    pub fn to_packet(&self) -> Packet {
        Packet::new(ClientCommand::CancelTransfer as u8, Vec::new())
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if !payload.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "CancelTransfer payload must be empty, got {} bytes",
                    payload.len()
                ),
            ));
        }
        Ok(Self)
    }
}

/// UDP `ReaskFilePing` (0xC5 0x90) used to ask a peer for missing parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReask {
    pub file_hash: [u8; 16],
    pub chunk_status: Option<Vec<bool>>,
}

impl FileReask {
    pub fn to_udp_bytes(&self) -> Vec<u8> {
        let mut out = vec![
            ProtocolType::EMule as u8,
            ClientCommandExtUdp::ReaskFilePing as u8,
        ];
        out.extend_from_slice(&self.file_hash);
        if let Some(chunks) = &self.chunk_status {
            out.extend_from_slice(&encode_chunks(chunks));
        }
        out
    }

    pub fn parse_udp(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 18
            || bytes[0] != ProtocolType::EMule as u8
            || bytes[1] != ClientCommandExtUdp::ReaskFilePing as u8
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid reask packet",
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(&bytes[2..18]);
        let chunk_status = if bytes.len() > 18 {
            Some(decode_chunks(&mut Cursor::new(&bytes[18..]))?)
        } else {
            None
        };
        Ok(Self {
            file_hash,
            chunk_status,
        })
    }
}

/// UDP `ReaskAck` (0xC5 0x91): the peer's answer to a [`FileReask`].
///
/// Ported from Lphant 1.01 `CQueuePositionUDP`: an optional chunk
/// bitfield (written only for peers with UDP version > 3, the same
/// self-describing `count + bits` encoding as [`FileReask`], with no
/// file hash) followed by the caller's queue position as a little-endian
/// `u16`. A payload of exactly two bytes is the queue position alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaskAck {
    pub queue_position: u16,
    pub chunk_status: Option<Vec<bool>>,
}

impl ReaskAck {
    pub fn to_udp_bytes(&self) -> Vec<u8> {
        let mut out = vec![
            ProtocolType::EMule as u8,
            ClientCommandExtUdp::ReaskAck as u8,
        ];
        if let Some(chunks) = &self.chunk_status {
            out.extend_from_slice(&encode_chunks(chunks));
        }
        out.extend_from_slice(&self.queue_position.to_le_bytes());
        out
    }

    pub fn parse_udp(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 4
            || bytes[0] != ProtocolType::EMule as u8
            || bytes[1] != ClientCommandExtUdp::ReaskAck as u8
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid reask ack packet",
            ));
        }
        let payload = &bytes[2..];
        if payload.len() == 2 {
            return Ok(Self {
                queue_position: u16::from_le_bytes(payload.try_into().unwrap()),
                chunk_status: None,
            });
        }
        let mut cursor = Cursor::new(payload);
        let chunk_status = decode_chunks(&mut cursor)?;
        let rest = &payload[cursor.position() as usize..];
        if rest.len() != 2 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "reask ack must end with a 2-byte queue position",
            ));
        }
        Ok(Self {
            queue_position: u16::from_le_bytes(rest.try_into().unwrap()),
            chunk_status: Some(chunk_status),
        })
    }
}

/// Any UDP answer a peer can give to a [`FileReask`]: the three
/// `ClientCommandExtUDP` replies of Lphant 1.01 `CUDPListener`
/// (`ReaskAck`, `QueueFull`, `FileNotFound`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileReaskResponse {
    Ack(ReaskAck),
    QueueFull,
    FileNotFound,
}

impl FileReaskResponse {
    pub fn to_udp_bytes(&self) -> Vec<u8> {
        match self {
            Self::Ack(ack) => ack.to_udp_bytes(),
            Self::QueueFull => vec![
                ProtocolType::EMule as u8,
                ClientCommandExtUdp::QueueFull as u8,
            ],
            Self::FileNotFound => vec![
                ProtocolType::EMule as u8,
                ClientCommandExtUdp::FileNotFound as u8,
            ],
        }
    }

    pub fn parse_udp(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 2 || bytes[0] != ProtocolType::EMule as u8 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid reask response packet",
            ));
        }
        match ClientCommandExtUdp::from_u8(bytes[1]) {
            Some(ClientCommandExtUdp::ReaskAck) => Ok(Self::Ack(ReaskAck::parse_udp(bytes)?)),
            Some(ClientCommandExtUdp::QueueFull) if bytes.len() == 2 => Ok(Self::QueueFull),
            Some(ClientCommandExtUdp::FileNotFound) if bytes.len() == 2 => Ok(Self::FileNotFound),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unexpected reask response opcode {:#04x}", bytes[1]),
            )),
        }
    }
}

/// `FoundSources` (server command 0x42).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub ip: u32,
    pub port: u16,
    pub crypt_options: u8,
    pub user_hash: Option<[u8; 16]>,
}

impl Source {
    pub const fn plain(ip: u32, port: u16) -> Self {
        Self {
            ip,
            port,
            crypt_options: 0,
            user_hash: None,
        }
    }
}

/// Maximum number of sources returned in one SourceExchange response.
pub const MAX_SOURCE_EXCHANGE_SOURCES: usize = 200;

/// eMule `SourcesRequest` (extended command `0x81`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourcesRequest {
    pub file_hash: [u8; 16],
}

impl SourcesRequest {
    pub fn to_packet(&self) -> Packet {
        Packet::with_protocol(
            ClientCommandExt::SourcesRequest as u8,
            ProtocolType::EMule,
            self.file_hash.to_vec(),
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() != 16 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "SourcesRequest payload must be 16 bytes, got {}",
                    payload.len()
                ),
            ));
        }
        let mut file_hash = [0u8; 16];
        file_hash.copy_from_slice(payload);
        Ok(Self { file_hash })
    }
}

/// eMule `SourcesResult` (extended command `0x82`).
///
/// Version 1 records are 12 bytes (`ip`, `port`, server `ip`/`port`);
/// version 2 appends the peer's 16-byte `user_hash` (zero means none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcesResult {
    pub file_hash: [u8; 16],
    pub sources: Vec<Source>,
}

impl SourcesResult {
    pub fn to_packet(&self, version: u32) -> Packet {
        let version = version.max(1);
        let record_len = if version > 1 { 28 } else { 12 };
        let count = self.sources.len().min(MAX_SOURCE_EXCHANGE_SOURCES);
        let mut payload = Vec::with_capacity(18 + count * record_len);
        payload.extend_from_slice(&self.file_hash);
        payload.extend_from_slice(&(count as u16).to_le_bytes());
        for source in self.sources.iter().take(count) {
            payload.extend_from_slice(&source.ip.to_le_bytes());
            payload.extend_from_slice(&source.port.to_le_bytes());
            payload.extend_from_slice(&0u32.to_le_bytes());
            payload.extend_from_slice(&0u16.to_le_bytes());
            if version > 1 {
                payload.extend_from_slice(&source.user_hash.unwrap_or([0u8; 16]));
            }
        }
        Packet::with_protocol(
            ClientCommandExt::SourcesResult as u8,
            ProtocolType::EMule,
            payload,
        )
    }

    pub fn parse(payload: &[u8], version: u32) -> io::Result<Self> {
        let mut cursor = Cursor::new(payload);
        let mut file_hash = [0u8; 16];
        cursor
            .read_exact(&mut file_hash)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "SourcesResult too short"))?;
        let count = read_u16(&mut cursor)? as usize;
        if count > MAX_SOURCE_EXCHANGE_SOURCES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("SourcesResult count {count} exceeds maximum"),
            ));
        }
        let remaining = payload.len().saturating_sub(18);
        let record_len = if count == 0 {
            12
        } else if remaining == count * 28 {
            28
        } else if remaining == count * 12 {
            12
        } else if version > 1 {
            28
        } else {
            12
        };
        if remaining != count * record_len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SourcesResult length does not match source count",
            ));
        }
        let mut sources = Vec::with_capacity(count);
        for _ in 0..count {
            let ip = read_u32(&mut cursor)?;
            let port = read_u16(&mut cursor)?;
            let _server_ip = read_u32(&mut cursor)?;
            let _server_port = read_u16(&mut cursor)?;
            let user_hash = if record_len == 28 {
                let mut hash = [0u8; 16];
                cursor.read_exact(&mut hash)?;
                (hash != [0u8; 16]).then_some(hash)
            } else {
                None
            };
            sources.push(Source {
                ip,
                port,
                crypt_options: 0,
                user_hash,
            });
        }
        Ok(Self { file_hash, sources })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSources {
    pub file_hash: [u8; 16],
    pub sources: Vec<Source>,
}

/// `CryptHasUserHash` bit in an obfuscated source entry.
pub const CRYPT_HAS_USER_HASH: u8 = 0x80;

pub fn parse_found_sources(payload: &[u8]) -> io::Result<Vec<FileSources>> {
    parse_found_sources_inner(payload, false)
}

pub fn parse_found_sources_obfuscated(payload: &[u8]) -> io::Result<Vec<FileSources>> {
    parse_found_sources_inner(payload, true)
}

fn parse_found_sources_inner(payload: &[u8], obfuscated: bool) -> io::Result<Vec<FileSources>> {
    let mut cursor = Cursor::new(payload);
    let mut result = Vec::new();

    loop {
        if cursor.position() as usize >= payload.len() {
            break;
        }
        let mut file_hash = [0u8; 16];
        cursor.read_exact(&mut file_hash)?;
        let count = read_u8(&mut cursor)?;

        let mut sources = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let ip = read_u32(&mut cursor)?;
            let port = read_u16(&mut cursor)?;
            let (crypt_options, user_hash) = if obfuscated {
                let options = read_u8(&mut cursor)?;
                let hash = if options & CRYPT_HAS_USER_HASH != 0 {
                    let mut hash = [0u8; 16];
                    cursor.read_exact(&mut hash)?;
                    Some(hash)
                } else {
                    None
                };
                (options, hash)
            } else {
                (0, None)
            };
            sources.push(Source {
                ip,
                port,
                crypt_options,
                user_hash,
            });
        }
        result.push(FileSources { file_hash, sources });

        let position = cursor.position() as usize;
        if position + 1 < payload.len()
            && payload[position] == 0xE3
            && payload[position + 1] == 0x9B
        {
            cursor.set_position((position + 2) as u64);
        } else {
            break;
        }
    }

    Ok(result)
}

/// One bit per chunk, packed LSB-first, prefixed by the chunk count.
fn encode_chunks(chunks: &[bool]) -> Vec<u8> {
    let mut out = (chunks.len() as u16).to_le_bytes().to_vec();
    let mut current = 0u8;
    for (index, &have) in chunks.iter().enumerate() {
        if have {
            current |= 1 << (index % 8);
        }
        if index % 8 == 7 || index + 1 == chunks.len() {
            out.push(current);
            current = 0;
        }
    }
    out
}

fn decode_chunks(cursor: &mut Cursor<&[u8]>) -> io::Result<Vec<bool>> {
    let count = read_u16(cursor)? as usize;
    if count > 10_000_000 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unreasonable chunk count",
        ));
    }
    let remaining = cursor
        .get_ref()
        .len()
        .saturating_sub(cursor.position() as usize);
    let required = count.div_ceil(8);
    if remaining < required {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "truncated chunk bitfield",
        ));
    }
    let mut chunks = Vec::with_capacity(count);
    while chunks.len() < count {
        let byte = read_u8(cursor)?;
        for bit in 0..8 {
            if chunks.len() == count {
                break;
            }
            chunks.push((byte >> bit) & 1 == 1);
        }
    }
    Ok(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(response: bool) {
        let hello = ClientHello {
            user_hash: [0xAB; 16],
            user_id: 42,
            tcp_port: 4662,
            user_name: "tester".to_string(),
            udp_port: 4672,
            server_ip: 0x0102_0304,
            server_port: 4661,
            response,
        };
        let packet = hello.to_packet();
        assert_eq!(
            packet.command,
            if response {
                ClientCommand::HelloAnswer as u8
            } else {
                ClientCommand::Hello as u8
            }
        );

        let mut bytes = Vec::new();
        packet.write(&mut bytes).unwrap();
        let parsed_packet = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        let info = HelloInfo::parse(&parsed_packet.payload, response).unwrap();

        assert_eq!(info.user_hash, hello.user_hash);
        assert_eq!(info.user_id, hello.user_id);
        assert_eq!(info.source_exchange_version(), 2);
        assert_eq!(info.tcp_port, hello.tcp_port);
        assert_eq!(info.udp_port(), Some(hello.udp_port));
        assert_eq!(info.name(), Some("tester (Lphant.com)"));
        assert_eq!(info.server_ip, hello.server_ip);
        assert_eq!(info.server_port, hello.server_port);
    }

    #[test]
    fn block_request_uses_three_starts_then_three_ends() {
        let request = BlockRequest {
            file_hash: [0xAA; 16],
            blocks: vec![(0, 100), (200, 300)],
        };
        let packet = request.to_packet();
        let mut expected = vec![0xAA; 16];
        for value in [0u32, 200, 0, 100, 300, 0] {
            expected.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(packet.payload, expected);
        assert_eq!(BlockRequest::parse(&packet.payload).unwrap(), request);
    }

    #[test]
    fn hello_round_trip() {
        round_trip(false);
    }

    #[test]
    fn hello_answer_round_trip() {
        round_trip(true);
    }

    #[test]
    fn file_reask_round_trip() {
        let reask = FileReask {
            file_hash: [0x11; 16],
            chunk_status: Some(vec![true, false, true]),
        };
        let bytes = reask.to_udp_bytes();
        assert_eq!(&bytes[..2], &[0xC5, 0x90]);
        assert_eq!(FileReask::parse_udp(&bytes).unwrap(), reask);
    }

    #[test]
    fn reask_ack_round_trip_with_chunks() {
        let ack = ReaskAck {
            queue_position: 42,
            chunk_status: Some(vec![true, false, true, false, true]),
        };
        let bytes = ack.to_udp_bytes();
        // C5 91 | count=5 | bits 10101 (LSB-first) | queue 42
        assert_eq!(bytes, vec![0xC5, 0x91, 5, 0, 0b10101, 42, 0]);
        assert_eq!(ReaskAck::parse_udp(&bytes).unwrap(), ack);
    }

    #[test]
    fn reask_ack_round_trip_without_chunks() {
        let ack = ReaskAck {
            queue_position: 7,
            chunk_status: None,
        };
        let bytes = ack.to_udp_bytes();
        assert_eq!(bytes, vec![0xC5, 0x91, 7, 0]);
        assert_eq!(ReaskAck::parse_udp(&bytes).unwrap(), ack);

        // Zero chunks still round-trips as `Some(vec![])`.
        let empty = ReaskAck {
            queue_position: 1,
            chunk_status: Some(Vec::new()),
        };
        assert_eq!(ReaskAck::parse_udp(&empty.to_udp_bytes()).unwrap(), empty);

        // Truncated queue position, trailing bytes and bad header fail.
        assert!(ReaskAck::parse_udp(&[0xC5, 0x91, 7]).is_err());
        assert!(ReaskAck::parse_udp(&[0xC5, 0x91, 7, 0, 9]).is_err());
        assert!(ReaskAck::parse_udp(&[0xC5, 0x90, 7, 0]).is_err());
        assert!(ReaskAck::parse_udp(&[0xE3, 0x91, 7, 0]).is_err());
    }

    #[test]
    fn file_reask_response_dispatch() {
        let ack = FileReaskResponse::Ack(ReaskAck {
            queue_position: 3,
            chunk_status: Some(vec![true, true]),
        });
        assert_eq!(
            FileReaskResponse::parse_udp(&ack.to_udp_bytes()).unwrap(),
            ack
        );

        for response in [
            FileReaskResponse::QueueFull,
            FileReaskResponse::FileNotFound,
        ] {
            let bytes = response.to_udp_bytes();
            assert_eq!(bytes.len(), 2);
            assert_eq!(bytes[0], 0xC5);
            assert_eq!(FileReaskResponse::parse_udp(&bytes).unwrap(), response);
        }
        assert_eq!(
            FileReaskResponse::QueueFull.to_udp_bytes(),
            vec![0xC5, 0x93]
        );
        assert_eq!(
            FileReaskResponse::FileNotFound.to_udp_bytes(),
            vec![0xC5, 0x92]
        );

        // Payload on the bare opcodes, a request opcode and garbage fail.
        assert!(FileReaskResponse::parse_udp(&[0xC5, 0x93, 0]).is_err());
        assert!(FileReaskResponse::parse_udp(&[0xC5, 0x90, 0]).is_err());
        assert!(FileReaskResponse::parse_udp(&[0xC5]).is_err());
        assert!(FileReaskResponse::parse_udp(&[]).is_err());
    }

    #[test]
    fn found_sources_parse() {
        let mut payload = [0xAA; 16].to_vec();
        payload.push(2);
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&5000u16.to_le_bytes());
        payload.extend_from_slice(&0x0506_0708u32.to_le_bytes());
        payload.extend_from_slice(&5001u16.to_le_bytes());

        payload.extend_from_slice(&[0xE3, 0x9B]);
        payload.extend_from_slice(&[0xBB; 16]);
        payload.push(1);
        payload.extend_from_slice(&0x0A0B_0C0Du32.to_le_bytes());
        payload.extend_from_slice(&5002u16.to_le_bytes());

        let result = super::parse_found_sources(&payload).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].file_hash, [0xAA; 16]);
        assert_eq!(result[0].sources.len(), 2);
        assert_eq!(result[0].sources[0].port, 5000);
        assert_eq!(result[1].file_hash, [0xBB; 16]);
        assert_eq!(result[1].sources[0].port, 5002);
    }

    #[test]
    fn found_sources_obfuscated_parses_crypt_options_and_user_hash() {
        let user_hash = [0x5Au8; 16];
        let mut payload = [0xAA; 16].to_vec();
        payload.push(2);
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&5000u16.to_le_bytes());
        payload.push(super::CRYPT_HAS_USER_HASH | 0x01);
        payload.extend_from_slice(&user_hash);
        payload.extend_from_slice(&0x0506_0708u32.to_le_bytes());
        payload.extend_from_slice(&5001u16.to_le_bytes());
        payload.push(0x01);

        let entries = super::parse_found_sources_obfuscated(&payload).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].sources.len(), 2);
        let first = entries[0].sources[0];
        assert_eq!(first.port, 5000);
        assert_eq!(first.crypt_options, super::CRYPT_HAS_USER_HASH | 0x01);
        assert_eq!(first.user_hash, Some(user_hash));
        let second = entries[0].sources[1];
        assert_eq!(second.port, 5001);
        assert_eq!(second.crypt_options, 0x01);
        assert_eq!(second.user_hash, None);
    }

    #[test]
    fn start_upload_request_round_trip() {
        let request = StartUploadRequest {
            file_hash: [0x42; 16],
        };
        let packet = request.to_packet();
        assert_eq!(packet.command, ClientCommand::StartUploadRequest as u8);
        assert_eq!(packet.command, 0x54);
        assert_eq!(packet.payload, request.file_hash);

        let mut bytes = Vec::new();
        packet.write(&mut bytes).unwrap();
        // E3 | length = 1 (command) + 16 (hash) = 17 | command 54 | hash
        let mut expected = vec![0xE3, 17, 0, 0, 0, 0x54];
        expected.extend_from_slice(&[0x42; 16]);
        assert_eq!(bytes, expected);

        let parsed = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(parsed.command, 0x54);
        assert_eq!(StartUploadRequest::parse(&parsed.payload).unwrap(), request);

        assert!(StartUploadRequest::parse(&[]).is_err());
        assert!(StartUploadRequest::parse(&[0x42; 15]).is_err());
        assert!(StartUploadRequest::parse(&[0x42; 17]).is_err());
    }

    #[test]
    fn accept_upload_request_round_trip() {
        let packet = AcceptUploadRequest.to_packet();
        assert_eq!(packet.command, ClientCommand::AcceptUploadRequest as u8);
        assert_eq!(packet.command, 0x55);
        assert!(packet.payload.is_empty());

        let mut bytes = Vec::new();
        packet.write(&mut bytes).unwrap();
        // E3 | length = 1 (command only) | command 55 | no payload
        assert_eq!(bytes, vec![0xE3, 1, 0, 0, 0, 0x55]);

        let parsed = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(parsed.command, 0x55);
        assert_eq!(
            AcceptUploadRequest::parse(&parsed.payload).unwrap(),
            AcceptUploadRequest
        );

        assert!(AcceptUploadRequest::parse(&[0x42]).is_err());
    }

    #[test]
    fn cancel_transfer_round_trip() {
        let packet = CancelTransfer.to_packet();
        assert_eq!(packet.command, ClientCommand::CancelTransfer as u8);
        assert_eq!(packet.command, 0x56);
        assert!(packet.payload.is_empty());

        let mut bytes = Vec::new();
        packet.write(&mut bytes).unwrap();
        // E3 | length = 1 (command only) | command 56 | no payload
        assert_eq!(bytes, vec![0xE3, 1, 0, 0, 0, 0x56]);

        let parsed = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(parsed.command, 0x56);
        assert_eq!(
            CancelTransfer::parse(&parsed.payload).unwrap(),
            CancelTransfer
        );

        assert!(CancelTransfer::parse(&[0x42; 16]).is_err());
    }

    #[test]
    fn source_exchange_request_and_result_round_trip() {
        let hash = [0xAB; 16];
        let request = SourcesRequest { file_hash: hash };
        let packet = request.to_packet();
        assert_eq!(packet.protocol, ProtocolType::EMule);
        assert_eq!(packet.command, 0x81);
        assert_eq!(packet.payload, hash);
        let mut bytes = Vec::new();
        packet.write(&mut bytes).unwrap();
        let parsed = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(SourcesRequest::parse(&parsed.payload).unwrap(), request);
        assert!(SourcesRequest::parse(&[0xAB; 15]).is_err());

        let sources = vec![
            Source {
                ip: u32::from_le_bytes([10, 0, 0, 1]),
                port: 5000,
                crypt_options: 0,
                user_hash: Some([0x11; 16]),
            },
            Source::plain(u32::from_le_bytes([10, 0, 0, 2]), 5001),
        ];
        let result = SourcesResult {
            file_hash: hash,
            sources: sources.clone(),
        };
        for version in [1, 2] {
            let packet = result.to_packet(version);
            assert_eq!(packet.protocol, ProtocolType::EMule);
            assert_eq!(packet.command, 0x82);
            let parsed = SourcesResult::parse(&packet.payload, version).unwrap();
            assert_eq!(parsed.file_hash, hash);
            assert_eq!(parsed.sources.len(), 2);
            assert_eq!(parsed.sources[0].ip, sources[0].ip);
            assert_eq!(parsed.sources[0].port, 5000);
            if version > 1 {
                assert_eq!(parsed.sources[0].user_hash, Some([0x11; 16]));
            } else {
                assert_eq!(parsed.sources[0].user_hash, None);
            }
            assert_eq!(parsed.sources[1].user_hash, None);
        }

        // Invalid counts and truncated records are rejected.
        let mut malformed = hash.to_vec();
        malformed.extend_from_slice(&(MAX_SOURCE_EXCHANGE_SOURCES as u16 + 1).to_le_bytes());
        assert!(SourcesResult::parse(&malformed, 2).is_err());
        let mut truncated = result.to_packet(2).payload;
        truncated.pop();
        assert!(SourcesResult::parse(&truncated, 2).is_err());
    }

    #[test]
    fn large_file_part_packets_round_trip() {
        let hash = [0xCD; 16];
        let start = u32::MAX as u64 + 123;
        let end = start + 4;
        let request = BlockRequestI64 {
            file_hash: hash,
            blocks: vec![(start, end)],
        };
        let packet = request.to_packet();
        assert_eq!(packet.protocol, ProtocolType::EMule);
        assert_eq!(packet.command, 0xA3);
        let parsed = BlockRequestI64::parse(&packet.payload).unwrap();
        assert_eq!(parsed, request);
        assert!(BlockRequestI64::parse(&packet.payload[..63]).is_err());

        let sending = SendingPartI64 {
            file_hash: hash,
            start,
            end,
            data: vec![1, 2, 3, 4],
        };
        let packet = sending.to_packet();
        assert_eq!(packet.protocol, ProtocolType::EMule);
        assert_eq!(packet.command, 0xA2);
        assert_eq!(SendingPartI64::parse(&packet.payload).unwrap(), sending);

        let compressed = CompressedPartI64 {
            file_hash: hash,
            start,
            compressed_size: 4,
            data: vec![0x78, 0x9C, 0x01, 0x02],
        };
        let packet = compressed.to_packet();
        assert_eq!(packet.protocol, ProtocolType::EMule);
        assert_eq!(packet.command, 0xA1);
        assert_eq!(
            CompressedPartI64::parse(&packet.payload).unwrap(),
            compressed
        );

        let mut malformed = packet.payload.clone();
        malformed.truncate(27);
        assert!(CompressedPartI64::parse(&malformed).is_err());
    }

    #[test]
    fn sending_part_rejects_reversed_range() {
        let mut payload = vec![0xAA; 16];
        payload.extend_from_slice(&100u32.to_le_bytes());
        payload.extend_from_slice(&50u32.to_le_bytes());
        let error = SendingPart::parse(&payload).unwrap_err();
        assert!(error.to_string().contains("end precedes start"), "{error}");
    }

    #[test]
    fn truncated_chunk_bitfield_is_rejected_before_allocation() {
        let mut payload = vec![0xAA; 16];
        payload.extend_from_slice(&65_535u16.to_le_bytes());
        let error = FileStatus::parse(&payload, true).unwrap_err();
        assert!(error.to_string().contains("chunk bitfield"), "{error}");
    }

    #[test]
    fn random_and_truncated_client_payloads_never_panic() {
        let mut state = 0xDEAD_BEEFu32;
        for length in 0..80u32 {
            for _ in 0..8 {
                let mut bytes = Vec::with_capacity(length as usize);
                for _ in 0..length {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    bytes.push(state as u8);
                }
                let _ = HelloInfo::parse(&bytes, false);
                let _ = HelloInfo::parse(&bytes, true);
                let _ = FileRequest::parse(&bytes);
                let _ = FileStatus::parse(&bytes, true);
                let _ = BlockRequest::parse(&bytes);
                let _ = SendingPart::parse(&bytes);
                let _ = CompressedPart::parse(&bytes);
                let _ = HashSetResponse::parse(&bytes);
                let _ = StartUploadRequest::parse(&bytes);
                let _ = ReaskAck::parse_udp(&bytes);
                let _ = SourcesRequest::parse(&bytes);
                let _ = SourcesResult::parse(&bytes, 1);
                let _ = SourcesResult::parse(&bytes, 2);
            }
        }
    }
    #[test]
    fn file_description_round_trips_and_hello_advertises_comments() {
        let packet = file_description_packet(4, "hola ñandú");
        assert_eq!(packet.protocol, ProtocolType::EMule);
        assert_eq!(packet.command, ClientCommandExt::FileDescription as u8);
        assert_eq!(
            parse_file_description(&packet.payload).unwrap(),
            (4, "hola ñandú".to_string())
        );
        // Legacy Latin-1 payload without UTF-8 sequences.
        let mut latin = vec![3];
        latin.extend_from_slice(&2u32.to_le_bytes());
        latin.extend_from_slice(&[0xF1, b'!']);
        assert_eq!(
            parse_file_description(&latin).unwrap(),
            (3, "ñ!".to_string())
        );
        assert!(parse_file_description(&[1, 2]).is_err());

        let hello = ClientHello {
            user_hash: [1; 16],
            user_id: 7,
            tcp_port: 4662,
            user_name: "tester".into(),
            udp_port: 4672,
            server_ip: 0,
            server_port: 0,
            response: false,
        };
        let info = HelloInfo::parse(&hello.to_packet().payload, false).unwrap();
        assert_eq!(info.comments_version(), 1);
        assert_eq!(info.source_exchange_version(), 2);
    }
}
