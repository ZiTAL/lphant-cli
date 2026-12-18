//! Kademlia UDP messages: `Ping`/`Pong`, `FindNode`, bootstrap, and
//! (T10) `GetPeers`/`Publish`/`Store` with their stored values.
//!
//! Wire layout: `protocol:u8, opcode:u8, payload`, with no eDonkey packet
//! header (Kad packets are protocol + opcode + data). The protocol byte is
//! `0xE4` (`OP_KADEMLIAHEADER` in eMule/aMule Kad2) and the ping/pong and
//! bootstrap opcodes keep their Kad2 values. Contact entries follow the
//! Kad2 layout (`id, ip, udp_port, tcp_port, version`) with little-endian
//! fields, as elsewhere in `engine/`.
//!
//! GetPeers is the Kad2 source search (`KADEMLIA2_SEARCH_SOURCE_REQ`
//! 0x34, answered by `KADEMLIA2_SEARCH_RES` 0x3B): ask for the sources
//! published under a file key, and also learn the closest contacts.
//! SearchKey is the Kad2 keyword search (`KADEMLIA2_SEARCH_KEY_REQ`
//! 0x33): ask for the [`KadValue::Keyword`] values published under a
//! keyword hash, answered by the same `KADEMLIA2_SEARCH_RES` (0x3B)
//! response layout as a source search.
//! Publish is `KADEMLIA2_PUBLISH_KEY_REQ` (0x43) or
//! `KADEMLIA2_PUBLISH_SOURCE_REQ` (0x44) depending on the value kind,
//! answered by `KADEMLIA2_PUBLISH_RES` (0x4B). Store is not a Kad2
//! opcode of its own: it is request type `KADEMLIA_STORE` (0x04) inside
//! the generic `KADEMLIA2_REQ` (0x21) packet, so [`KadMessage::Store`]
//! rides on opcode 0x21 with the type byte first. The T9 `FindNode`
//! model on the same opcode omits that type byte, so the parser
//! disambiguates by length (FindNode payloads are exactly two ids).
//!
//! Model note: eMule Kad2 uses 128-bit node ids; this crate already models
//! nodes with the 128-bit [`NodeId`], so ids serialize as 16 bytes here.
//! UDP obfuscation and the packed protocol (`0xE5`) are out of scope.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use crate::id::NodeId;
use crate::routing::{Node, RoutingTable};
use crate::values::{KadSource, KadValue, ValueStore};

/// Protocol byte of every (unpacked) Kad packet.
pub const KAD_PROTOCOL: u8 = 0xE4;

/// Serialized size of a [`NodeId`] on the wire.
const ID_SIZE: usize = 16;
/// Serialized size of a [`KadContact`]: id + ip + udp + tcp + version.
pub const CONTACT_SIZE: usize = ID_SIZE + 4 + 2 + 2 + 1;

/// Request types inside the generic `KADEMLIA2_REQ` (0x21) packet
/// (`KADEMLIA_FIND_VALUE` / `KADEMLIA_STORE` / `KADEMLIA_FIND_NODE`
/// in eMule's `opcodes.h`).
pub const KAD_REQUEST_FIND_VALUE: u8 = 0x02;
/// Store a published value at the receiving node.
pub const KAD_REQUEST_STORE: u8 = 0x04;
/// Ask the receiving node for the nodes closest to the target.
pub const KAD_REQUEST_FIND_NODE: u8 = 0x0B;

/// Kad message opcodes (second byte of every packet).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KadOpcode {
    BootstrapRequest = 0x01,
    BootstrapResponse = 0x09,
    FindNodeRequest = 0x21,
    FindNodeResponse = 0x29,
    /// `KADEMLIA2_SEARCH_KEY_REQ`: search values under a keyword hash.
    SearchKeyRequest = 0x33,
    /// `KADEMLIA2_SEARCH_SOURCE_REQ`: get the sources for a key.
    SearchSourceRequest = 0x34,
    /// `KADEMLIA2_SEARCH_RES`: answer to a source or keyword search.
    SearchResponse = 0x3B,
    /// `KADEMLIA2_PUBLISH_KEY_REQ`: publish a file under a keyword.
    PublishKeyRequest = 0x43,
    /// `KADEMLIA2_PUBLISH_SOURCE_REQ`: publish self as a source.
    PublishSourceRequest = 0x44,
    /// `KADEMLIA2_PUBLISH_RES`: value accepted under a key.
    PublishResponse = 0x4B,
    /// `KADEMLIA_FIREWALLED_REQ`: ask the peer to report our external IP.
    FirewallRequest = 0x50,
    /// `KADEMLIA_FIREWALLED_RES`: external IP observed by the peer.
    FirewallResponse = 0x51,
    /// `KADEMLIA_FIREWALLED2_REQ`: Kad2 firewall request with user hash.
    Firewall2Request = 0x53,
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
            0x3B => Self::SearchResponse,
            0x43 => Self::PublishKeyRequest,
            0x44 => Self::PublishSourceRequest,
            0x4B => Self::PublishResponse,
            0x50 => Self::FirewallRequest,
            0x51 => Self::FirewallResponse,
            0x53 => Self::Firewall2Request,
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
    /// IPv4 address as a [`u32`] in little-endian wire order (the same
    /// convention as eDonkey server/source ips in this workspace).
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

    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::from(self.ip.to_le_bytes()),
            self.udp_port,
        ))
    }

    pub fn to_node(&self, last_seen: u64) -> Node {
        Node::with_contact(
            self.id,
            self.ip,
            self.udp_port,
            self.tcp_port,
            self.version,
            last_seen,
        )
    }

    /// This contact as a published source value.
    pub fn to_source(&self) -> KadSource {
        KadSource::new(self.ip, self.udp_port, self.tcp_port)
    }

    fn write_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.id.0);
        out.extend_from_slice(&self.ip.to_le_bytes());
        out.extend_from_slice(&self.udp_port.to_le_bytes());
        out.extend_from_slice(&self.tcp_port.to_le_bytes());
        out.push(self.version);
    }

    fn read_from(bytes: &[u8]) -> Self {
        debug_assert_eq!(bytes.len(), CONTACT_SIZE);
        let mut id = [0u8; ID_SIZE];
        id.copy_from_slice(&bytes[..ID_SIZE]);
        Self {
            id: NodeId(id),
            ip: u32::from_le_bytes(bytes[ID_SIZE..ID_SIZE + 4].try_into().unwrap()),
            udp_port: u16::from_le_bytes(bytes[ID_SIZE + 4..ID_SIZE + 6].try_into().unwrap()),
            tcp_port: u16::from_le_bytes(bytes[ID_SIZE + 6..ID_SIZE + 8].try_into().unwrap()),
            version: bytes[ID_SIZE + 8],
        }
    }
}

/// A Kad message ready to send as a single UDP datagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KadMessage {
    /// Ask a node whether it is alive; the answer is [`KadMessage::Pong`].
    Ping { sender: NodeId },
    /// Answer to a [`KadMessage::Ping`], carrying the replier's own id.
    Pong { sender: NodeId },
    /// Ask the receiving node for the nodes closest to `target`.
    FindNode { sender: NodeId, target: NodeId },
    /// Answer to [`KadMessage::FindNode`]: contacts closest to `target`.
    FindNodeResponse {
        target: NodeId,
        contacts: Vec<KadContact>,
    },
    /// Ask a seed node for contacts to bootstrap from.
    BootstrapRequest { sender: NodeId },
    /// Answer to [`KadMessage::BootstrapRequest`]: the replier (`sender`)
    /// plus the contacts it knows.
    BootstrapResponse {
        sender: KadContact,
        contacts: Vec<KadContact>,
    },
    /// Ask a node for the values published under `key` (the sources of
    /// a file hash in Kad2 terms). The answer is
    /// [`KadMessage::GetPeersResponse`].
    GetPeers { sender: NodeId, key: NodeId },
    /// Ask a node for the values published under `key` (a keyword
    /// hash in Kad2 terms, `KADEMLIA2_SEARCH_KEY_REQ`). The answer is
    /// the same `KADEMLIA2_SEARCH_RES` layout as a source search:
    /// [`KadMessage::GetPeersResponse`].
    SearchKey { sender: NodeId, key: NodeId },
    /// Answer to [`KadMessage::GetPeers`] or [`KadMessage::SearchKey`]:
    /// the replier, the stored values for `key`, and the contacts closest
    /// to `key` it knows.
    GetPeersResponse {
        sender: NodeId,
        key: NodeId,
        values: Vec<KadValue>,
        contacts: Vec<KadContact>,
    },
    /// Publish `value` under `key` at the receiving node. The opcode
    /// follows the value kind: source values use 0x44, keywords 0x43.
    Publish {
        sender: NodeId,
        key: NodeId,
        value: KadValue,
    },
    /// Answer to [`KadMessage::Publish`]: `sender` accepted a value
    /// under `key`.
    PublishResponse { sender: NodeId, key: NodeId },
    /// Store `value` under `key` at the receiving node (generic
    /// request type [`KAD_REQUEST_STORE`] on opcode 0x21).
    Store {
        sender: NodeId,
        key: NodeId,
        value: KadValue,
    },
    /// Kad1/Kad2 UDP firewall probe: ask the peer to report the external
    /// IP it sees for us. The payload is our TCP port.
    FirewallRequest { tcp_port: u16 },
    /// Kad2 firewall probe with the user hash and connection options.
    Firewall2Request {
        tcp_port: u16,
        user_hash: [u8; 16],
        connect_options: u8,
    },
    /// Answer to a firewall probe: our external IPv4 in little-endian
    /// wire order.
    FirewallResponse { ip: u32 },
}

impl KadMessage {
    /// Opcode byte this message is sent with. `Publish` follows its
    /// value kind and `Store` shares the generic-request opcode with
    /// `FindNode` (see the module note).
    pub fn opcode(&self) -> KadOpcode {
        match self {
            Self::Ping { .. } => KadOpcode::Ping,
            Self::Pong { .. } => KadOpcode::Pong,
            Self::FindNode { .. } | Self::Store { .. } => KadOpcode::FindNodeRequest,
            Self::FindNodeResponse { .. } => KadOpcode::FindNodeResponse,
            Self::BootstrapRequest { .. } => KadOpcode::BootstrapRequest,
            Self::BootstrapResponse { .. } => KadOpcode::BootstrapResponse,
            Self::GetPeers { .. } => KadOpcode::SearchSourceRequest,
            Self::SearchKey { .. } => KadOpcode::SearchKeyRequest,
            Self::GetPeersResponse { .. } => KadOpcode::SearchResponse,
            Self::Publish {
                value: KadValue::Source(_),
                ..
            } => KadOpcode::PublishSourceRequest,
            Self::Publish {
                value: KadValue::Keyword(_),
                ..
            } => KadOpcode::PublishKeyRequest,
            Self::PublishResponse { .. } => KadOpcode::PublishResponse,
            Self::FirewallRequest { .. } => KadOpcode::FirewallRequest,
            Self::Firewall2Request { .. } => KadOpcode::Firewall2Request,
            Self::FirewallResponse { .. } => KadOpcode::FirewallResponse,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![KAD_PROTOCOL];
        match self {
            Self::Ping { sender } => {
                out.push(KadOpcode::Ping as u8);
                out.extend_from_slice(&sender.0);
            }
            Self::Pong { sender } => {
                out.push(KadOpcode::Pong as u8);
                out.extend_from_slice(&sender.0);
            }
            Self::FindNode { sender, target } => {
                out.push(KadOpcode::FindNodeRequest as u8);
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&target.0);
            }
            Self::FindNodeResponse { target, contacts } => {
                out.push(KadOpcode::FindNodeResponse as u8);
                out.extend_from_slice(&target.0);
                out.push(
                    u8::try_from(contacts.len()).expect("too many contacts in FindNodeResponse"),
                );
                for contact in contacts {
                    contact.write_to(&mut out);
                }
            }
            Self::BootstrapRequest { sender } => {
                out.push(KadOpcode::BootstrapRequest as u8);
                out.extend_from_slice(&sender.0);
            }
            Self::BootstrapResponse { sender, contacts } => {
                out.push(KadOpcode::BootstrapResponse as u8);
                sender.write_to(&mut out);
                out.extend_from_slice(
                    &u16::try_from(contacts.len())
                        .expect("too many contacts in BootstrapResponse")
                        .to_le_bytes(),
                );
                for contact in contacts {
                    contact.write_to(&mut out);
                }
            }
            Self::GetPeers { sender, key } => {
                out.push(KadOpcode::SearchSourceRequest as u8);
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&key.0);
            }
            Self::SearchKey { sender, key } => {
                out.push(KadOpcode::SearchKeyRequest as u8);
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&key.0);
            }
            Self::GetPeersResponse {
                sender,
                key,
                values,
                contacts,
            } => {
                out.push(KadOpcode::SearchResponse as u8);
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&key.0);
                out.extend_from_slice(
                    &u16::try_from(values.len())
                        .expect("too many values in GetPeersResponse")
                        .to_le_bytes(),
                );
                for value in values {
                    value.write_to(&mut out);
                }
                out.push(
                    u8::try_from(contacts.len()).expect("too many contacts in GetPeersResponse"),
                );
                for contact in contacts {
                    contact.write_to(&mut out);
                }
            }
            Self::Publish { sender, key, value } => {
                out.push(self.opcode() as u8);
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&key.0);
                value.write_to(&mut out);
            }
            Self::PublishResponse { sender, key } => {
                out.push(KadOpcode::PublishResponse as u8);
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&key.0);
            }
            Self::FirewallRequest { tcp_port } => {
                out.push(KadOpcode::FirewallRequest as u8);
                out.extend_from_slice(&tcp_port.to_le_bytes());
            }
            Self::Firewall2Request {
                tcp_port,
                user_hash,
                connect_options,
            } => {
                out.push(KadOpcode::Firewall2Request as u8);
                out.extend_from_slice(&tcp_port.to_le_bytes());
                out.extend_from_slice(user_hash);
                out.push(*connect_options);
            }
            Self::FirewallResponse { ip } => {
                out.push(KadOpcode::FirewallResponse as u8);
                out.extend_from_slice(&ip.to_le_bytes());
            }
            Self::Store { sender, key, value } => {
                out.push(KadOpcode::FindNodeRequest as u8);
                out.push(KAD_REQUEST_STORE);
                out.extend_from_slice(&sender.0);
                out.extend_from_slice(&key.0);
                value.write_to(&mut out);
            }
        }
        out
    }

    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 2 {
            return Err(invalid("kad packet shorter than 2 bytes"));
        }
        if bytes[0] != KAD_PROTOCOL {
            return Err(invalid(format!(
                "unexpected kad protocol byte {:#04x}",
                bytes[0]
            )));
        }
        let opcode = KadOpcode::from_u8(bytes[1])
            .ok_or_else(|| invalid(format!("unknown kad opcode {:#04x}", bytes[1])))?;
        let payload = &bytes[2..];

        Ok(match opcode {
            KadOpcode::Ping => Self::Ping {
                sender: read_id(payload)?,
            },
            KadOpcode::Pong => Self::Pong {
                sender: read_id(payload)?,
            },
            KadOpcode::BootstrapRequest => Self::BootstrapRequest {
                sender: read_id(payload)?,
            },
            KadOpcode::FindNodeRequest => {
                // Opcode 0x21 is shared with Store (type byte 0x04
                // first). The T9 FindNode layout is exactly two ids,
                // which disambiguates the two (see module note).
                if payload.len() == 2 * ID_SIZE {
                    Self::FindNode {
                        sender: NodeId(payload[..ID_SIZE].try_into().unwrap()),
                        target: NodeId(payload[ID_SIZE..].try_into().unwrap()),
                    }
                } else if payload.first() == Some(&KAD_REQUEST_STORE) {
                    let (sender, key, value) = read_sender_key_value(payload, 1)?;
                    Self::Store { sender, key, value }
                } else {
                    return Err(invalid(format!(
                        "FindNode payload must be {} bytes, got {}",
                        2 * ID_SIZE,
                        payload.len()
                    )));
                }
            }
            KadOpcode::FindNodeResponse => {
                if payload.len() < ID_SIZE + 1 {
                    return Err(invalid("FindNodeResponse shorter than target + count"));
                }
                let count = payload[ID_SIZE] as usize;
                Self::FindNodeResponse {
                    target: NodeId(payload[..ID_SIZE].try_into().unwrap()),
                    contacts: parse_contacts(&payload[ID_SIZE + 1..], count)?,
                }
            }
            KadOpcode::BootstrapResponse => {
                if payload.len() < CONTACT_SIZE + 2 {
                    return Err(invalid("BootstrapResponse shorter than sender + count"));
                }
                let count =
                    u16::from_le_bytes(payload[CONTACT_SIZE..CONTACT_SIZE + 2].try_into().unwrap())
                        as usize;
                Self::BootstrapResponse {
                    sender: KadContact::read_from(&payload[..CONTACT_SIZE]),
                    contacts: parse_contacts(&payload[CONTACT_SIZE + 2..], count)?,
                }
            }
            KadOpcode::SearchSourceRequest => {
                if payload.len() != 2 * ID_SIZE {
                    return Err(invalid(format!(
                        "GetPeers payload must be {} bytes, got {}",
                        2 * ID_SIZE,
                        payload.len()
                    )));
                }
                Self::GetPeers {
                    sender: NodeId(payload[..ID_SIZE].try_into().unwrap()),
                    key: NodeId(payload[ID_SIZE..].try_into().unwrap()),
                }
            }
            KadOpcode::SearchKeyRequest => {
                if payload.len() != 2 * ID_SIZE {
                    return Err(invalid(format!(
                        "SearchKey payload must be {} bytes, got {}",
                        2 * ID_SIZE,
                        payload.len()
                    )));
                }
                Self::SearchKey {
                    sender: NodeId(payload[..ID_SIZE].try_into().unwrap()),
                    key: NodeId(payload[ID_SIZE..].try_into().unwrap()),
                }
            }
            KadOpcode::SearchResponse => parse_get_peers_response(payload)?,
            KadOpcode::FirewallRequest => {
                if payload.len() != 2 {
                    return Err(invalid("FirewallRequest payload must be 2 bytes"));
                }
                Self::FirewallRequest {
                    tcp_port: u16::from_le_bytes(payload.try_into().unwrap()),
                }
            }
            KadOpcode::Firewall2Request => {
                if payload.len() != 19 {
                    return Err(invalid("Firewall2Request payload must be 19 bytes"));
                }
                Self::Firewall2Request {
                    tcp_port: u16::from_le_bytes(payload[..2].try_into().unwrap()),
                    user_hash: payload[2..18].try_into().unwrap(),
                    connect_options: payload[18],
                }
            }
            KadOpcode::FirewallResponse => {
                if payload.len() != 4 {
                    return Err(invalid("FirewallResponse payload must be 4 bytes"));
                }
                Self::FirewallResponse {
                    ip: u32::from_le_bytes(payload.try_into().unwrap()),
                }
            }
            KadOpcode::PublishKeyRequest | KadOpcode::PublishSourceRequest => {
                let (sender, key, value) = read_sender_key_value(payload, 0)?;
                let kind_matches = match opcode {
                    KadOpcode::PublishSourceRequest => value.is_source(),
                    _ => value.is_keyword(),
                };
                if !kind_matches {
                    return Err(invalid(format!(
                        "publish opcode {:#04x} carries mismatched value kind {:#04x}",
                        opcode as u8,
                        value.kind_byte()
                    )));
                }
                Self::Publish { sender, key, value }
            }
            KadOpcode::PublishResponse => {
                if payload.len() != 2 * ID_SIZE {
                    return Err(invalid(format!(
                        "PublishResponse payload must be {} bytes, got {}",
                        2 * ID_SIZE,
                        payload.len()
                    )));
                }
                Self::PublishResponse {
                    sender: NodeId(payload[..ID_SIZE].try_into().unwrap()),
                    key: NodeId(payload[ID_SIZE..].try_into().unwrap()),
                }
            }
        })
    }
}

fn read_id(payload: &[u8]) -> io::Result<NodeId> {
    if payload.len() != ID_SIZE {
        return Err(invalid(format!(
            "kad id payload must be {ID_SIZE} bytes, got {}",
            payload.len()
        )));
    }
    Ok(NodeId(payload.try_into().unwrap()))
}

fn parse_contacts(bytes: &[u8], count: usize) -> io::Result<Vec<KadContact>> {
    if bytes.len() != count * CONTACT_SIZE {
        return Err(invalid(format!(
            "expected {} contact bytes for {count} contacts, got {}",
            count * CONTACT_SIZE,
            bytes.len()
        )));
    }
    Ok(bytes
        .chunks_exact(CONTACT_SIZE)
        .map(KadContact::read_from)
        .collect())
}

/// Parses `sender:NodeId, key:NodeId, value` starting at `offset`
/// (1 for Store, which carries the request-type byte first). The
/// value must consume the rest of the payload exactly.
fn read_sender_key_value(payload: &[u8], offset: usize) -> io::Result<(NodeId, NodeId, KadValue)> {
    let header = offset + 2 * ID_SIZE;
    if payload.len() < header + 1 {
        return Err(invalid(format!(
            "payload must hold sender + key + value, got {} bytes",
            payload.len()
        )));
    }
    let sender = NodeId(payload[offset..offset + ID_SIZE].try_into().unwrap());
    let key = NodeId(payload[offset + ID_SIZE..header].try_into().unwrap());
    let (value, consumed) = KadValue::read_from(&payload[header..])?;
    if header + consumed != payload.len() {
        return Err(invalid(format!(
            "value must end the payload: expected {} bytes, got {}",
            header + consumed,
            payload.len()
        )));
    }
    Ok((sender, key, value))
}

fn parse_get_peers_response(payload: &[u8]) -> io::Result<KadMessage> {
    // sender | key | value_count u16 LE | values | contact_count u8 | contacts
    let header = 2 * ID_SIZE + 2;
    if payload.len() < header + 1 {
        return Err(invalid(
            "GetPeersResponse shorter than sender + key + value count + contact count",
        ));
    }
    let sender = NodeId(payload[..ID_SIZE].try_into().unwrap());
    let key = NodeId(payload[ID_SIZE..2 * ID_SIZE].try_into().unwrap());
    let value_count = u16::from_le_bytes(payload[2 * ID_SIZE..header].try_into().unwrap()) as usize;

    let mut values = Vec::with_capacity(value_count);
    let mut cursor = header;
    for _ in 0..value_count {
        let (value, consumed) = KadValue::read_from(&payload[cursor..])?;
        values.push(value);
        cursor += consumed;
    }
    if cursor >= payload.len() {
        return Err(invalid(
            "GetPeersResponse missing contact count after values",
        ));
    }
    let contact_count = payload[cursor] as usize;
    let contacts = parse_contacts(&payload[cursor + 1..], contact_count)?;
    Ok(KadMessage::GetPeersResponse {
        sender,
        key,
        values,
        contacts,
    })
}

/// UDP targets to send [`KadMessage::BootstrapRequest`] datagrams to.
pub fn bootstrap_targets(contacts: &[KadContact]) -> Vec<SocketAddr> {
    contacts.iter().map(KadContact::socket_addr).collect()
}

/// Seeds `table` with every contact in `contacts` (bootstrap from a list of
/// known nodes). Contacts are inserted as seen at `now`; the table itself
/// drops the local id and anything that does not fit its buckets.
pub fn seed_routing_table(table: &mut RoutingTable, contacts: &[KadContact], now: u64) {
    for contact in contacts {
        table.add(contact.to_node(now));
    }
}

/// Adds the sender and contacts of a [`KadMessage::BootstrapResponse`] to
/// `table`, returning how many entries the table holds afterwards.
pub fn apply_bootstrap_response(
    table: &mut RoutingTable,
    message: &KadMessage,
    now: u64,
) -> io::Result<usize> {
    match message {
        KadMessage::BootstrapResponse { sender, contacts } => {
            table.add(sender.to_node(now));
            seed_routing_table(table, contacts, now);
            Ok(table.len())
        }
        other => Err(invalid(format!(
            "expected BootstrapResponse, got {}",
            opcode_name(other)
        ))),
    }
}

fn contact_from_node(node: &Node) -> Option<KadContact> {
    Some(KadContact::new(
        node.id,
        node.ip?,
        node.udp_port?,
        node.tcp_port?,
        node.version?,
    ))
}

/// Contacts in `table` closest to `target` (the iterative-lookup
/// step: these are the nodes to send a `GetPeers`/`Publish` for
/// `target` to). Nodes learned without wire contact data (see
/// [`Node::new`]) cannot be serialized and are skipped.
pub fn closest_contacts(table: &RoutingTable, target: &NodeId, count: usize) -> Vec<KadContact> {
    // Filter before truncating: nodes without wire data are skipped,
    // they must not eat a slot of the requested count.
    table
        .closest(target, usize::MAX)
        .into_iter()
        .filter_map(|node| contact_from_node(node))
        .take(count)
        .collect()
}

/// Answers a `GetPeers` for `key`: the values stored under it plus
/// the `contact_count` routing-table contacts closest to `key`
/// (looked up in `table`, so the answer also helps the asker route
/// towards the key).
pub fn handle_get_peers(
    store: &ValueStore,
    table: &RoutingTable,
    sender: NodeId,
    key: &NodeId,
    contact_count: usize,
) -> KadMessage {
    search_response(store, table, sender, key, contact_count)
}

/// Answers a keyword search (`KADEMLIA2_SEARCH_KEY_REQ`) for `key` with
/// the same `KADEMLIA2_SEARCH_RES` layout as [`handle_get_peers`]: every
/// value stored under the keyword hash plus the closest contacts.
pub fn handle_search_key(
    store: &ValueStore,
    table: &RoutingTable,
    sender: NodeId,
    key: &NodeId,
    contact_count: usize,
) -> KadMessage {
    search_response(store, table, sender, key, contact_count)
}

fn search_response(
    store: &ValueStore,
    table: &RoutingTable,
    sender: NodeId,
    key: &NodeId,
    contact_count: usize,
) -> KadMessage {
    KadMessage::GetPeersResponse {
        sender,
        key: *key,
        values: store.get(key).to_vec(),
        contacts: closest_contacts(table, key, contact_count),
    }
}

/// Applies a [`KadMessage::GetPeersResponse`] on the asking side:
/// stores every returned value under its key and seeds the returned
/// contacts into `table`. Returns the store's total value count.
pub fn apply_get_peers_response(
    table: &mut RoutingTable,
    store: &mut ValueStore,
    message: &KadMessage,
    now: u64,
) -> io::Result<usize> {
    match message {
        KadMessage::GetPeersResponse {
            key,
            values,
            contacts,
            ..
        } => {
            for value in values {
                store.store(*key, value.clone());
            }
            seed_routing_table(table, contacts, now);
            Ok(store.value_count())
        }
        other => Err(invalid(format!(
            "expected GetPeersResponse, got {}",
            opcode_name(other)
        ))),
    }
}

/// Handles a [`KadMessage::Publish`] or [`KadMessage::Store`] on the
/// receiving side: stores the value under its key in `store` and
/// answers [`KadMessage::PublishResponse`] as `local_id`.
pub fn handle_publish(
    local_id: NodeId,
    store: &mut ValueStore,
    message: &KadMessage,
) -> io::Result<KadMessage> {
    let (key, value) = match message {
        KadMessage::Publish { key, value, .. } | KadMessage::Store { key, value, .. } => {
            (*key, value.clone())
        }
        other => {
            return Err(invalid(format!(
                "expected Publish or Store, got {}",
                opcode_name(other)
            )))
        }
    };
    store.store(key, value);
    Ok(KadMessage::PublishResponse {
        sender: local_id,
        key,
    })
}

fn opcode_name(message: &KadMessage) -> &'static str {
    match message {
        KadMessage::Ping { .. } => "Ping",
        KadMessage::Pong { .. } => "Pong",
        KadMessage::FindNode { .. } => "FindNode",
        KadMessage::FindNodeResponse { .. } => "FindNodeResponse",
        KadMessage::BootstrapRequest { .. } => "BootstrapRequest",
        KadMessage::BootstrapResponse { .. } => "BootstrapResponse",
        KadMessage::GetPeers { .. } => "GetPeers",
        KadMessage::SearchKey { .. } => "SearchKey",
        KadMessage::GetPeersResponse { .. } => "GetPeersResponse",
        KadMessage::Publish { .. } => "Publish",
        KadMessage::PublishResponse { .. } => "PublishResponse",
        KadMessage::Store { .. } => "Store",
        KadMessage::FirewallRequest { .. } => "FirewallRequest",
        KadMessage::Firewall2Request { .. } => "Firewall2Request",
        KadMessage::FirewallResponse { .. } => "FirewallResponse",
    }
}

pub(crate) fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> NodeId {
        NodeId([byte; 16])
    }

    fn contact(byte: u8, ip: [u8; 4], udp_port: u16) -> KadContact {
        KadContact::new(
            id(byte),
            u32::from_le_bytes(ip),
            udp_port,
            udp_port + 1000,
            9,
        )
    }

    #[test]
    fn ping_round_trip_exact_bytes() {
        let message = KadMessage::Ping { sender: id(0xAA) };
        let mut expected = vec![0xE4, 0x60];
        expected.extend_from_slice(&[0xAA; 16]);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn pong_round_trip_exact_bytes() {
        let message = KadMessage::Pong { sender: id(0xBB) };
        let mut expected = vec![0xE4, 0x61];
        expected.extend_from_slice(&[0xBB; 16]);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn find_node_round_trip_exact_bytes() {
        let message = KadMessage::FindNode {
            sender: id(0xAA),
            target: id(0xBB),
        };
        let mut expected = vec![0xE4, 0x21];
        expected.extend_from_slice(&[0xAA; 16]);
        expected.extend_from_slice(&[0xBB; 16]);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn find_node_response_round_trip() {
        let contacts = vec![
            contact(0x01, [1, 2, 3, 4], 4672),
            contact(0x02, [5, 6, 7, 8], 4673),
        ];
        let message = KadMessage::FindNodeResponse {
            target: id(0xCC),
            contacts,
        };
        let bytes = message.to_bytes();
        // E4 29 | target | count=2 | 2 * contact(29)
        assert_eq!(&bytes[..2], &[0xE4, 0x29]);
        assert_eq!(&bytes[2..18], &[0xCC; 16]);
        assert_eq!(bytes[2 + ID_SIZE], 2);
        assert_eq!(bytes.len(), 2 + ID_SIZE + 1 + 2 * CONTACT_SIZE);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), message);

        let empty = KadMessage::FindNodeResponse {
            target: id(0xCC),
            contacts: Vec::new(),
        };
        assert_eq!(KadMessage::parse(&empty.to_bytes()).unwrap(), empty);
    }

    #[test]
    fn bootstrap_request_round_trip_exact_bytes() {
        let message = KadMessage::BootstrapRequest { sender: id(0xAA) };
        let mut expected = vec![0xE4, 0x01];
        expected.extend_from_slice(&[0xAA; 16]);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn bootstrap_response_round_trip() {
        let message = KadMessage::BootstrapResponse {
            sender: contact(0x10, [10, 0, 0, 1], 4672),
            contacts: vec![
                contact(0x20, [10, 0, 0, 2], 4672),
                contact(0x30, [10, 0, 0, 3], 4673),
            ],
        };
        let bytes = message.to_bytes();
        // E4 09 | sender contact(29) | count u16 LE = 2 | 2 * contact(29)
        assert_eq!(&bytes[..2], &[0xE4, 0x09]);
        assert_eq!(&bytes[2 + CONTACT_SIZE..2 + CONTACT_SIZE + 2], &[2, 0]);
        assert_eq!(bytes.len(), 2 + CONTACT_SIZE + 2 + 2 * CONTACT_SIZE);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), message);
    }

    #[test]
    fn parse_rejects_garbage() {
        assert!(KadMessage::parse(&[]).is_err());
        assert!(KadMessage::parse(&[0xE4]).is_err());
        // Wrong protocol, unknown opcode.
        let mut bad = KadMessage::Ping { sender: id(0xAA) }.to_bytes();
        bad[0] = 0xE3;
        assert!(KadMessage::parse(&bad).is_err());
        assert!(KadMessage::parse(&[0xE4, 0xFF]).is_err());
        // Truncated and trailing payloads.
        assert!(KadMessage::parse(&[0xE4, 0x60, 0xAA]).is_err());
        let mut trailing = KadMessage::Ping { sender: id(0xAA) }.to_bytes();
        trailing.push(0);
        assert!(KadMessage::parse(&trailing).is_err());
        assert!(KadMessage::parse(&[0xE4, 0x21, 0xAA]).is_err());
        // FindNodeResponse announcing two contacts but carrying one.
        let message = KadMessage::FindNodeResponse {
            target: id(0xCC),
            contacts: vec![contact(0x01, [1, 1, 1, 1], 4672)],
        };
        let mut short = message.to_bytes();
        short[2 + ID_SIZE] = 2;
        assert!(KadMessage::parse(&short).is_err());
    }

    #[test]
    fn firewall_messages_round_trip() {
        for message in [
            KadMessage::FirewallRequest { tcp_port: 4662 },
            KadMessage::Firewall2Request {
                tcp_port: 4662,
                user_hash: [0x5A; 16],
                connect_options: 3,
            },
            KadMessage::FirewallResponse {
                ip: u32::from_le_bytes([192, 168, 0, 7]),
            },
        ] {
            let bytes = message.to_bytes();
            assert_eq!(KadMessage::parse(&bytes).unwrap(), message);
        }
    }

    #[test]
    fn contact_socket_addr_uses_little_endian_ip() {
        let contact = contact(0x01, [192, 168, 0, 7], 4672);
        assert_eq!(contact.socket_addr().to_string(), "192.168.0.7:4672");
        assert_eq!(contact.to_node(42).address, "192.168.0.7:4672");
        assert_eq!(contact.to_node(42).last_seen, 42);
    }

    #[test]
    fn bootstrap_from_contact_list_seeds_routing_table() {
        let contacts = vec![
            contact(0x01, [1, 2, 3, 4], 4672),
            contact(0x02, [5, 6, 7, 8], 4673),
        ];
        assert_eq!(
            bootstrap_targets(&contacts),
            vec![
                "1.2.3.4:4672".parse().unwrap(),
                "5.6.7.8:4673".parse().unwrap(),
            ]
        );

        let mut table = RoutingTable::new(NodeId::default(), 8);
        seed_routing_table(&mut table, &contacts, 100);
        assert_eq!(table.len(), 2);
        assert_eq!(table.find(&id(0x01)).unwrap().address, "1.2.3.4:4672");
        assert_eq!(table.find(&id(0x02)).unwrap().last_seen, 100);
    }

    #[test]
    fn apply_bootstrap_response_adds_sender_and_contacts() {
        let message = KadMessage::BootstrapResponse {
            sender: contact(0x10, [10, 0, 0, 1], 4672),
            contacts: vec![contact(0x20, [10, 0, 0, 2], 4672)],
        };
        let mut table = RoutingTable::new(NodeId::default(), 8);
        assert_eq!(
            apply_bootstrap_response(&mut table, &message, 7).unwrap(),
            2
        );
        assert!(table.find(&id(0x10)).is_some());
        assert!(table.find(&id(0x20)).is_some());

        let ping = KadMessage::Ping { sender: id(0xAA) };
        assert!(apply_bootstrap_response(&mut table, &ping, 7).is_err());
    }

    fn source_value() -> KadValue {
        KadValue::Source(KadSource::new(
            u32::from_le_bytes([10, 0, 0, 9]),
            4672,
            4662,
        ))
    }

    fn keyword_value() -> KadValue {
        KadValue::Keyword(crate::values::KadKeyword::new([0xAB; 16], "test.txt", 100))
    }

    #[test]
    fn get_peers_round_trip_exact_bytes() {
        let message = KadMessage::GetPeers {
            sender: id(0xAA),
            key: id(0xBB),
        };
        let mut expected = vec![0xE4, 0x34];
        expected.extend_from_slice(&[0xAA; 16]);
        expected.extend_from_slice(&[0xBB; 16]);
        assert_eq!(message.opcode(), KadOpcode::SearchSourceRequest);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn search_key_round_trip_exact_bytes() {
        let message = KadMessage::SearchKey {
            sender: id(0xAA),
            key: id(0xBB),
        };
        let mut expected = vec![0xE4, 0x33];
        expected.extend_from_slice(&[0xAA; 16]);
        expected.extend_from_slice(&[0xBB; 16]);
        assert_eq!(message.opcode(), KadOpcode::SearchKeyRequest);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
        assert!(KadMessage::parse(&[0xE4, 0x33, 0xAA]).is_err());
    }

    #[test]
    fn get_peers_response_round_trip() {
        let message = KadMessage::GetPeersResponse {
            sender: id(0xAA),
            key: id(0xBB),
            values: vec![source_value(), keyword_value()],
            contacts: vec![
                contact(0x01, [1, 2, 3, 4], 4672),
                contact(0x02, [5, 6, 7, 8], 4673),
            ],
        };
        let bytes = message.to_bytes();
        // E4 3B | sender | key | value_count u16 LE = 2 | values | contacts
        assert_eq!(&bytes[..2], &[0xE4, 0x3B]);
        assert_eq!(&bytes[2..18], &[0xAA; 16]);
        assert_eq!(&bytes[18..34], &[0xBB; 16]);
        assert_eq!(&bytes[2 + 2 * ID_SIZE..2 + 2 * ID_SIZE + 2], &[2, 0]);
        assert_eq!(message.opcode(), KadOpcode::SearchResponse);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), message);

        let empty = KadMessage::GetPeersResponse {
            sender: id(0xAA),
            key: id(0xBB),
            values: Vec::new(),
            contacts: Vec::new(),
        };
        assert_eq!(KadMessage::parse(&empty.to_bytes()).unwrap(), empty);
    }

    #[test]
    fn publish_source_round_trip_exact_bytes() {
        let message = KadMessage::Publish {
            sender: id(0xAA),
            key: id(0xBB),
            value: source_value(),
        };
        let mut expected = vec![0xE4, 0x44];
        expected.extend_from_slice(&[0xAA; 16]);
        expected.extend_from_slice(&[0xBB; 16]);
        expected.push(0x01); // source kind
        expected.extend_from_slice(&[10, 0, 0, 9]);
        expected.extend_from_slice(&4672u16.to_le_bytes());
        expected.extend_from_slice(&4662u16.to_le_bytes());
        assert_eq!(message.opcode(), KadOpcode::PublishSourceRequest);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn publish_keyword_round_trip() {
        let message = KadMessage::Publish {
            sender: id(0xAA),
            key: id(0xBB),
            value: keyword_value(),
        };
        let bytes = message.to_bytes();
        assert_eq!(&bytes[..2], &[0xE4, 0x43]);
        assert_eq!(message.opcode(), KadOpcode::PublishKeyRequest);
        assert_eq!(KadMessage::parse(&bytes).unwrap(), message);
    }

    #[test]
    fn publish_response_round_trip_exact_bytes() {
        let message = KadMessage::PublishResponse {
            sender: id(0xAA),
            key: id(0xBB),
        };
        let mut expected = vec![0xE4, 0x4B];
        expected.extend_from_slice(&[0xAA; 16]);
        expected.extend_from_slice(&[0xBB; 16]);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn store_round_trip_exact_bytes() {
        let message = KadMessage::Store {
            sender: id(0xAA),
            key: id(0xBB),
            value: source_value(),
        };
        let mut expected = vec![0xE4, 0x21, 0x04];
        expected.extend_from_slice(&[0xAA; 16]);
        expected.extend_from_slice(&[0xBB; 16]);
        expected.push(0x01);
        expected.extend_from_slice(&[10, 0, 0, 9]);
        expected.extend_from_slice(&4672u16.to_le_bytes());
        expected.extend_from_slice(&4662u16.to_le_bytes());
        assert_eq!(message.opcode(), KadOpcode::FindNodeRequest);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);

        // The shared opcode keeps parsing legacy FindNode payloads,
        // even when the sender id starts with the STORE type byte:
        // only the exact two-id length is treated as FindNode.
        let find_node = KadMessage::FindNode {
            sender: id(0x04),
            target: id(0xBB),
        };
        assert_eq!(KadMessage::parse(&find_node.to_bytes()).unwrap(), find_node);
    }

    #[test]
    fn parse_rejects_mismatched_and_truncated_value_messages() {
        // A source value riding the keyword-publish opcode (0x44 -> 0x43).
        let mut mismatched = KadMessage::Publish {
            sender: id(0xAA),
            key: id(0xBB),
            value: source_value(),
        }
        .to_bytes();
        mismatched[1] = 0x43;
        assert!(KadMessage::parse(&mismatched).is_err());

        // Truncated value, trailing byte after a Store value.
        let mut truncated = KadMessage::Publish {
            sender: id(0xAA),
            key: id(0xBB),
            value: keyword_value(),
        }
        .to_bytes();
        truncated.truncate(truncated.len() - 1);
        assert!(KadMessage::parse(&truncated).is_err());

        let mut trailing = KadMessage::Store {
            sender: id(0xAA),
            key: id(0xBB),
            value: source_value(),
        }
        .to_bytes();
        trailing.push(0);
        assert!(KadMessage::parse(&trailing).is_err());

        // GetPeers with a short key; response missing its last contact byte.
        assert!(KadMessage::parse(&[0xE4, 0x34, 0xAA]).is_err());
        let response = KadMessage::GetPeersResponse {
            sender: id(0xAA),
            key: id(0xBB),
            values: vec![source_value()],
            contacts: vec![contact(0x01, [1, 1, 1, 1], 4672)],
        }
        .to_bytes();
        assert!(KadMessage::parse(&response[..response.len() - 1]).is_err());
    }

    #[test]
    fn handle_get_peers_looks_up_values_and_closest_contacts() {
        let key = id(0x10);
        let close = contact(0x11, [10, 0, 0, 1], 4672); // distance 0x01..
        let mid = contact(0x18, [10, 0, 0, 2], 4672); // distance 0x08..
        let far = contact(0x90, [10, 0, 0, 3], 4672); // distance 0x80..

        let mut table = RoutingTable::new(NodeId::default(), 8);
        seed_routing_table(&mut table, &[close.clone(), mid.clone(), far.clone()], 10);
        // Closer to the key than `mid`, but learned without wire
        // contact data: skipped, without eating a requested slot.
        table.add(Node::new(id(0x12), "bare:1", 10));

        assert_eq!(
            closest_contacts(&table, &key, 2),
            vec![close.clone(), mid.clone()]
        );

        let mut store = ValueStore::new();
        store.store(key, source_value());
        let response = handle_get_peers(&store, &table, id(0xEE), &key, 2);
        let KadMessage::GetPeersResponse {
            sender,
            key: answered_key,
            values,
            contacts,
        } = response.clone()
        else {
            panic!("expected GetPeersResponse, got {response:?}");
        };
        assert_eq!(sender, id(0xEE));
        assert_eq!(answered_key, key);
        assert_eq!(values, vec![source_value()]);
        assert_eq!(contacts, vec![close, mid]);
        assert_eq!(KadMessage::parse(&response.to_bytes()).unwrap(), response);

        // Unknown key: no values, still the closest contacts.
        let missing = handle_get_peers(&store, &table, id(0xEE), &id(0x77), 1);
        assert!(matches!(
            &missing,
            KadMessage::GetPeersResponse { values, .. } if values.is_empty()
        ));
    }

    #[test]
    fn publish_store_then_get_peers_end_to_end() {
        let key = id(0x10);
        let local = id(0x99);
        let published_source = contact(0x42, [10, 0, 0, 9], 4672).to_source();
        let close = contact(0x11, [10, 0, 0, 1], 4672);

        // Receiving node.
        let mut store = ValueStore::new();
        let mut table = RoutingTable::new(local, 8);
        seed_routing_table(&mut table, &[close.clone()], 10);

        // Publish travels over the wire and is stored; the answer
        // names the receiver and the key.
        let publish = KadMessage::Publish {
            sender: id(0x42),
            key,
            value: KadValue::Source(published_source),
        };
        let received = KadMessage::parse(&publish.to_bytes()).unwrap();
        assert_eq!(received, publish);
        let answer = handle_publish(local, &mut store, &received).unwrap();
        assert_eq!(answer, KadMessage::PublishResponse { sender: local, key });
        assert_eq!(
            store.lookup(&key),
            [KadValue::Source(published_source)].as_slice()
        );

        // Store variant lands in the same store (keyword value here).
        let store_msg = KadMessage::Store {
            sender: id(0x42),
            key: id(0x20),
            value: keyword_value(),
        };
        let received = KadMessage::parse(&store_msg.to_bytes()).unwrap();
        assert!(handle_publish(local, &mut store, &received).is_ok());
        assert_eq!(store.lookup(&id(0x20)), [keyword_value()].as_slice());

        // Asking side: GetPeers -> response -> local store + table.
        let request = KadMessage::GetPeers {
            sender: id(0x77),
            key,
        };
        let KadMessage::GetPeers { sender, key: asked } =
            KadMessage::parse(&request.to_bytes()).unwrap()
        else {
            panic!("expected GetPeers");
        };
        let response = handle_get_peers(&store, &table, sender, &asked, 4);
        let response = KadMessage::parse(&response.to_bytes()).unwrap();

        let mut asker_table = RoutingTable::new(id(0x77), 8);
        let mut asker_store = ValueStore::new();
        assert_eq!(
            apply_get_peers_response(&mut asker_table, &mut asker_store, &response, 50).unwrap(),
            1
        );
        assert_eq!(
            asker_store.lookup(&key),
            [KadValue::Source(published_source)].as_slice()
        );
        assert!(asker_table.find(&close.id).is_some());
        assert_eq!(asker_table.find(&close.id).unwrap().last_seen, 50);

        // Wrong message kinds are rejected by both handlers.
        let ping = KadMessage::Ping { sender: id(0xAA) };
        assert!(handle_publish(local, &mut store, &ping).is_err());
        assert!(apply_get_peers_response(&mut asker_table, &mut asker_store, &ping, 50).is_err());
    }

    #[test]
    fn handle_search_key_returns_keyword_values() {
        let key = id(0x10);
        let close = contact(0x11, [10, 0, 0, 1], 4672);
        let mut table = RoutingTable::new(NodeId::default(), 8);
        seed_routing_table(&mut table, &[close.clone()], 10);
        let mut store = ValueStore::new();
        store.store(key, keyword_value());

        let response = handle_search_key(&store, &table, id(0xEE), &key, 2);
        let KadMessage::GetPeersResponse {
            sender,
            key: answered_key,
            values,
            contacts,
        } = response.clone()
        else {
            panic!("expected GetPeersResponse, got {response:?}");
        };
        assert_eq!(sender, id(0xEE));
        assert_eq!(answered_key, key);
        assert_eq!(values, vec![keyword_value()]);
        assert_eq!(contacts, vec![close]);
        assert_eq!(KadMessage::parse(&response.to_bytes()).unwrap(), response);
    }
}
