//! Stored Kad values and the local value store (model for T10).
//!
//! In eMule Kad2 a node *publishes* itself as a source for a file hash
//! (`KADEMLIA2_PUBLISH_SOURCE_REQ`, 0x44) or publishes a file under a
//! keyword hash (`KADEMLIA2_PUBLISH_KEY_REQ`, 0x43); the receiving node
//! *stores* the tuple under the key and later answers source/keyword
//! searches (`KADEMLIA2_SEARCH_SOURCE_REQ` 0x34 /
//! `KADEMLIA2_SEARCH_RES` 0x3B). This module models those two value
//! shapes plus the in-memory store, without the Kad2 tag lists eMule
//! attaches to each tuple.
//!
//! Wire layout of a value (model-local, kind byte first):
//!
//! - source: `kind=0x01, ip:u32 LE, udp_port:u16 LE, tcp_port:u16 LE`
//! - keyword: `kind=0x02, file_hash:[u8; 16], size:u64 LE,
//!   name_len:u16 LE, name bytes (UTF-8)`
//!
//! The ip convention matches the rest of the workspace: a `u32` in
//! little-endian wire order (see `messages::KadContact`).

use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use crate::id::NodeId;
use crate::messages::invalid;

/// Kind byte of a [`KadSource`] value on the wire.
pub const VALUE_KIND_SOURCE: u8 = 0x01;
/// Kind byte of a [`KadKeyword`] value on the wire.
pub const VALUE_KIND_KEYWORD: u8 = 0x02;

/// Serialized size of a [`KadSource`]: ip + udp port + tcp port.
pub const SOURCE_SIZE: usize = 4 + 2 + 2;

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

    fn write_to(&self, out: &mut Vec<u8>) {
        out.push(VALUE_KIND_SOURCE);
        out.extend_from_slice(&self.ip.to_le_bytes());
        out.extend_from_slice(&self.udp_port.to_le_bytes());
        out.extend_from_slice(&self.tcp_port.to_le_bytes());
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

    fn write_to(&self, out: &mut Vec<u8>) {
        out.push(VALUE_KIND_KEYWORD);
        out.extend_from_slice(&self.file_hash);
        out.extend_from_slice(&self.size.to_le_bytes());
        out.extend_from_slice(
            &u16::try_from(self.name.len())
                .expect("keyword name too long")
                .to_le_bytes(),
        );
        out.extend_from_slice(self.name.as_bytes());
    }
}

/// One value stored under a Kad key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KadValue {
    Source(KadSource),
    Keyword(KadKeyword),
}

impl KadValue {
    /// Kind byte written first on the wire.
    pub fn kind_byte(&self) -> u8 {
        match self {
            Self::Source(_) => VALUE_KIND_SOURCE,
            Self::Keyword(_) => VALUE_KIND_KEYWORD,
        }
    }

    pub fn is_source(&self) -> bool {
        matches!(self, Self::Source(_))
    }

    pub fn is_keyword(&self) -> bool {
        matches!(self, Self::Keyword(_))
    }

    pub(crate) fn write_to(&self, out: &mut Vec<u8>) {
        match self {
            Self::Source(source) => source.write_to(out),
            Self::Keyword(keyword) => keyword.write_to(out),
        }
    }

    /// Parses one value from the front of `bytes`, returning it with the
    /// number of bytes consumed so callers can walk concatenated values.
    pub(crate) fn read_from(bytes: &[u8]) -> io::Result<(Self, usize)> {
        let Some(&kind) = bytes.first() else {
            return Err(invalid("kad value shorter than kind byte"));
        };
        Ok(match kind {
            VALUE_KIND_SOURCE => {
                let end = 1 + SOURCE_SIZE;
                if bytes.len() < end {
                    return Err(invalid(format!(
                        "source value must be {} bytes, got {}",
                        end,
                        bytes.len()
                    )));
                }
                let value = KadValue::Source(KadSource {
                    ip: u32::from_le_bytes(bytes[1..5].try_into().unwrap()),
                    udp_port: u16::from_le_bytes(bytes[5..7].try_into().unwrap()),
                    tcp_port: u16::from_le_bytes(bytes[7..9].try_into().unwrap()),
                });
                (value, end)
            }
            VALUE_KIND_KEYWORD => {
                // kind + file_hash(16) + size(8) + name_len(2)
                let header = 1 + 16 + 8 + 2;
                if bytes.len() < header {
                    return Err(invalid(format!(
                        "keyword value header must be {header} bytes, got {}",
                        bytes.len()
                    )));
                }
                let mut file_hash = [0u8; 16];
                file_hash.copy_from_slice(&bytes[1..17]);
                let size = u64::from_le_bytes(bytes[17..25].try_into().unwrap());
                let name_len = u16::from_le_bytes(bytes[25..27].try_into().unwrap()) as usize;
                let end = header + name_len;
                if bytes.len() < end {
                    return Err(invalid(format!(
                        "keyword value must be {end} bytes, got {}",
                        bytes.len()
                    )));
                }
                let name = String::from_utf8(bytes[header..end].to_vec())
                    .map_err(|_| invalid("keyword name is not valid UTF-8"))?;
                (
                    KadValue::Keyword(KadKeyword {
                        file_hash,
                        name,
                        size,
                    }),
                    end,
                )
            }
            other => return Err(invalid(format!("unknown kad value kind {other:#04x}"))),
        })
    }
}

/// In-memory store of published values, keyed by Kad id.
///
/// Keys are the full 128-bit [`NodeId`] of this crate (a file hash or a
/// keyword hash sits in the low bytes on the real 128-bit Kad2 wire;
/// see the model note in `messages`). Values keep insertion order and
/// identical tuples are deduplicated. No expiry: republishing cadence
/// and pruning belong to the network layer, not this model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueStore {
    entries: BTreeMap<NodeId, Vec<KadValue>>,
}

impl ValueStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores `value` under `key`; returns `true` if it was newly added
    /// (an identical value already present is not duplicated).
    pub fn store(&mut self, key: NodeId, value: KadValue) -> bool {
        let values = self.entries.entry(key).or_default();
        if values.contains(&value) {
            false
        } else {
            values.push(value);
            true
        }
    }

    /// Values stored under `key`, in insertion order (empty if none).
    pub fn get(&self, key: &NodeId) -> &[KadValue] {
        self.entries.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Alias of [`ValueStore::get`] using DHT lookup terminology.
    pub fn lookup(&self, key: &NodeId) -> &[KadValue] {
        self.get(key)
    }

    pub fn contains(&self, key: &NodeId) -> bool {
        self.entries.contains_key(key)
    }

    /// Number of keys holding at least one value.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Total number of stored values across all keys.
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

    fn encode(value: &KadValue) -> Vec<u8> {
        let mut out = Vec::new();
        value.write_to(&mut out);
        out
    }

    #[test]
    fn source_round_trip_exact_bytes() {
        let value = source([192, 168, 0, 7], 4672, 4662);
        let mut expected = vec![0x01];
        expected.extend_from_slice(&[192, 168, 0, 7]);
        expected.extend_from_slice(&4672u16.to_le_bytes());
        expected.extend_from_slice(&4662u16.to_le_bytes());
        assert_eq!(encode(&value), expected);
        let (parsed, consumed) = KadValue::read_from(&expected).unwrap();
        assert_eq!(parsed, value);
        assert_eq!(consumed, expected.len());
        assert!(parsed.is_source());
        assert_eq!(parsed.kind_byte(), VALUE_KIND_SOURCE);
        if let KadValue::Source(source) = parsed {
            assert_eq!(source.socket_addr().to_string(), "192.168.0.7:4672");
        }
    }

    #[test]
    fn keyword_round_trip_exact_bytes() {
        let value = keyword();
        let mut expected = vec![0x02];
        expected.extend_from_slice(&[0xAB; 16]);
        expected.extend_from_slice(&100u64.to_le_bytes());
        expected.extend_from_slice(&8u16.to_le_bytes());
        expected.extend_from_slice(b"test.txt");
        assert_eq!(encode(&value), expected);
        let (parsed, consumed) = KadValue::read_from(&expected).unwrap();
        assert_eq!(parsed, value);
        assert_eq!(consumed, expected.len());
        assert!(parsed.is_keyword());
    }

    #[test]
    fn values_walk_concatenated() {
        // read_from reports the consumed length so a payload can hold
        // several values back to back (GetPeersResponse).
        let mut bytes = encode(&source([1, 2, 3, 4], 4672, 4662));
        bytes.extend_from_slice(&encode(&keyword()));
        let (first, used) = KadValue::read_from(&bytes).unwrap();
        let (second, used2) = KadValue::read_from(&bytes[used..]).unwrap();
        assert_eq!(first, source([1, 2, 3, 4], 4672, 4662));
        assert_eq!(second, keyword());
        assert_eq!(used + used2, bytes.len());
    }

    #[test]
    fn read_from_rejects_garbage() {
        assert!(KadValue::read_from(&[]).is_err());
        assert!(KadValue::read_from(&[0xFF]).is_err()); // unknown kind
                                                        // Truncated source and keyword header/name.
        assert!(KadValue::read_from(&[0x01, 1, 2, 3]).is_err());
        assert!(KadValue::read_from(&[0x02, 0xAB, 0xAB, 0xAB, 0xAB]).is_err());
        let mut bad_utf8 = encode(&keyword());
        let name_start = bad_utf8.len() - 1;
        bad_utf8[name_start] = 0xFF;
        assert!(KadValue::read_from(&bad_utf8).is_err());
        // Name length announcing more bytes than present.
        let mut short = encode(&keyword());
        short.truncate(short.len() - 3);
        assert!(KadValue::read_from(&short).is_err());
    }

    #[test]
    fn store_deduplicates_and_looks_up_by_key() {
        let key = NodeId([0x10; 16]);
        let other = NodeId([0x20; 16]);
        let mut store = ValueStore::new();
        assert!(store.is_empty());
        assert!(store.get(&key).is_empty());

        assert!(store.store(key, source([1, 2, 3, 4], 4672, 4662)));
        // Identical tuple: not duplicated, reported as already present.
        assert!(!store.store(key, source([1, 2, 3, 4], 4672, 4662)));
        assert!(store.store(key, keyword()));
        assert!(store.store(other, source([5, 6, 7, 8], 4672, 4662)));

        assert_eq!(store.len(), 2);
        assert_eq!(store.value_count(), 3);
        assert_eq!(
            store.lookup(&key),
            [source([1, 2, 3, 4], 4672, 4662), keyword()].as_slice()
        );
        assert!(store.contains(&other));
        assert!(!store.contains(&NodeId([0x30; 16])));

        store.clear();
        assert!(store.is_empty());
        assert_eq!(store.value_count(), 0);
    }
}
