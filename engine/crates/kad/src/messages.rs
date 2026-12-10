//! Kademlia UDP messages: `Ping`/`Pong`, `FindNode` and bootstrap.
//!
//! Wire layout: `protocol:u8, opcode:u8, payload`, with no eDonkey packet
//! header (Kad packets are protocol + opcode + data). The protocol byte is
//! `0xE4` (`OP_KADEMLIAHEADER` in eMule/aMule Kad2) and the ping/pong and
//! bootstrap opcodes keep their Kad2 values. Contact entries follow the
//! Kad2 layout (`id, ip, udp_port, tcp_port, version`) with little-endian
//! fields, as elsewhere in `engine/`.
//!
//! Model note: eMule Kad2 uses 128-bit node ids; this crate already models
//! nodes with the 160-bit [`NodeId`], so ids serialize as 20 bytes here.
//! UDP obfuscation and the packed protocol (`0xE5`) are out of scope.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use crate::id::NodeId;
use crate::routing::{Node, RoutingTable};

/// Protocol byte of every (unpacked) Kad packet.
pub const KAD_PROTOCOL: u8 = 0xE4;

/// Serialized size of a [`NodeId`] on the wire.
const ID_SIZE: usize = 20;
/// Serialized size of a [`KadContact`]: id + ip + udp + tcp + version.
pub const CONTACT_SIZE: usize = ID_SIZE + 4 + 2 + 2 + 1;

/// Kad message opcodes (second byte of every packet).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KadOpcode {
    BootstrapRequest = 0x01,
    BootstrapResponse = 0x09,
    FindNodeRequest = 0x21,
    FindNodeResponse = 0x29,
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
        Node::new(self.id, self.socket_addr().to_string(), last_seen)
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
            ip: u32::from_le_bytes(bytes[20..24].try_into().unwrap()),
            udp_port: u16::from_le_bytes(bytes[24..26].try_into().unwrap()),
            tcp_port: u16::from_le_bytes(bytes[26..28].try_into().unwrap()),
            version: bytes[28],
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
}

impl KadMessage {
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
                if payload.len() != 2 * ID_SIZE {
                    return Err(invalid(format!(
                        "FindNode payload must be {} bytes, got {}",
                        2 * ID_SIZE,
                        payload.len()
                    )));
                }
                Self::FindNode {
                    sender: NodeId(payload[..ID_SIZE].try_into().unwrap()),
                    target: NodeId(payload[ID_SIZE..].try_into().unwrap()),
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

fn opcode_name(message: &KadMessage) -> &'static str {
    match message {
        KadMessage::Ping { .. } => "Ping",
        KadMessage::Pong { .. } => "Pong",
        KadMessage::FindNode { .. } => "FindNode",
        KadMessage::FindNodeResponse { .. } => "FindNodeResponse",
        KadMessage::BootstrapRequest { .. } => "BootstrapRequest",
        KadMessage::BootstrapResponse { .. } => "BootstrapResponse",
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> NodeId {
        NodeId([byte; 20])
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
        expected.extend_from_slice(&[0xAA; 20]);
        assert_eq!(message.to_bytes(), expected);
        assert_eq!(KadMessage::parse(&expected).unwrap(), message);
    }

    #[test]
    fn pong_round_trip_exact_bytes() {
        let message = KadMessage::Pong { sender: id(0xBB) };
        let mut expected = vec![0xE4, 0x61];
        expected.extend_from_slice(&[0xBB; 20]);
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
        expected.extend_from_slice(&[0xAA; 20]);
        expected.extend_from_slice(&[0xBB; 20]);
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
        assert_eq!(&bytes[2..22], &[0xCC; 20]);
        assert_eq!(bytes[22], 2);
        assert_eq!(bytes.len(), 2 + 20 + 1 + 2 * CONTACT_SIZE);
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
        expected.extend_from_slice(&[0xAA; 20]);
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
        assert_eq!(&bytes[31..33], &[2, 0]);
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
        short[22] = 2;
        assert!(KadMessage::parse(&short).is_err());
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
}
