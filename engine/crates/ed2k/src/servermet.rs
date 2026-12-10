//! `server.met` parsing.
//!
//! Layout: `magic:u8`, `count:u32`, then per server `ip:u32`, `port:u16`,
//! `tag_count:u32`, tags. Ported from Lphant 1.09 `CServersList.Load` and
//! `CServer.Load`.

use std::io::{self, Cursor};

use crate::tags::{read_u16, read_u32, Tag, TagId, TagValue};

pub const SERVER_MET_EDONKEY: u8 = 0xE0;
pub const SERVER_MET_EMULE: u8 = 0x0E;

const MAX_SERVERS: usize = 100_000;
const MAX_TAGS: usize = 1_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ServerMetEntry {
    pub ip: u32,
    pub port: u16,
    pub tags: Vec<Tag>,
}

impl ServerMetEntry {
    pub fn tag_value(&self, id: u8) -> Option<&TagValue> {
        self.tags
            .iter()
            .find(|tag| tag.id == TagId::Id(id))
            .map(|tag| &tag.value)
    }

    pub fn named(&self, name: &str) -> Option<&TagValue> {
        self.tags
            .iter()
            .find(|tag| tag.id == TagId::Name(name.to_string()))
            .map(|tag| &tag.value)
    }

    pub fn name(&self) -> Option<&str> {
        match self.tag_value(1)? {
            TagValue::String(name) => Some(name),
            _ => None,
        }
    }

    pub fn description(&self) -> Option<&str> {
        match self.tag_value(11)? {
            TagValue::String(description) => Some(description),
            _ => None,
        }
    }

    pub fn ping(&self) -> Option<u32> {
        match self.tag_value(12)? {
            TagValue::Uint32(ping) => Some(*ping),
            _ => None,
        }
    }

    pub fn users(&self) -> Option<u32> {
        match self.named("users")? {
            TagValue::Uint32(users) => Some(*users),
            _ => None,
        }
    }

    pub fn files(&self) -> Option<u32> {
        match self.named("files")? {
            TagValue::Uint32(files) => Some(*files),
            _ => None,
        }
    }
}

pub fn parse_server_met(bytes: &[u8]) -> io::Result<Vec<ServerMetEntry>> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }

    let magic = bytes[0];
    if magic != SERVER_MET_EDONKEY && magic != SERVER_MET_EMULE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported server.met magic 0x{magic:02x}"),
        ));
    }

    let mut cursor = Cursor::new(&bytes[1..]);
    let count = read_u32(&mut cursor)? as usize;
    if count > MAX_SERVERS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "too many servers",
        ));
    }

    let mut servers = Vec::with_capacity(count);
    for _ in 0..count {
        let ip = read_u32(&mut cursor)?;
        let port = read_u16(&mut cursor)?;
        let tag_count = read_u32(&mut cursor)? as usize;
        if tag_count > MAX_TAGS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "too many server tags",
            ));
        }

        let mut tags = Vec::with_capacity(tag_count);
        for _ in 0..tag_count {
            tags.push(Tag::read(&mut cursor)?);
        }
        servers.push(ServerMetEntry { ip, port, tags });
    }

    Ok(servers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_lphant_server_met() {
        let bytes = include_bytes!("../tests/fixtures/server.met");
        let servers = parse_server_met(bytes).unwrap();

        assert_eq!(servers.len(), 118);
        assert_eq!(servers[0].port, 4661);
        assert_eq!(servers[0].name(), Some("Razorback 2.0"));
        assert!(servers.iter().any(|server| server.users().is_some()));
    }

    #[test]
    fn rejects_unknown_magic() {
        let bytes = [0x00, 0, 0, 0, 0];
        assert!(parse_server_met(&bytes).is_err());
    }
}
