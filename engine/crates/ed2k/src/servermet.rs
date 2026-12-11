//! `server.met` parsing.
//!
//! Layout: `magic:u8`, `count:u32`, then per server `ip:u32`, `port:u16`,
//! `tag_count:u32`, tags. Ported from Lphant 1.09 `CServersList.Load` and
//! `CServer.Load`.

use std::io::{self, Cursor, Write};

use crate::server::ServerListEntry;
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

/// Serializes `servers` in `server.met` format: `magic:u8` (eDonkey,
/// 0xE0), `count:u32`, then per server `ip:u32`, `port:u16`,
/// `tag_count:u32`, tags. This is the inverse of [`parse_server_met`].
pub fn write_server_met<W: Write>(servers: &[ServerMetEntry], writer: &mut W) -> io::Result<()> {
    writer.write_all(&[SERVER_MET_EDONKEY])?;
    writer.write_all(&(servers.len() as u32).to_le_bytes())?;
    for server in servers {
        writer.write_all(&server.ip.to_le_bytes())?;
        writer.write_all(&server.port.to_le_bytes())?;
        writer.write_all(&(server.tags.len() as u32).to_le_bytes())?;
        for tag in &server.tags {
            tag.write(writer)?;
        }
    }
    Ok(())
}

/// Serializes `servers` to `server.met` bytes (see [`write_server_met`]).
pub fn serialize_server_met(servers: &[ServerMetEntry]) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_server_met(servers, &mut bytes).expect("in-memory write");
    bytes
}

/// Merges a server-reported list into `existing`, deduplicating by
/// `ip:port` (also within `incoming` itself). Existing entries keep
/// their tags; new entries start with no tags. Returns how many servers
/// were added.
pub fn merge_server_list(
    existing: &mut Vec<ServerMetEntry>,
    incoming: &[ServerListEntry],
) -> usize {
    let mut added = 0;
    for entry in incoming {
        if existing
            .iter()
            .any(|server| server.ip == entry.ip && server.port == entry.port)
        {
            continue;
        }
        existing.push(ServerMetEntry {
            ip: entry.ip,
            port: entry.port,
            tags: Vec::new(),
        });
        added += 1;
    }
    added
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

    fn entry(ip: [u8; 4], port: u16, name: Option<&str>) -> ServerMetEntry {
        ServerMetEntry {
            ip: u32::from_le_bytes(ip),
            port,
            tags: name
                .map(|name| Tag::new(TagId::Id(1), TagValue::String(name.to_string())))
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn serialize_round_trips_through_parse() {
        let servers = vec![
            entry([10, 0, 0, 1], 4661, Some("Razorback 2.0")),
            entry([10, 0, 0, 2], 4662, None),
        ];
        let bytes = serialize_server_met(&servers);
        assert_eq!(bytes[0], SERVER_MET_EDONKEY);
        assert_eq!(parse_server_met(&bytes).unwrap(), servers);

        assert_eq!(
            parse_server_met(&serialize_server_met(&[])).unwrap(),
            vec![]
        );
    }

    #[test]
    fn merge_deduplicates_by_ip_port() {
        use crate::server::ServerListEntry;

        let mut servers = vec![entry([10, 0, 0, 1], 4661, Some("existing"))];
        let incoming = vec![
            // Already present: keeps its tags.
            ServerListEntry {
                ip: u32::from_le_bytes([10, 0, 0, 1]),
                port: 4661,
            },
            ServerListEntry {
                ip: u32::from_le_bytes([10, 0, 0, 2]),
                port: 4662,
            },
            // Duplicate within the incoming list.
            ServerListEntry {
                ip: u32::from_le_bytes([10, 0, 0, 2]),
                port: 4662,
            },
            // Same ip, different port: a distinct server.
            ServerListEntry {
                ip: u32::from_le_bytes([10, 0, 0, 1]),
                port: 4663,
            },
        ];

        assert_eq!(merge_server_list(&mut servers, &incoming), 2);
        assert_eq!(servers.len(), 3);
        assert_eq!(servers[0].name(), Some("existing"));
        assert_eq!(merge_server_list(&mut servers, &incoming), 0);
        assert_eq!(servers.len(), 3);
    }
}
