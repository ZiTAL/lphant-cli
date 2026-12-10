//! eDonkey client-to-client `Hello`/`HelloAnswer` (and related basics).
//!
//! Ported from Lphant 1.09 `CSendHello`/`CReceiveHello`.

use std::io::{self, Cursor, Read};

use crate::packet::Packet;
use crate::protocol::ClientCommand;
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
}

/// `FileRequest` (client command 0x58): hash + optional chunk bitfield.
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
    pub fn to_packet(&self) -> Packet {
        let mut payload = self.file_hash.to_vec();
        for index in 0..3 {
            let (start, end) = self.blocks.get(index).copied().unwrap_or((0, 0));
            payload.extend_from_slice(&start.to_le_bytes());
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
            let offset = 16 + index * 8;
            let start = u32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap());
            let end = u32::from_le_bytes(payload[offset + 4..offset + 8].try_into().unwrap());
            if end > start {
                blocks.push((start, end));
            }
        }
        Ok(Self { file_hash, blocks })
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
        let data = payload[24..].to_vec();
        if data.len() != (end - start) as usize {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SendingPart data length does not match range",
            ));
        }
        Ok(Self {
            file_hash,
            start,
            end,
            data,
        })
    }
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
        assert_eq!(info.tcp_port, hello.tcp_port);
        assert_eq!(info.udp_port(), Some(hello.udp_port));
        assert_eq!(info.name(), Some("tester (Lphant.com)"));
        assert_eq!(info.server_ip, hello.server_ip);
        assert_eq!(info.server_port, hello.server_port);
    }

    #[test]
    fn hello_round_trip() {
        round_trip(false);
    }

    #[test]
    fn hello_answer_round_trip() {
        round_trip(true);
    }
}
