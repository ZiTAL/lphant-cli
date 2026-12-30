//! Published Kad values and the local value store.
//!
//! A source result carries `ip`, TCP port and UDP port. A keyword result
//! carries the file hash (the entry's answer id), file name and size.
//! On the real Kad2 wire both are encoded as an answer id followed by a
//! tag list; this module implements the aMule/eMule Kad tag codec and
//! converts between tags and [`KadValue`].

use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use crate::id::NodeId;
use crate::wire::{invalid, Reader};

/// Tag id of `TAG_FILENAME`.
pub const TAG_FILENAME: u8 = 0x01;
/// Tag id of `TAG_FILESIZE`.
pub const TAG_FILESIZE: u8 = 0x02;
/// Tag id of `TAG_SOURCES`.
pub const TAG_SOURCES: u8 = 0x15;
/// Tag id of `TAG_DESCRIPTION` (Kad note comment).
pub const TAG_DESCRIPTION: u8 = 0x0B;
/// Tag id of `TAG_FILERATING` (Kad note rating).
pub const TAG_FILERATING: u8 = 0xF7;
/// Tag id of `TAG_ENCRYPTION`.
pub const TAG_ENCRYPTION: u8 = 0xF3;
/// Tag id of `TAG_SOURCEUPORT`.
pub const TAG_SOURCEUPORT: u8 = 0xFC;
/// Tag id of `TAG_SOURCEPORT`.
pub const TAG_SOURCEPORT: u8 = 0xFD;
/// Tag id of `TAG_SOURCEIP`.
pub const TAG_SOURCEIP: u8 = 0xFE;
/// Tag id of `TAG_SOURCETYPE`.
pub const TAG_SOURCETYPE: u8 = 0xFF;

const TAGTYPE_HASH16: u8 = 0x01;
const TAGTYPE_STRING: u8 = 0x02;
const TAGTYPE_UINT32: u8 = 0x03;
const TAGTYPE_FLOAT32: u8 = 0x04;
const TAGTYPE_BOOL: u8 = 0x05;
const TAGTYPE_BOOLARRAY: u8 = 0x06;
const TAGTYPE_BLOB: u8 = 0x07;
const TAGTYPE_UINT16: u8 = 0x08;
const TAGTYPE_UINT8: u8 = 0x09;
const TAGTYPE_BSOB: u8 = 0x0A;
const TAGTYPE_UINT64: u8 = 0x0B;
const TAGTYPE_STR1: u8 = 0x11;
const TAGTYPE_STR16: u8 = 0x20;

const MAX_TAGS: usize = 1_000;

/// A decoded Kad tag value (only the kinds needed by this crate are kept
/// distinctly; other wire types are parsed and skipped safely).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum KadTagValue {
    String(String),
    Uint(u64),
    Bytes(Vec<u8>),
    Other,
}

/// One Kad tag: optional numeric id (`TAG_FILENAME`, ...), optional
/// string name, and value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KadTag {
    pub id: Option<u8>,
    pub name: String,
    pub value: KadTagValue,
}

impl KadTag {
    fn int(id: u8, value: u64) -> Self {
        Self {
            id: Some(id),
            name: String::new(),
            value: KadTagValue::Uint(value),
        }
    }

    fn string(id: u8, value: impl Into<String>) -> Self {
        Self {
            id: Some(id),
            name: String::new(),
            value: KadTagValue::String(value.into()),
        }
    }

    fn is_id(&self, id: u8) -> bool {
        self.id == Some(id) || self.name.as_bytes() == [id]
    }

    fn as_str(&self) -> Option<&str> {
        match &self.value {
            KadTagValue::String(value) => Some(value),
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self.value {
            KadTagValue::Uint(value) => Some(value),
            _ => None,
        }
    }
}

fn read_tag(reader: &mut Reader<'_>) -> io::Result<KadTag> {
    let raw_type = reader.read_u8()?;
    let (type_code, id, name) = if raw_type & 0x80 != 0 {
        let type_code = raw_type & 0x7F;
        let id = reader.read_u8()?;
        (type_code, Some(id), String::new())
    } else {
        let id_len = reader.read_u16_le()? as usize;
        match id_len {
            0 => (raw_type, None, String::new()),
            1 => {
                let id = reader.read_u8()?;
                (raw_type, Some(id), String::new())
            }
            len => {
                let bytes = reader.read_bytes(len)?;
                (raw_type, None, String::from_utf8_lossy(bytes).into_owned())
            }
        }
    };

    let value = match type_code {
        TAGTYPE_HASH16 => {
            let bytes = reader.read_bytes(16)?.to_vec();
            KadTagValue::Bytes(bytes)
        }
        TAGTYPE_STRING => {
            let len = reader.read_u16_le()? as usize;
            let bytes = reader.read_bytes(len)?;
            let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            KadTagValue::String(String::from_utf8_lossy(bytes).into_owned())
        }
        TAGTYPE_UINT32 => KadTagValue::Uint(reader.read_u32_le()? as u64),
        TAGTYPE_FLOAT32 => {
            reader.skip(4)?;
            KadTagValue::Other
        }
        TAGTYPE_BOOL => KadTagValue::Uint(u64::from(reader.read_u8()?)),
        TAGTYPE_BOOLARRAY => {
            let len = reader.read_u16_le()? as usize;
            reader.skip(len / 8 + 1)?;
            KadTagValue::Other
        }
        TAGTYPE_BLOB => {
            let len = reader.read_u32_le()? as usize;
            KadTagValue::Bytes(reader.read_bytes(len)?.to_vec())
        }
        TAGTYPE_UINT16 => KadTagValue::Uint(reader.read_u16_le()? as u64),
        TAGTYPE_UINT8 => KadTagValue::Uint(reader.read_u8()? as u64),
        TAGTYPE_BSOB => {
            let len = reader.read_u8()? as usize;
            KadTagValue::Bytes(reader.read_bytes(len)?.to_vec())
        }
        TAGTYPE_UINT64 => KadTagValue::Uint(reader.read_u64_le()?),
        code if (TAGTYPE_STR1..=TAGTYPE_STR16).contains(&code) => {
            let len = (code - TAGTYPE_STR1 + 1) as usize;
            let bytes = reader.read_bytes(len)?;
            KadTagValue::String(String::from_utf8_lossy(bytes).into_owned())
        }
        other => return Err(invalid(format!("unknown kad tag type {other:#04x}"))),
    };
    Ok(KadTag { id, name, value })
}

/// Reads a Kad tag list (`count:u8` followed by `count` tags).
pub(crate) fn read_tag_list(reader: &mut Reader<'_>) -> io::Result<Vec<KadTag>> {
    let count = reader.read_u8()? as usize;
    if count > MAX_TAGS {
        return Err(invalid("too many tags in kad list"));
    }
    let mut tags = Vec::with_capacity(count);
    for _ in 0..count {
        tags.push(read_tag(reader)?);
    }
    Ok(tags)
}

fn write_tag(out: &mut Vec<u8>, tag: &KadTag) {
    let (type_code, encoded_value_kind) = match &tag.value {
        KadTagValue::String(_) => (TAGTYPE_STRING, 0u8),
        KadTagValue::Uint(value) => {
            let code = if *value <= 0xFF {
                TAGTYPE_UINT8
            } else if *value <= 0xFFFF {
                TAGTYPE_UINT16
            } else if *value <= 0xFFFF_FFFF {
                TAGTYPE_UINT32
            } else {
                TAGTYPE_UINT64
            };
            (code, 0)
        }
        KadTagValue::Bytes(bytes) => {
            if bytes.len() <= 0xFF {
                (TAGTYPE_BSOB, 0)
            } else {
                (TAGTYPE_BLOB, 0)
            }
        }
        KadTagValue::Other => (TAGTYPE_UINT8, 0),
    };
    let _ = encoded_value_kind;
    out.push(type_code);
    if let Some(id) = tag.id {
        out.extend_from_slice(&1u16.to_le_bytes());
        out.push(id);
    } else {
        let bytes = tag.name.as_bytes();
        out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(bytes);
    }
    match &tag.value {
        KadTagValue::String(value) if type_code == TAGTYPE_STRING => {
            let bytes = value.as_bytes();
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(bytes);
        }
        KadTagValue::String(value) => {
            let bytes = value.as_bytes();
            let len = bytes.len().min(16);
            out.extend_from_slice(&bytes[..len]);
        }
        KadTagValue::Uint(value) => match type_code {
            TAGTYPE_UINT8 => out.push(*value as u8),
            TAGTYPE_UINT16 => out.extend_from_slice(&(*value as u16).to_le_bytes()),
            TAGTYPE_UINT32 => out.extend_from_slice(&(*value as u32).to_le_bytes()),
            TAGTYPE_UINT64 => out.extend_from_slice(&value.to_le_bytes()),
            _ => {}
        },
        KadTagValue::Bytes(bytes) => match type_code {
            TAGTYPE_BSOB => {
                out.push(bytes.len() as u8);
                out.extend_from_slice(bytes);
            }
            TAGTYPE_BLOB => {
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(bytes);
            }
            _ => {}
        },
        KadTagValue::Other => out.push(0),
    }
}

/// Writes a Kad tag list (`count:u8` followed by tags).
pub(crate) fn write_tag_list(out: &mut Vec<u8>, tags: &[KadTag]) {
    let count = tags.len().min(usize::from(u8::MAX));
    out.push(count as u8);
    for tag in tags.iter().take(count) {
        write_tag(out, tag);
    }
}

/// A peer publishing itself as a source for a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KadSource {
    pub ip: u32,
    pub udp_port: u16,
    pub tcp_port: u16,
}

impl KadSource {
    pub fn new(ip: u32, udp_port: u16, tcp_port: u16) -> Self {
        Self {
            ip,
            udp_port,
            tcp_port,
        }
    }

    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::from(self.ip.to_le_bytes()),
            self.udp_port,
        ))
    }
}

/// A file published under a keyword: its hash, display name and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KadKeyword {
    pub file_hash: [u8; 16],
    pub name: String,
    pub size: u64,
}

impl KadKeyword {
    pub fn new(file_hash: [u8; 16], name: impl Into<String>, size: u64) -> Self {
        Self {
            file_hash,
            name: name.into(),
            size,
        }
    }
}

/// A comment/rating note attached to a file hash by a Kad node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KadNote {
    pub source_id: [u8; 16],
    pub name: String,
    pub comment: String,
    pub rating: u8,
    pub size: u64,
}

impl KadNote {
    pub fn new(
        source_id: [u8; 16],
        name: impl Into<String>,
        comment: impl Into<String>,
        rating: u8,
        size: u64,
    ) -> Self {
        Self {
            source_id,
            name: name.into(),
            comment: comment.into(),
            rating: rating.min(5),
            size,
        }
    }
}

/// One value stored under a Kad key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KadValue {
    Source(KadSource),
    Keyword(KadKeyword),
    Note(KadNote),
}

impl KadValue {
    pub fn is_source(&self) -> bool {
        matches!(self, Self::Source(_))
    }

    pub fn is_keyword(&self) -> bool {
        matches!(self, Self::Keyword(_))
    }

    pub fn is_note(&self) -> bool {
        matches!(self, Self::Note(_))
    }

    pub(crate) fn answer_id(&self) -> NodeId {
        match self {
            Self::Keyword(keyword) => NodeId(keyword.file_hash),
            Self::Source(_) => NodeId([0u8; 16]),
            Self::Note(note) => NodeId(note.source_id),
        }
    }

    /// Tags used for search results and keyword publishes. Source publishes
    /// omit `TAG_SOURCEIP` because the receiving node uses the UDP source IP.
    pub(crate) fn tags(&self, include_source_ip: bool) -> Vec<KadTag> {
        match self {
            Self::Source(source) => {
                let mut tags = Vec::with_capacity(4);
                if include_source_ip {
                    // aMule stores the IP as a host-order uint32; convert
                    // from our display-bytes-packed internal convention.
                    tags.push(KadTag::int(TAG_SOURCEIP, u64::from(source.ip.swap_bytes())));
                }
                tags.push(KadTag::int(TAG_SOURCETYPE, 1));
                tags.push(KadTag::int(TAG_SOURCEPORT, u64::from(source.tcp_port)));
                tags.push(KadTag::int(TAG_SOURCEUPORT, u64::from(source.udp_port)));
                tags
            }
            Self::Keyword(keyword) => vec![
                KadTag::string(TAG_FILENAME, keyword.name.clone()),
                KadTag::int(TAG_FILESIZE, keyword.size),
            ],
            Self::Note(note) => {
                let mut tags = Vec::with_capacity(4);
                if !note.name.is_empty() {
                    tags.push(KadTag::string(TAG_FILENAME, note.name.clone()));
                }
                if note.size > 0 {
                    tags.push(KadTag::int(TAG_FILESIZE, note.size));
                }
                if note.rating > 0 {
                    tags.push(KadTag::int(TAG_FILERATING, u64::from(note.rating)));
                }
                if !note.comment.is_empty() {
                    tags.push(KadTag::string(TAG_DESCRIPTION, note.comment.clone()));
                }
                tags
            }
        }
    }

    /// Interprets a result's tag list, using `fallback_ip` for source
    /// publishes that omit `TAG_SOURCEIP`.
    pub(crate) fn from_tags(answer_id: NodeId, tags: &[KadTag], fallback_ip: u32) -> Option<Self> {
        let source_port = tags
            .iter()
            .find(|tag| tag.is_id(TAG_SOURCEPORT))
            .and_then(KadTag::as_u64);
        let source_uport = tags
            .iter()
            .find(|tag| tag.is_id(TAG_SOURCEUPORT))
            .and_then(KadTag::as_u64);
        let source_type = tags
            .iter()
            .find(|tag| tag.is_id(TAG_SOURCETYPE))
            .and_then(KadTag::as_u64);
        let source_ip = tags
            .iter()
            .find(|tag| tag.is_id(TAG_SOURCEIP))
            .and_then(KadTag::as_u64);

        if source_port.is_some() || source_uport.is_some() || source_type.is_some() {
            let ip = source_ip
                .map(|value| (value as u32).swap_bytes())
                .unwrap_or(fallback_ip);
            return Some(Self::Source(KadSource {
                ip,
                udp_port: source_uport.unwrap_or(0) as u16,
                tcp_port: source_port.unwrap_or(0) as u16,
            }));
        }

        let name = tags
            .iter()
            .find(|tag| tag.is_id(TAG_FILENAME))
            .and_then(KadTag::as_str);
        let size = tags
            .iter()
            .find(|tag| tag.is_id(TAG_FILESIZE))
            .and_then(KadTag::as_u64);
        let comment = tags
            .iter()
            .find(|tag| tag.is_id(TAG_DESCRIPTION))
            .and_then(KadTag::as_str);
        let rating = tags
            .iter()
            .find(|tag| tag.is_id(TAG_FILERATING))
            .and_then(KadTag::as_u64);
        if comment.is_some() || rating.is_some() {
            return Some(Self::Note(KadNote::new(
                answer_id.0,
                name.unwrap_or(""),
                comment.unwrap_or(""),
                rating.unwrap_or(0).min(5) as u8,
                size.unwrap_or(0),
            )));
        }
        Some(Self::Keyword(KadKeyword::new(answer_id.0, name?, size?)))
    }
}

/// In-memory store of published values, keyed by Kad id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueStore {
    entries: BTreeMap<NodeId, Vec<KadValue>>,
}

impl ValueStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores `value` under `key`; returns `true` if it was newly added.
    pub fn store(&mut self, key: NodeId, value: KadValue) -> bool {
        let values = self.entries.entry(key).or_default();
        if let KadValue::Note(note) = &value {
            if let Some(existing) = values.iter_mut().find(|current| {
                matches!(current, KadValue::Note(known) if known.source_id == note.source_id)
            }) {
                if *existing == value {
                    return false;
                }
                *existing = value;
                return true;
            }
        }
        if values.contains(&value) {
            false
        } else {
            values.push(value);
            true
        }
    }

    pub fn get(&self, key: &NodeId) -> &[KadValue] {
        self.entries.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn lookup(&self, key: &NodeId) -> &[KadValue] {
        self.get(key)
    }

    pub fn contains(&self, key: &NodeId) -> bool {
        self.entries.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn value_count(&self) -> usize {
        self.entries.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(ip: [u8; 4], udp_port: u16, tcp_port: u16) -> KadValue {
        KadValue::Source(KadSource::new(u32::from_le_bytes(ip), udp_port, tcp_port))
    }

    fn keyword() -> KadValue {
        KadValue::Keyword(KadKeyword::new([0xAB; 16], "test.txt", 100))
    }

    fn round_trip_tags(value: &KadValue) -> Vec<KadTag> {
        let mut bytes = Vec::new();
        write_tag_list(&mut bytes, &value.tags(true));
        let mut reader = Reader::new(&bytes);
        let tags = read_tag_list(&mut reader).unwrap();
        assert_eq!(reader.remaining(), 0);
        tags
    }

    #[test]
    fn source_tags_round_trip() {
        let value = source([192, 168, 0, 7], 4672, 4662);
        let tags = round_trip_tags(&value);
        let parsed = KadValue::from_tags(NodeId([0; 16]), &tags, 0).unwrap();
        assert_eq!(parsed, value);

        let decoded = &tags[0];
        assert_eq!(decoded.id, Some(TAG_SOURCEIP));
        assert_eq!(decoded.value, KadTagValue::Uint(0xC0A8_0007));
    }

    #[test]
    fn keyword_tags_round_trip() {
        let value = keyword();
        let tags = round_trip_tags(&value);
        let parsed = KadValue::from_tags(NodeId([0xAB; 16]), &tags, 0).unwrap();
        assert_eq!(parsed, value);
        assert_eq!(tags[0].as_str(), Some("test.txt"));
        assert_eq!(tags[1].as_u64(), Some(100));
    }

    #[test]
    fn named_and_compact_tag_wire_compat() {
        // High-bit compact tag: type 0x82 = string, id follows directly.
        let bytes = [0x82, 0x01, 0x03, 0x00, b'a', b'b', b'c'];
        let mut reader = Reader::new(&bytes);
        let tag = read_tag(&mut reader).unwrap();
        assert_eq!(tag.id, Some(TAG_FILENAME));
        assert_eq!(tag.as_str(), Some("abc"));
        assert_eq!(reader.remaining(), 0);

        // Named tag (id_len != 1) and uint32 value.
        let mut bytes = vec![0x03];
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(b"test");
        bytes.extend_from_slice(&1234u32.to_le_bytes());
        let mut reader = Reader::new(&bytes);
        let tag = read_tag(&mut reader).unwrap();
        assert_eq!(tag.name, "test");
        assert_eq!(tag.as_u64(), Some(1234));
    }

    #[test]
    fn read_tag_rejects_truncation_and_bad_types() {
        let mut reader = Reader::new(&[0x02, 0x01, 0x00, 0x01, 0x05, 0x00]);
        assert!(read_tag_list(&mut reader).is_err());
        let mut reader = Reader::new(&[0x01, 0x7F, 0x01]);
        assert!(read_tag_list(&mut reader).is_err());
    }

    #[test]
    fn store_deduplicates_and_looks_up_by_key() {
        let key = NodeId([0x10; 16]);
        let other = NodeId([0x20; 16]);
        let mut store = ValueStore::new();
        assert!(store.is_empty());
        assert!(store.get(&key).is_empty());

        assert!(store.store(key, source([1, 2, 3, 4], 4672, 4662)));
        assert!(!store.store(key, source([1, 2, 3, 4], 4672, 4662)));
        assert!(store.store(key, keyword()));
        assert!(store.store(other, source([5, 6, 7, 8], 4672, 4662)));

        assert_eq!(store.len(), 2);
        assert_eq!(store.value_count(), 3);
        assert!(store.contains(&other));
        store.clear();
        assert!(store.is_empty());
    }
    #[test]
    fn note_tags_round_trip_and_replace_by_source_id() {
        let source_id = NodeId([0x42; 16]);
        let value = KadValue::Note(KadNote::new(
            source_id.0,
            "note.bin",
            "buen archivo",
            4,
            4096,
        ));
        let tags = round_trip_tags(&value);
        let parsed = KadValue::from_tags(source_id, &tags, 0).unwrap();
        assert_eq!(parsed, value);

        let key = NodeId([0x99; 16]);
        let mut store = ValueStore::new();
        assert!(store.store(key, value.clone()));
        assert!(!store.store(key, value.clone()));
        let updated = KadValue::Note(KadNote::new(source_id.0, "note.bin", "excelente", 5, 4096));
        assert!(store.store(key, updated.clone()));
        assert_eq!(store.get(&key), &[updated]);
    }
}
