//! eDonkey server packets: login, ident, ID change, messages and search.
//!
//! Ported from Lphant 1.09 `CServerHello`, `CServerDescription`,
//! `CServerSearchResults` and `CServerRequestSearch`.

use std::io::{self, Cursor, Read};

use crate::packet::Packet;
use crate::protocol::{FileTag, ServerCommand};
use crate::tags::{read_u16, read_u32, Tag, TagId, TagValue};

const MAX_ITEMS: usize = 10_000;
const MAX_TEXT: usize = 65_536;

/// `LoginRequest` tag 32 (capabilities) as written by the 3.51 kernel
/// (`jx`): base flags `0x119` plus the protocol-obfuscation bits (0x200
/// client, 0x400 server) that the default 3.51 config enables.
const LOGIN_CAPABILITIES_TAG: u32 = 0x119 | 0x200 | 0x400;

/// `LoginRequest` tag 251 (eMule version) as written by the 3.51 kernel
/// (`jx`).
const LOGIN_VERSION_TAG: u32 = 336_120_832;

/// `LoginRequest` (server command 0x01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRequest {
    pub user_hash: [u8; 16],
    pub user_id: u32,
    pub tcp_port: u16,
    pub user_name: String,
}

impl LoginRequest {
    pub fn new(
        user_hash: [u8; 16],
        user_id: u32,
        tcp_port: u16,
        user_name: impl Into<String>,
    ) -> Self {
        Self {
            user_hash,
            user_id,
            tcp_port,
            user_name: user_name.into(),
        }
    }

    pub fn to_packet(&self) -> Packet {
        let mut payload = Vec::new();
        payload.extend_from_slice(&self.user_hash);
        payload.extend_from_slice(&self.user_id.to_le_bytes());
        payload.extend_from_slice(&self.tcp_port.to_le_bytes());
        payload.extend_from_slice(&5u32.to_le_bytes());

        let tags = [
            Tag::new(TagId::Id(1), TagValue::String(self.user_name.clone())),
            Tag::new(TagId::Id(17), TagValue::Uint32(60)),
            Tag::new(TagId::Id(15), TagValue::Uint32(self.tcp_port as u32)),
            Tag::new(TagId::Id(32), TagValue::Uint32(LOGIN_CAPABILITIES_TAG)),
            Tag::new(TagId::Id(251), TagValue::Uint32(LOGIN_VERSION_TAG)),
        ];
        for tag in &tags {
            tag.write(&mut payload).expect("in-memory write");
        }

        Packet::new(ServerCommand::LoginRequest as u8, payload)
    }
}

/// `IDChange` (server command 0x40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdChange {
    pub id: u32,
    pub tcp_flags: Option<u32>,
    pub main_port: Option<u16>,
}

impl IdChange {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "IDChange payload shorter than 4 bytes",
            ));
        }
        let id = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let tcp_flags =
            (payload.len() >= 8).then(|| u32::from_le_bytes(payload[4..8].try_into().unwrap()));
        let main_port = (payload.len() >= 12)
            .then(|| u32::from_le_bytes(payload[8..12].try_into().unwrap()) as u16);
        Ok(Self {
            id,
            tcp_flags,
            main_port,
        })
    }
}

/// `ServerIdent`/description (server command 0x41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerIdent {
    pub name: String,
    pub description: String,
}

impl ServerIdent {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 38 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "ServerIdent payload shorter than 38 bytes",
            ));
        }

        let mut cursor = Cursor::new(payload);
        let mut skip = [0u8; 30];
        cursor.read_exact(&mut skip)?;

        let name_len = read_u16(&mut cursor)? as usize;
        if name_len > MAX_TEXT {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "name too long"));
        }
        let mut name = vec![0u8; name_len];
        cursor.read_exact(&mut name)?;

        let mut flags = [0u8; 4];
        cursor.read_exact(&mut flags)?;

        let description_len = read_u16(&mut cursor)? as usize;
        if description_len > MAX_TEXT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "description too long",
            ));
        }
        let mut description = vec![0u8; description_len];
        cursor.read_exact(&mut description)?;

        Ok(Self {
            name: String::from_utf8_lossy(&name).into_owned(),
            description: String::from_utf8_lossy(&description).into_owned(),
        })
    }
}

/// `ServerList` (server command 0x32): `count:u8` + (`ip:u32`, `port:u16`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerListEntry {
    pub ip: u32,
    pub port: u16,
}

pub fn parse_server_list(payload: &[u8]) -> io::Result<Vec<ServerListEntry>> {
    if payload.is_empty() {
        return Ok(Vec::new());
    }

    let count = payload[0] as usize;
    let mut cursor = Cursor::new(&payload[1..]);
    let mut servers = Vec::with_capacity(count);
    for _ in 0..count {
        servers.push(ServerListEntry {
            ip: read_u32(&mut cursor)?,
            port: read_u16(&mut cursor)?,
        });
    }
    Ok(servers)
}

/// `ServerMessage` (server command 0x38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerMessage {
    pub message: String,
}

impl ServerMessage {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        let mut cursor = Cursor::new(payload);
        let count = read_u16(&mut cursor)? as usize;
        if count > MAX_TEXT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "server message too long",
            ));
        }
        let mut bytes = vec![0u8; count];
        cursor.read_exact(&mut bytes)?;
        Ok(Self {
            message: String::from_utf8_lossy(&bytes).into_owned(),
        })
    }
}

/// `GetServerList` (server command 0x14): ask the server for its server
/// list. The request has an empty payload; the server answers with a
/// `ServerList` (0x32) packet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GetServerListRequest;

impl GetServerListRequest {
    pub fn new() -> Self {
        Self
    }

    pub fn to_packet(&self) -> Packet {
        Packet::new(ServerCommand::GetServerList as u8, Vec::new())
    }
}

/// `GetSources` (server command 0x19): ask the server for known sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetSourcesRequest {
    pub file_hash: [u8; 16],
}

impl GetSourcesRequest {
    pub fn new(file_hash: [u8; 16]) -> Self {
        Self { file_hash }
    }

    pub fn to_packet(&self) -> Packet {
        Packet::new(ServerCommand::GetSources as u8, self.file_hash.to_vec())
    }
}

/// `SearchRequest` (server command 0x16), simple name search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRequest {
    pub query: String,
}

impl SearchRequest {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
        }
    }

    pub fn to_packet(&self) -> Packet {
        let mut payload = Vec::new();
        payload.push(0x01); // string expression
        let bytes = self.query.as_bytes();
        payload.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        payload.extend_from_slice(bytes);
        Packet::new(ServerCommand::SearchRequest as u8, payload)
    }
}

/// One entry of a `SearchResult` (server command 0x33).
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResultItem {
    pub hash: [u8; 16],
    pub ip: u32,
    pub port: u16,
    pub tags: Vec<Tag>,
}

impl SearchResultItem {
    pub fn parse_all(payload: &[u8]) -> io::Result<Vec<Self>> {
        let mut cursor = Cursor::new(payload);
        let count = read_u32(&mut cursor)? as usize;
        if count > MAX_ITEMS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "too many search results",
            ));
        }

        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            let mut hash = [0u8; 16];
            cursor.read_exact(&mut hash)?;
            let ip = read_u32(&mut cursor)?;
            let port = read_u16(&mut cursor)?;
            let tag_count = read_u32(&mut cursor)? as usize;
            if tag_count > MAX_ITEMS {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "too many tags in search result",
                ));
            }

            let mut tags = Vec::with_capacity(tag_count);
            for _ in 0..tag_count {
                tags.push(Tag::read(&mut cursor)?);
            }

            items.push(Self {
                hash,
                ip,
                port,
                tags,
            });
        }
        Ok(items)
    }

    pub fn tag_value(&self, id: FileTag) -> Option<&TagValue> {
        self.tags
            .iter()
            .find(|tag| tag.id == TagId::Id(id as u8))
            .map(|tag| &tag.value)
    }

    pub fn name(&self) -> Option<&str> {
        match self.tag_value(FileTag::Name)? {
            TagValue::String(name) => Some(name),
            _ => None,
        }
    }

    pub fn size(&self) -> Option<u32> {
        match self.tag_value(FileTag::Size)? {
            TagValue::Uint32(size) => Some(*size),
            _ => None,
        }
    }

    pub fn sources(&self) -> Option<u32> {
        match self.tag_value(FileTag::Sources)? {
            TagValue::Uint32(sources) => Some(*sources),
            _ => None,
        }
    }

    pub fn completed(&self) -> Option<u32> {
        match self.tag_value(FileTag::Completed)? {
            TagValue::Uint32(completed) => Some(*completed),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_request_layout() {
        let request = LoginRequest::new([0xAA; 16], 0, 4662, "lphant");
        let packet = request.to_packet();
        assert_eq!(packet.command, ServerCommand::LoginRequest as u8);
        assert_eq!(&packet.payload[0..16], &[0xAA; 16]);
        assert_eq!(&packet.payload[16..20], &0u32.to_le_bytes());
        assert_eq!(&packet.payload[20..22], &4662u16.to_le_bytes());
        assert_eq!(&packet.payload[22..26], &5u32.to_le_bytes());
        assert!(packet.payload.len() > 26);
    }

    #[test]
    fn login_tags_match_351_oracle() {
        // Tags captured from the 3.51 kernel (`jx`) against a local mock
        // server (see tests/differential.sh, T23): same ids, types and
        // values except the volatile user hash and user name (tag 1),
        // which the differential comparator normalizes.
        let request = LoginRequest::new([0xAA; 16], 0, 4662, "lphant");
        let packet = request.to_packet();

        let mut cursor = Cursor::new(&packet.payload[26..]);
        let mut tags = Vec::new();
        for _ in 0..5 {
            tags.push(Tag::read(&mut cursor).unwrap());
        }
        assert_eq!(cursor.position() as usize, packet.payload.len() - 26);
        assert_eq!(
            tags,
            vec![
                Tag::new(TagId::Id(1), TagValue::String("lphant".into())),
                Tag::new(TagId::Id(17), TagValue::Uint32(60)),
                Tag::new(TagId::Id(15), TagValue::Uint32(4662)),
                // 0x119 | client obfuscation (0x200) | server (0x400).
                Tag::new(TagId::Id(32), TagValue::Uint32(1817)),
                Tag::new(TagId::Id(251), TagValue::Uint32(336_120_832)),
            ]
        );
    }

    #[test]
    fn search_request_wire_bytes_match_351_oracle() {
        // Captured from the 3.51 kernel for `search testquery`: the
        // payload must match byte for byte (T23).
        let packet = SearchRequest::new("testquery").to_packet();
        assert_eq!(packet.command, ServerCommand::SearchRequest as u8);
        let mut payload = vec![0x01u8, 0x09, 0x00];
        payload.extend_from_slice(b"testquery");
        assert_eq!(packet.payload, payload);
    }

    #[test]
    fn id_change_parse() {
        let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&0x40u32.to_le_bytes());
        payload.extend_from_slice(&5000u32.to_le_bytes());
        let change = IdChange::parse(&payload).unwrap();
        assert_eq!(change.id, 0x1234_5678);
        assert_eq!(change.tcp_flags, Some(0x40));
        assert_eq!(change.main_port, Some(5000));
    }

    #[test]
    fn server_ident_and_message() {
        let mut ident = vec![0u8; 30];
        ident.extend_from_slice(&4u16.to_le_bytes());
        ident.extend_from_slice(b"srv1");
        ident.extend_from_slice(&[0u8; 4]);
        ident.extend_from_slice(&5u16.to_le_bytes());
        ident.extend_from_slice(b"hello");
        let parsed = ServerIdent::parse(&ident).unwrap();
        assert_eq!(parsed.name, "srv1");
        assert_eq!(parsed.description, "hello");

        let mut message = 6u16.to_le_bytes().to_vec();
        message.extend_from_slice(b"hi all");
        assert_eq!(ServerMessage::parse(&message).unwrap().message, "hi all");
    }

    #[test]
    fn server_list_parse() {
        let mut payload = vec![2u8];
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&4661u16.to_le_bytes());
        payload.extend_from_slice(&0x0506_0708u32.to_le_bytes());
        payload.extend_from_slice(&4662u16.to_le_bytes());

        let servers = parse_server_list(&payload).unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(
            servers[0],
            ServerListEntry {
                ip: 0x0102_0304,
                port: 4661
            }
        );
        assert_eq!(servers[1].port, 4662);
    }

    #[test]
    fn get_server_list_request_is_empty() {
        let packet = GetServerListRequest::new().to_packet();
        assert_eq!(packet.command, ServerCommand::GetServerList as u8);
        assert_eq!(packet.command, 0x14);
        assert!(packet.payload.is_empty());
    }

    #[test]
    fn search_result_parse() {
        let mut payload = 1u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0xBB; 16]);
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&5000u16.to_le_bytes());
        payload.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(
            TagId::Id(FileTag::Name as u8),
            TagValue::String("file.bin".into()),
        )
        .write(&mut payload)
        .unwrap();
        Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(1000))
            .write(&mut payload)
            .unwrap();

        let items = SearchResultItem::parse_all(&payload).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name(), Some("file.bin"));
        assert_eq!(items[0].size(), Some(1000));
        assert_eq!(items[0].port, 5000);
    }
}
