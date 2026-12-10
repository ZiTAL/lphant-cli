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
