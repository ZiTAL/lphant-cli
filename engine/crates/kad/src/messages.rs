//! Real eMule/aMule Kad2 UDP message codec.
//!
//! Wire layout: `protocol:u8, opcode:u8, payload`. Plain packets use
//! protocol `0xE4`; packed packets use `0xE5` with a zlib payload. Contacts
//! are 25 bytes (`id[16], ip:u32 LE, udp:u16 LE, tcp:u16 LE, version:u8`).
//! Tags follow the Kad tag-list encoding (u8 count, then tags).

use std::io::{self, Read};

use flate2::read::ZlibDecoder;

use crate::id::NodeId;
use crate::routing::RoutingTable;
use crate::values::{
    read_tag_list, write_tag_list, KadKeyword, KadNote, KadSource, KadValue, ValueStore,
};
use crate::wire::{invalid, ip_from_wire, ip_to_wire, Reader};

/// Plain Kad protocol byte.
pub const KAD_PROTOCOL: u8 = 0xE4;
/// Packed/compressed Kad protocol byte.
pub const KAD_PROTOCOL_COMPRESSED: u8 = 0xE5;
/// Kad2 protocol version advertised in contacts/bootstrap.
pub const KADEMLIA_VERSION: u8 = 8;

const ID_SIZE: usize = 16;
/// Serialized size of a Kad contact: id + ip + udp + tcp + version.
pub const CONTACT_SIZE: usize = ID_SIZE + 4 + 2 + 2 + 1;
const MAX_CONTACTS: usize = 1_000;
const MAX_SEARCH_VALUES: usize = 10_000;
const MAX_PACKED_SIZE: u64 = 1_000_000;

/// Generic `KADEMLIA2_REQ` request type for a value/node lookup.
pub const KAD_REQUEST_FIND_VALUE: u8 = 0x02;
/// Generic `KADEMLIA2_REQ` request type for a store.
pub const KAD_REQUEST_STORE: u8 = 0x04;
/// Generic `KADEMLIA2_REQ` request type for closest nodes.
pub const KAD_REQUEST_FIND_NODE: u8 = 0x0B;

/// Kad message opcodes (second byte of every packet).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KadOpcode {
    BootstrapRequest = 0x01,
    BootstrapResponse = 0x09,
    FindNodeRequest = 0x21,
    FindNodeResponse = 0x29,
    SearchKeyRequest = 0x33,
    SearchSourceRequest = 0x34,
    SearchNotesRequest = 0x35,
    SearchResponse = 0x3B,
    PublishKeyRequest = 0x43,
    PublishSourceRequest = 0x44,
    PublishNotesRequest = 0x45,
    PublishResponse = 0x4B,
    FirewallRequest = 0x50,
    Firewall2Request = 0x53,
    FirewallResponse = 0x58,
    Ping = 0x60,
    Pong = 0x61,
}

impl KadOpcode {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0x01 => Self::BootstrapRequest,
            0x09 => Self::BootstrapResponse,
            0x21 => Self::FindNodeRequest,
            0x29 => Self::FindNodeResponse,
            0x33 => Self::SearchKeyRequest,
            0x34 => Self::SearchSourceRequest,
            0x35 => Self::SearchNotesRequest,
            0x3B => Self::SearchResponse,
            0x43 => Self::PublishKeyRequest,
            0x44 => Self::PublishSourceRequest,
            0x45 => Self::PublishNotesRequest,
            0x4B => Self::PublishResponse,
            0x50 => Self::FirewallRequest,
            0x53 => Self::Firewall2Request,
            0x58 => Self::FirewallResponse,
            0x60 => Self::Ping,
            0x61 => Self::Pong,
            _ => return None,
        })
    }
}

/// One node known on the wire: id plus its addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KadContact {
    pub id: NodeId,
    /// IPv4 address using the workspace convention: `ip.to_le_bytes()` is
    /// the dotted-quad octet order.
    pub ip: u32,
    pub udp_port: u16,
    pub tcp_port: u16,
    pub version: u8,
}

impl KadContact {
    pub fn new(id: NodeId, ip: u32, udp_port: u16, tcp_port: u16, version: u8) -> Self {
        Self {
            id,
            ip,
            udp_port,
            tcp_port,
            version,
        }
    }

    pub fn socket_addr(&self) -> std::net::SocketAddr {
        std::net::SocketAddr::V4(std::net::SocketAddrV4::new(
            std::net::Ipv4Addr::from(self.ip.to_le_bytes()),
            self.udp_port,
        ))
    }

    pub fn to_node(&self, last_seen: u64) -> crate::routing::Node {
        crate::routing::Node::with_contact(
            self.id,
            self.ip,
            self.udp_port,
            self.tcp_port,
            self.version,
            last_seen,
        )
    }

    pub fn to_source(&self) -> KadSource {
        KadSource::new(self.ip, self.udp_port, self.tcp_port)
    }

    fn write_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.id.0);
        out.extend_from_slice(&ip_to_wire(self.ip));
        out.extend_from_slice(&self.udp_port.to_le_bytes());
        out.extend_from_slice(&self.tcp_port.to_le_bytes());
        out.push(self.version);
    }

    fn read_from(reader: &mut Reader<'_>) -> io::Result<Self> {
        let id = NodeId(reader.read_array::<16>()?);
        let ip = ip_from_wire(reader.read_array::<4>()?);
        let udp_port = reader.read_u16_le()?;
        let tcp_port = reader.read_u16_le()?;
        let version = reader.read_u8()?;
        Ok(Self {
            id,
            ip,
            udp_port,
            tcp_port,
            version,
        })
    }
}

/// A Kad message ready to send as a single UDP datagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KadMessage {
    /// `KADEMLIA2_PING` (null payload); the answer is [`KadMessage::Pong`].
    Ping,
    /// `KADEMLIA2_PONG`: the requester's port as observed by the replier.
    Pong { port: u16 },
    /// `KADEMLIA2_REQ` asking for closest contacts to `target`.
    FindNode {
        requested: u8,
        target: NodeId,
        receiver: NodeId,
    },
    /// `KADEMLIA2_RES`: contacts closest to `target`.
    FindNodeResponse {
        target: NodeId,
        contacts: Vec<KadContact>,
    },
    /// `KADEMLIA2_BOOTSTRAP_REQ` (null payload).
    BootstrapRequest,
    /// `KADEMLIA2_BOOTSTRAP_RES`.
    BootstrapResponse {
        sender_id: NodeId,
        tcp_port: u16,
        version: u8,
        contacts: Vec<KadContact>,
    },
    /// `KADEMLIA2_SEARCH_SOURCE_REQ` (file hash target, start=0, size=0).
    GetPeers { key: NodeId },
    /// `KADEMLIA2_SEARCH_KEY_REQ` (keyword hash target, start=0).
    SearchKey { key: NodeId },
    /// `KADEMLIA2_SEARCH_NOTES_REQ` (file hash target + optional size).
    SearchNotes { key: NodeId, file_size: u64 },
    /// `KADEMLIA2_SEARCH_RES`: values for `key`.
    GetPeersResponse {
        sender: NodeId,
        key: NodeId,
        values: Vec<KadValue>,
    },
    /// `KADEMLIA2_PUBLISH_SOURCE_REQ`.
    PublishSource {
        key: NodeId,
        source_id: NodeId,
        source: KadSource,
    },
    /// `KADEMLIA2_PUBLISH_KEY_REQ`.
    PublishKeyword {
        key: NodeId,
        entries: Vec<KadKeyword>,
    },
    /// `KADEMLIA2_PUBLISH_NOTES_REQ`.
    PublishNotes { key: NodeId, note: KadNote },
    /// `KADEMLIA2_PUBLISH_RES`.
    PublishResponse { key: NodeId, load: u8 },
    /// `KADEMLIA_FIREWALLED_REQ`.
    FirewallRequest { tcp_port: u16 },
    /// `KADEMLIA_FIREWALLED2_REQ`.
    Firewall2Request {
        tcp_port: u16,
        user_hash: [u8; 16],
        connect_options: u8,
    },
    /// `KADEMLIA_FIREWALLED_RES`: our external IPv4.
    FirewallResponse { ip: u32 },
}

impl KadMessage {
    pub fn opcode(&self) -> KadOpcode {
        match self {
            Self::Ping => KadOpcode::Ping,
            Self::Pong { .. } => KadOpcode::Pong,
            Self::FindNode { .. } => KadOpcode::FindNodeRequest,
            Self::FindNodeResponse { .. } => KadOpcode::FindNodeResponse,
            Self::BootstrapRequest => KadOpcode::BootstrapRequest,
            Self::BootstrapResponse { .. } => KadOpcode::BootstrapResponse,
            Self::GetPeers { .. } => KadOpcode::SearchSourceRequest,
            Self::SearchKey { .. } => KadOpcode::SearchKeyRequest,
            Self::SearchNotes { .. } => KadOpcode::SearchNotesRequest,
            Self::GetPeersResponse { .. } => KadOpcode::SearchResponse,
            Self::PublishSource { .. } => KadOpcode::PublishSourceRequest,
            Self::PublishKeyword { .. } => KadOpcode::PublishKeyRequest,
            Self::PublishNotes { .. } => KadOpcode::PublishNotesRequest,
            Self::PublishResponse { .. } => KadOpcode::PublishResponse,
            Self::FirewallRequest { .. } => KadOpcode::FirewallRequest,
            Self::Firewall2Request { .. } => KadOpcode::Firewall2Request,
            Self::FirewallResponse { .. } => KadOpcode::FirewallResponse,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![KAD_PROTOCOL, self.opcode() as u8];
        match self {
            Self::Ping | Self::BootstrapRequest => {}
            Self::Pong { port } => out.extend_from_slice(&port.to_le_bytes()),
            Self::FindNode {
                requested,
                target,
                receiver,
            } => {
                out.push(*requested);
                out.extend_from_slice(&target.0);
                out.extend_from_slice(&receiver.0);
            }
            Self::FindNodeResponse { target, contacts } => {
                out.extend_from_slice(&target.0);
                let count = contacts.len().min(usize::from(u8::MAX));
                out.push(count as u8);
                for contact in contacts.iter().take(count) {
                    contact.write_to(&mut out);
                }
            }
            Self::BootstrapResponse {
                sender_id,
                tcp_port,
                version,
                contacts,
            } => {
                out.extend_from_slice(&sender_id.0);
                out.extend_from_slice(&tcp_port.to_le_bytes());
                out.push(*version);
                let count = contacts.len().min(usize::from(u16::MAX));
                out.extend_from_slice(&(count as u16).to_le_bytes());
                for contact in contacts.iter().take(count) {
                    contact.write_to(&mut out);
                }
            }
            Self::GetPeers { key } => {
                out.extend_from_slice(&key.0);
                out.extend_from_slice(&0u16.to_le_bytes());
                out.extend_from_slice(&0u64.to_le_bytes());
            }
            Self::SearchKey { key } => {
                out.extend_from_slice(&key.0);
                out.extend_from_slice(&0u16.to_le_bytes());
            }
            Self::SearchNotes { key, file_size } => {
                out.extend_from_slice(&key.0);
                out.extend_from_slice(&file_size.to_le_bytes());
            }
            Self::GetPeersResponse {
                sender,
                key,
                values,
            } => {
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&key.0);
                let count = values.len().min(usize::from(u16::MAX));
                out.extend_from_slice(&(count as u16).to_le_bytes());
                for value in values.iter().take(count) {
                    out.extend_from_slice(&value.answer_id().0);
                    write_tag_list(&mut out, &value.tags(true));
                }
            }
            Self::PublishSource {
                key,
                source_id,
                source,
            } => {
                out.extend_from_slice(&key.0);
                out.extend_from_slice(&source_id.0);
                let value = KadValue::Source(*source);
                write_tag_list(&mut out, &value.tags(false));
            }
            Self::PublishKeyword { key, entries } => {
                out.extend_from_slice(&key.0);
                let count = entries.len().min(usize::from(u16::MAX));
                out.extend_from_slice(&(count as u16).to_le_bytes());
                for entry in entries.iter().take(count) {
                    out.extend_from_slice(&entry.file_hash);
                    let value = KadValue::Keyword(entry.clone());
                    write_tag_list(&mut out, &value.tags(false));
                }
            }
            Self::PublishNotes { key, note } => {
                out.extend_from_slice(&key.0);
                out.extend_from_slice(&note.source_id);
                let value = KadValue::Note(note.clone());
                write_tag_list(&mut out, &value.tags(false));
            }
            Self::PublishResponse { key, load } => {
                out.extend_from_slice(&key.0);
                out.push(*load);
            }
            Self::FirewallRequest { tcp_port } => {
                out.extend_from_slice(&tcp_port.to_le_bytes());
            }
            Self::Firewall2Request {
                tcp_port,
                user_hash,
                connect_options,
            } => {
                out.extend_from_slice(&tcp_port.to_le_bytes());
                out.extend_from_slice(user_hash);
                out.push(*connect_options);
            }
            Self::FirewallResponse { ip } => {
                out.extend_from_slice(&ip_to_wire(*ip));
            }
        }
        out
    }

    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 2 {
            return Err(invalid("kad packet shorter than 2 bytes"));
        }
        let opcode = KadOpcode::from_u8(bytes[1])
            .ok_or_else(|| invalid(format!("unknown kad opcode {:#04x}", bytes[1])))?;
        let decompressed;
        let payload: &[u8] = match bytes[0] {
            KAD_PROTOCOL => &bytes[2..],
            KAD_PROTOCOL_COMPRESSED => {
                let mut decoder = ZlibDecoder::new(&bytes[2..]).take(MAX_PACKED_SIZE + 1);
                let mut buffer = Vec::new();
                decoder.read_to_end(&mut buffer)?;
                if buffer.len() as u64 > MAX_PACKED_SIZE {
                    return Err(invalid("packed kad packet exceeds maximum size"));
                }
                decompressed = buffer;
                &decompressed
            }
            other => {
                return Err(invalid(format!(
                    "unexpected kad protocol byte {other:#04x}"
                )))
            }
        };
        let mut reader = Reader::new(payload);
        let message = match opcode {
            KadOpcode::Ping => {
                if reader.remaining() != 0 {
                    return Err(invalid("Kad Ping payload must be empty"));
                }
                Self::Ping
            }
            KadOpcode::Pong => {
                let port = reader.read_u16_le()?;
                if reader.remaining() != 0 {
                    return Err(invalid("Kad Pong payload must be 2 bytes"));
                }
                Self::Pong { port }
            }
            KadOpcode::BootstrapRequest => {
                if reader.remaining() != 0 {
                    return Err(invalid("Kad BootstrapRequest payload must be empty"));
                }
                Self::BootstrapRequest
            }
            KadOpcode::BootstrapResponse => {
                let sender_id = read_id(&mut reader)?;
                let tcp_port = reader.read_u16_le()?;
                let version = reader.read_u8()?;
                let count = reader.read_u16_le()? as usize;
                let contacts = read_contacts(&mut reader, count)?;
                require_empty(&reader, "BootstrapResponse")?;
                Self::BootstrapResponse {
                    sender_id,
                    tcp_port,
                    version,
                    contacts,
                }
            }
            KadOpcode::FindNodeRequest => {
                let requested = reader.read_u8()?;
                if requested & 0x1F == 0 {
                    return Err(invalid("Kad FindNode requested count is zero"));
                }
                let target = read_id(&mut reader)?;
                let receiver = read_id(&mut reader)?;
                require_empty(&reader, "FindNode")?;
                Self::FindNode {
                    requested,
                    target,
                    receiver,
                }
            }
            KadOpcode::FindNodeResponse => {
                let target = read_id(&mut reader)?;
                let count = reader.read_u8()? as usize;
                let contacts = read_contacts(&mut reader, count)?;
                require_empty(&reader, "FindNodeResponse")?;
                Self::FindNodeResponse { target, contacts }
            }
            KadOpcode::SearchSourceRequest => {
                let key = read_id(&mut reader)?;
                let _start = reader.read_u16_le()?;
                let _file_size = if reader.remaining() >= 8 {
                    reader.read_u64_le()?
                } else {
                    0
                };
                if reader.remaining() != 0 {
                    return Err(invalid("SearchSourceRequest has trailing bytes"));
                }
                Self::GetPeers { key }
            }
            KadOpcode::SearchKeyRequest => {
                let key = read_id(&mut reader)?;
                let _start = reader.read_u16_le()?;
                // Optional restrictive search tree bytes are ignored.
                Self::SearchKey { key }
            }
            KadOpcode::SearchNotesRequest => {
                let key = read_id(&mut reader)?;
                let file_size = reader.read_u64_le()?;
                require_empty(&reader, "SearchNotes")?;
                Self::SearchNotes { key, file_size }
            }
            KadOpcode::SearchResponse => {
                let sender = read_id(&mut reader)?;
                let key = read_id(&mut reader)?;
                let count = reader.read_u16_le()? as usize;
                if count > MAX_SEARCH_VALUES {
                    return Err(invalid("too many values in Kad search response"));
                }
                let mut values = Vec::new();
                for _ in 0..count {
                    let answer_id = read_id(&mut reader)?;
                    let tags = read_tag_list(&mut reader)?;
                    if let Some(value) = KadValue::from_tags(answer_id, &tags, 0) {
                        values.push(value);
                    }
                }
                require_empty(&reader, "SearchResponse")?;
                Self::GetPeersResponse {
                    sender,
                    key,
                    values,
                }
            }
            KadOpcode::PublishSourceRequest => {
                let key = read_id(&mut reader)?;
                let source_id = read_id(&mut reader)?;
                let tags = read_tag_list(&mut reader)?;
                require_empty(&reader, "PublishSource")?;
                let Some(KadValue::Source(source)) = KadValue::from_tags(source_id, &tags, 0)
                else {
                    return Err(invalid("PublishSource tags do not describe a source"));
                };
                Self::PublishSource {
                    key,
                    source_id,
                    source,
                }
            }
            KadOpcode::PublishKeyRequest => {
                let key = read_id(&mut reader)?;
                let count = reader.read_u16_le()? as usize;
                if count > 1_000 {
                    return Err(invalid("too many keyword entries in publish"));
                }
                let mut entries = Vec::with_capacity(count);
                for _ in 0..count {
                    let answer_id = read_id(&mut reader)?;
                    let tags = read_tag_list(&mut reader)?;
                    let Some(KadValue::Keyword(keyword)) = KadValue::from_tags(answer_id, &tags, 0)
                    else {
                        return Err(invalid("PublishKeyword entry has invalid tags"));
                    };
                    entries.push(keyword);
                }
                require_empty(&reader, "PublishKeyword")?;
                Self::PublishKeyword { key, entries }
            }
            KadOpcode::PublishNotesRequest => {
                let key = read_id(&mut reader)?;
                let source_id = read_id(&mut reader)?;
                let tags = read_tag_list(&mut reader)?;
                require_empty(&reader, "PublishNotes")?;
                let Some(KadValue::Note(mut note)) = KadValue::from_tags(source_id, &tags, 0)
                else {
                    return Err(invalid("PublishNotes tags do not describe a note"));
                };
                note.source_id = source_id.0;
                Self::PublishNotes { key, note }
            }
            KadOpcode::PublishResponse => {
                let key = read_id(&mut reader)?;
                let load = if reader.remaining() > 0 {
                    reader.read_u8()?
                } else {
                    0
                };
                require_empty(&reader, "PublishResponse")?;
                Self::PublishResponse { key, load }
            }
            KadOpcode::FirewallRequest => {
                let tcp_port = reader.read_u16_le()?;
                require_empty(&reader, "FirewallRequest")?;
                Self::FirewallRequest { tcp_port }
            }
            KadOpcode::Firewall2Request => {
                let tcp_port = reader.read_u16_le()?;
                let user_hash = reader.read_array::<16>()?;
                let connect_options = reader.read_u8()?;
                Self::Firewall2Request {
                    tcp_port,
                    user_hash,
                    connect_options,
                }
            }
            KadOpcode::FirewallResponse => {
                let ip = ip_from_wire(reader.read_array::<4>()?);
                require_empty(&reader, "FirewallResponse")?;
                Self::FirewallResponse { ip }
            }
        };
        Ok(message)
    }
}

fn read_id(reader: &mut Reader<'_>) -> io::Result<NodeId> {
    Ok(NodeId(reader.read_array::<16>()?))
}

fn read_contacts(reader: &mut Reader<'_>, count: usize) -> io::Result<Vec<KadContact>> {
    if count > MAX_CONTACTS {
        return Err(invalid("too many contacts in kad packet"));
    }
    let mut contacts = Vec::with_capacity(count);
    for _ in 0..count {
        contacts.push(KadContact::read_from(reader)?);
    }
    Ok(contacts)
}

fn require_empty(reader: &Reader<'_>, name: &str) -> io::Result<()> {
    if reader.remaining() != 0 {
        return Err(invalid(format!("{name} has trailing bytes")));
    }
    Ok(())
}

/// UDP targets to send [`KadMessage::BootstrapRequest`] datagrams to.
pub fn bootstrap_targets(contacts: &[KadContact]) -> Vec<std::net::SocketAddr> {
    contacts.iter().map(KadContact::socket_addr).collect()
}

/// Seeds `table` with every contact in `contacts`.
pub fn seed_routing_table(table: &mut RoutingTable, contacts: &[KadContact], now: u64) {
    for contact in contacts {
        table.add(contact.to_node(now));
    }
}

/// Contacts in `table` closest to `target`.
pub fn closest_contacts(table: &RoutingTable, target: &NodeId, count: usize) -> Vec<KadContact> {
    table
        .closest(target, usize::MAX)
        .into_iter()
        .filter_map(|node| {
            Some(KadContact::new(
                node.id,
                node.ip?,
                node.udp_port?,
                node.tcp_port?,
                node.version?,
            ))
        })
        .take(count)
        .collect()
}

/// Builds a search response for `key` from the local store.
pub fn handle_search_key(store: &ValueStore, sender: NodeId, key: &NodeId) -> KadMessage {
    KadMessage::GetPeersResponse {
        sender,
        key: *key,
        values: store.get(key).to_vec(),
    }
}

/// Builds a notes search response for `key`, optionally filtering to a
/// known file size.
pub fn handle_search_notes(
    store: &ValueStore,
    sender: NodeId,
    key: &NodeId,
    file_size: u64,
) -> KadMessage {
    let values = store
        .get(key)
        .iter()
        .filter(|value| match value {
            KadValue::Note(note) => file_size == 0 || note.size == 0 || note.size == file_size,
            _ => false,
        })
        .cloned()
        .collect();
    KadMessage::GetPeersResponse {
        sender,
        key: *key,
        values,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::{KadKeyword, KadSource, KadValue};

    fn id(byte: u8) -> NodeId {
        NodeId([byte; 16])
    }

    fn contact(byte: u8, ip: [u8; 4], udp_port: u16) -> KadContact {
        KadContact::new(
            id(byte),
            u32::from_le_bytes(ip),
            udp_port,
            udp_port + 1000,
            8,
        )
    }

    #[test]
    fn ping_pong_and_bootstrap_requests_exact_bytes() {
        assert_eq!(KadMessage::Ping.to_bytes(), vec![0xE4, 0x60]);
        assert_eq!(KadMessage::parse(&[0xE4, 0x60]).unwrap(), KadMessage::Ping);
        assert!(KadMessage::parse(&[0xE4, 0x60, 0]).is_err());

        let pong = KadMessage::Pong { port: 4672 };
        assert_eq!(pong.to_bytes(), vec![0xE4, 0x61, 0x40, 0x12]);
        assert_eq!(KadMessage::parse(&pong.to_bytes()).unwrap(), pong);

        let bootstrap = KadMessage::BootstrapRequest;
        assert_eq!(bootstrap.to_bytes(), vec![0xE4, 0x01]);
        assert_eq!(KadMessage::parse(&bootstrap.to_bytes()).unwrap(), bootstrap);
        assert!(KadMessage::parse(&[0xE4, 0x01, 0]).is_err());
    }

    #[test]
    fn bootstrap_response_real_layout() {
        let message = KadMessage::BootstrapResponse {
            sender_id: id(0xAA),
            tcp_port: 4662,
            version: 8,
            contacts: vec![contact(0x01, [192, 168, 0, 7], 4672)],
        };
        let bytes = message.to_bytes();
        assert_eq!(&bytes[..2], &[0xE4, 0x09]);
        assert_eq!(&bytes[2..18], &[0xAA; 16]);
        assert_eq!(&bytes[18..20], &4662u16.to_le_bytes());
        assert_eq!(bytes[20], 8);
        assert_eq!(&bytes[21..23], &1u16.to_le_bytes());
        // ip wire bytes are the reverse of dotted octets
        assert_eq!(&bytes[23 + 16..23 + 20], &[7, 0, 168, 192]);
        assert_eq!(&bytes[23 + 20..23 + 22], &4672u16.to_le_bytes());
        assert_eq!(bytes.len(), 2 + 16 + 2 + 1 + 2 + CONTACT_SIZE);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), message);
        let response = match KadMessage::parse(&bytes).unwrap() {
            KadMessage::BootstrapResponse { contacts, .. } => contacts,
            _ => unreachable!(),
        };
        assert_eq!(response[0].socket_addr().to_string(), "192.168.0.7:4672");
    }

    #[test]
    fn find_node_request_and_response_wire() {
        let request = KadMessage::FindNode {
            requested: KAD_REQUEST_FIND_NODE,
            target: id(0xBB),
            receiver: id(0xCC),
        };
        let bytes = request.to_bytes();
        assert_eq!(&bytes[..2], &[0xE4, 0x21]);
        assert_eq!(bytes[2], 0x0B);
        assert_eq!(&bytes[3..19], &[0xBB; 16]);
        assert_eq!(&bytes[19..35], &[0xCC; 16]);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), request);

        let response = KadMessage::FindNodeResponse {
            target: id(0xBB),
            contacts: vec![contact(0x01, [10, 0, 0, 1], 4672)],
        };
        let bytes = response.to_bytes();
        assert_eq!(&bytes[..2], &[0xE4, 0x29]);
        assert_eq!(&bytes[2..18], &[0xBB; 16]);
        assert_eq!(bytes[18], 1);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), response);
    }

    #[test]
    fn parses_bootstrap_fixture_zlib_and_contacts() {
        let bytes = include_bytes!("../tests/fixtures/bootstrap_response_zlib.bin");
        let message = KadMessage::parse(bytes).unwrap();
        let KadMessage::BootstrapResponse {
            sender_id,
            tcp_port,
            version,
            contacts,
        } = message
        else {
            panic!("expected BootstrapResponse");
        };
        assert_eq!(sender_id, id(0xAA));
        assert_eq!(tcp_port, 4662);
        assert_eq!(version, 8);
        assert_eq!(contacts.len(), 2);
        assert_eq!(contacts[0].id, id(0x01));
        assert_eq!(contacts[0].socket_addr().to_string(), "192.168.0.7:4672");
        assert_eq!(contacts[0].tcp_port, 4662);
        assert_eq!(contacts[0].version, 8);
        assert_eq!(contacts[1].id, id(0x02));
        assert_eq!(contacts[1].socket_addr().to_string(), "10.0.0.5:15000");
        assert_eq!(contacts[1].tcp_port, 15001);
        assert_eq!(contacts[1].version, 9);
    }

    #[test]
    fn parses_search_response_fixture_tag_lists() {
        let bytes = include_bytes!("../tests/fixtures/search_response.bin");
        let message = KadMessage::parse(bytes).unwrap();
        let KadMessage::GetPeersResponse {
            sender,
            key,
            values,
        } = message
        else {
            panic!("expected GetPeersResponse");
        };
        assert_eq!(sender, id(0xAA));
        assert_eq!(key, id(0xBB));
        assert_eq!(values.len(), 2);
        assert_eq!(
            values[0],
            KadValue::Keyword(KadKeyword::new([0x11; 16], "ubuntu.iso", 4096))
        );
        assert_eq!(
            values[1],
            KadValue::Source(KadSource::new(
                u32::from_le_bytes([192, 168, 0, 9]),
                4672,
                4662,
            ))
        );
        if let KadValue::Source(source) = &values[1] {
            assert_eq!(source.socket_addr().to_string(), "192.168.0.9:4672");
        }
    }

    #[test]
    fn parses_firewall_fixture_and_rejects_oversized_or_truncated_frames() {
        use flate2::write::ZlibEncoder;
        use flate2::Compression;
        use std::io::Write;

        let firewall = include_bytes!("../tests/fixtures/firewall_response.bin");
        let KadMessage::FirewallResponse { ip } = KadMessage::parse(firewall).unwrap() else {
            panic!("expected FirewallResponse");
        };
        assert_eq!(
            std::net::Ipv4Addr::from(ip.to_le_bytes()).to_string(),
            "91.116.161.248"
        );

        // Truncated compressed bootstrap response.
        let boot = include_bytes!("../tests/fixtures/bootstrap_response_zlib.bin");
        assert!(KadMessage::parse(&boot[..boot.len() - 1]).is_err());

        // Compressed frame expanding past the 1 MB cap.
        let huge = vec![0u8; (MAX_PACKED_SIZE as usize) + 1024];
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&huge).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut bomb = vec![0xE5, 0x09];
        bomb.extend_from_slice(&compressed);
        let error = KadMessage::parse(&bomb).unwrap_err();
        assert!(error.to_string().contains("maximum size"));

        // Search response announcing more than MAX_SEARCH_VALUES entries.
        let mut huge_count = vec![0xE4, 0x3B];
        huge_count.extend_from_slice(&[0u8; 32]);
        huge_count.extend_from_slice(&((MAX_SEARCH_VALUES as u16) + 1).to_le_bytes());
        assert!(KadMessage::parse(&huge_count).is_err());
    }

    #[test]
    fn firewall_wire_matches_amule() {
        let req = KadMessage::FirewallRequest { tcp_port: 4662 };
        assert_eq!(req.to_bytes(), vec![0xE4, 0x50, 0x36, 0x12]);
        assert_eq!(KadMessage::parse(&req.to_bytes()).unwrap(), req);

        let req2 = KadMessage::Firewall2Request {
            tcp_port: 4662,
            user_hash: [0x5A; 16],
            connect_options: 3,
        };
        assert_eq!(KadMessage::parse(&req2.to_bytes()).unwrap(), req2);

        // Real packet captured from a public node: e4 58 f8 a1 74 5b
        // reports our external IP 91.116.161.248.
        let response = KadMessage::parse(&[0xE4, 0x58, 0xF8, 0xA1, 0x74, 0x5B]).unwrap();
        let KadMessage::FirewallResponse { ip } = response else {
            panic!("expected firewall response");
        };
        assert_eq!(
            std::net::Ipv4Addr::from(ip.to_le_bytes()).to_string(),
            "91.116.161.248"
        );
        assert_eq!(
            KadMessage::FirewallResponse { ip }.to_bytes(),
            vec![0xE4, 0x58, 0xF8, 0xA1, 0x74, 0x5B]
        );
        assert!(KadMessage::parse(&[0xE4, 0x58, 1, 2, 3]).is_err());
    }

    #[test]
    fn search_keys_requests_and_response_tag_lists() {
        let source = KadValue::Source(KadSource::new(
            u32::from_le_bytes([192, 168, 0, 9]),
            4672,
            4662,
        ));
        let keyword = KadValue::Keyword(KadKeyword::new([0x42; 16], "keyword.bin", 4096));
        let response = KadMessage::GetPeersResponse {
            sender: id(0xAA),
            key: id(0xBB),
            values: vec![source, keyword],
        };
        let bytes = response.to_bytes();
        assert_eq!(&bytes[..2], &[0xE4, 0x3B]);
        assert_eq!(&bytes[2..18], &[0xAA; 16]);
        assert_eq!(&bytes[18..34], &[0xBB; 16]);
        assert_eq!(&bytes[34..36], &2u16.to_le_bytes());
        // keyword entry carries its file hash as answer id
        let parsed = KadMessage::parse(&bytes).unwrap();
        assert_eq!(parsed, response);

        let source_req = KadMessage::GetPeers { key: id(0xBB) };
        let bytes = source_req.to_bytes();
        assert_eq!(bytes.len(), 2 + 16 + 2 + 8);
        assert_eq!(&bytes[..2], &[0xE4, 0x34]);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), source_req);

        let key_req = KadMessage::SearchKey { key: id(0xBB) };
        let bytes = key_req.to_bytes();
        assert_eq!(bytes.len(), 2 + 16 + 2);
        assert_eq!(&bytes[..2], &[0xE4, 0x33]);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), key_req);
    }

    #[test]
    fn publish_source_keyword_and_response_wire() {
        let source = KadSource::new(0, 4672, 4662);
        let source_msg = KadMessage::PublishSource {
            key: id(0xBB),
            source_id: id(0x44),
            source,
        };
        let parsed = KadMessage::parse(&source_msg.to_bytes()).unwrap();
        assert_eq!(parsed, source_msg);

        let keyword = KadKeyword::new([0x42; 16], "keyword.bin", 4096);
        let keyword_msg = KadMessage::PublishKeyword {
            key: id(0xCC),
            entries: vec![keyword.clone()],
        };
        let bytes = keyword_msg.to_bytes();
        assert_eq!(&bytes[..2], &[0xE4, 0x43]);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), keyword_msg);

        let response = KadMessage::PublishResponse {
            key: id(0xCC),
            load: 0,
        };
        let bytes = response.to_bytes();
        assert_eq!(&bytes[..2], &[0xE4, 0x4B]);
        assert_eq!(bytes.len(), 2 + 16 + 1);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), response);
    }

    #[test]
    fn packed_zlib_payload_is_decoded() {
        use flate2::write::ZlibEncoder;
        use flate2::Compression;
        use std::io::Write;

        // A real compressed bootstrap response has e5 09 + zlib(payload).
        let payload = {
            let message = KadMessage::BootstrapResponse {
                sender_id: id(0xAA),
                tcp_port: 4662,
                version: 8,
                contacts: vec![],
            };
            message.to_bytes()[2..].to_vec()
        };
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&payload).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut packet = vec![0xE5, 0x09];
        packet.extend_from_slice(&compressed);
        let parsed = KadMessage::parse(&packet).unwrap();
        assert_eq!(
            parsed,
            KadMessage::BootstrapResponse {
                sender_id: id(0xAA),
                tcp_port: 4662,
                version: 8,
                contacts: vec![],
            }
        );
    }

    #[test]
    fn parse_rejects_garbage_and_truncation() {
        assert!(KadMessage::parse(&[]).is_err());
        assert!(KadMessage::parse(&[0xE4]).is_err());
        assert!(KadMessage::parse(&[0xE3, 0x60]).is_err());
        assert!(KadMessage::parse(&[0xE4, 0xFF]).is_err());
        assert!(KadMessage::parse(&[0xE4, 0x21, 0, 0]).is_err());
        assert!(KadMessage::parse(&[0xE4, 0x29, 1]).is_err());
        assert!(KadMessage::parse(&[0xE4, 0x4B, 0]).is_err());
    }

    #[test]
    fn random_malformed_kad_packets_never_panic() {
        let mut state = 0xCAFE_BABEu32;
        for first in [KAD_PROTOCOL, KAD_PROTOCOL_COMPRESSED, 0, 0xFF] {
            for length in 0..96u32 {
                for _ in 0..6 {
                    let mut bytes = Vec::with_capacity(length as usize);
                    bytes.push(first);
                    for _ in 1..length {
                        state ^= state << 13;
                        state ^= state >> 17;
                        state ^= state << 5;
                        bytes.push(state as u8);
                    }
                    let _ = KadMessage::parse(&bytes);
                }
            }
        }
    }

    #[test]
    fn find_node_response_clamps_contact_count() {
        let message = KadMessage::FindNodeResponse {
            target: id(0x11),
            contacts: (0..300u32)
                .map(|i| contact(i as u8, [192, 168, 0, i as u8], 4672))
                .collect(),
        };
        let encoded = message.to_bytes();
        let parsed = KadMessage::parse(&encoded).unwrap();
        match parsed {
            KadMessage::FindNodeResponse { contacts, .. } => assert_eq!(contacts.len(), 255),
            other => panic!("unexpected message: {other:?}"),
        }
    }
}
