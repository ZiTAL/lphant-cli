//! Blocking Kad2 UDP node: bootstrap, ping, find_node, get_peers and
//! publish/store. The packet model follows eMule/aMule Kad2; the routing
//! behaviour is a small, testable slice of aMule's `CKademlia`.

use std::io;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::Duration;

use crate::id::NodeId;
use crate::messages::{KadContact, KadMessage};
use crate::routing::{Node, RoutingTable};
use crate::values::{KadValue, ValueStore};

pub struct KadNode {
    socket: UdpSocket,
    local_id: NodeId,
    table: RoutingTable,
    store: ValueStore,
}

impl KadNode {
    pub fn bind(local_id: NodeId, addr: impl ToSocketAddrs) -> io::Result<Self> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_read_timeout(Some(Duration::from_millis(200)))?;
        Ok(Self {
            socket,
            local_id,
            table: RoutingTable::new(local_id, 10),
            store: ValueStore::new(),
        })
    }

    /// Switches the socket between blocking (with the 200 ms read timeout
    /// used by [`KadNode::receive`]) and non-blocking mode.
    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        self.socket.set_nonblocking(nonblocking)
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn local_id(&self) -> NodeId {
        self.local_id
    }

    pub fn table(&self) -> &RoutingTable {
        &self.table
    }

    pub fn store(&self) -> &ValueStore {
        &self.store
    }

    pub fn send(&self, message: &KadMessage, to: SocketAddr) -> io::Result<()> {
        self.socket.send_to(&message.to_bytes(), to)?;
        Ok(())
    }

    /// Sends a bootstrap request straight to `addr` (no prior contact id
    /// needed, which is what the CLI needs for a seed node).
    pub fn bootstrap_addr(&self, addr: SocketAddr) -> io::Result<()> {
        self.send(
            &KadMessage::BootstrapRequest {
                sender: self.local_id,
            },
            addr,
        )
    }

    /// Contacts from the routing table closest to `target`.
    pub fn closest(&self, target: &NodeId, count: usize) -> Vec<KadContact> {
        self.closest_contacts(target, count)
    }

    /// Number of nodes currently in the routing table.
    pub fn node_count(&self) -> usize {
        self.table.len()
    }

    /// Number of keys with at least one stored value.
    pub fn value_key_count(&self) -> usize {
        self.store.len()
    }

    /// Drops nodes not seen for `max_age` seconds.
    pub fn expire(&mut self, max_age: u64) -> usize {
        let before = now_secs().saturating_sub(max_age);
        self.table.expire(before)
    }

    /// Sends a Kad UDP firewall probe to `contact` (our TCP port is
    /// advertised in the payload).
    pub fn firewall_probe(&self, contact: &KadContact) -> io::Result<()> {
        let address = self.socket.local_addr()?;
        self.send(
            &KadMessage::FirewallRequest {
                tcp_port: address.port(),
            },
            contact.socket_addr(),
        )
    }

    /// Maintenance pass: expires stale nodes and pings the oldest node of
    /// every non-empty bucket. Returns how many pings were sent.
    pub fn refresh(&mut self, max_age: u64) -> io::Result<usize> {
        self.expire(max_age);
        let contacts: Vec<KadContact> = self
            .table
            .oldest_per_bucket()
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
            .collect();
        for contact in &contacts {
            self.ping(contact)?;
        }
        Ok(contacts.len())
    }

    pub fn bootstrap(&self, contacts: &[KadContact]) -> io::Result<usize> {
        let mut sent = 0;
        for contact in contacts {
            self.send(
                &KadMessage::BootstrapRequest {
                    sender: self.local_id,
                },
                contact.socket_addr(),
            )?;
            sent += 1;
        }
        Ok(sent)
    }

    pub fn ping(&self, contact: &KadContact) -> io::Result<()> {
        self.send(
            &KadMessage::Ping {
                sender: self.local_id,
            },
            contact.socket_addr(),
        )
    }

    pub fn find_node(&self, target: &NodeId, contact: &KadContact) -> io::Result<()> {
        self.send(
            &KadMessage::FindNode {
                sender: self.local_id,
                target: *target,
            },
            contact.socket_addr(),
        )
    }

    pub fn get_peers(&self, key: &NodeId, contact: &KadContact) -> io::Result<()> {
        self.send(
            &KadMessage::GetPeers {
                sender: self.local_id,
                key: *key,
            },
            contact.socket_addr(),
        )
    }

    pub fn search_key(&self, key: &NodeId, contact: &KadContact) -> io::Result<()> {
        self.send(
            &KadMessage::SearchKey {
                sender: self.local_id,
                key: *key,
            },
            contact.socket_addr(),
        )
    }

    pub fn publish(&self, key: &NodeId, value: KadValue, contact: &KadContact) -> io::Result<()> {
        self.send(
            &KadMessage::Publish {
                sender: self.local_id,
                key: *key,
                value,
            },
            contact.socket_addr(),
        )
    }

    /// Receives one datagram. `Ok(None)` means timeout or an unparseable
    /// packet.
    pub fn receive(&self) -> io::Result<Option<(KadMessage, SocketAddr)>> {
        let mut buffer = [0u8; 4096];
        match self.socket.recv_from(&mut buffer) {
            Ok((length, from)) => match KadMessage::parse(&buffer[..length]) {
                Ok(message) => Ok(Some((message, from))),
                Err(_) => Ok(None),
            },
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Dispatches a received message, updates the routing table/value
    /// store and returns/sends the matching reply.
    pub fn handle(
        &mut self,
        message: KadMessage,
        from: SocketAddr,
    ) -> io::Result<Option<KadMessage>> {
        let reply = match message {
            KadMessage::Ping { .. } => Some(KadMessage::Pong {
                sender: self.local_id,
            }),
            KadMessage::Pong { sender } => {
                self.learn_id(sender, from);
                None
            }
            KadMessage::FindNode { sender, target } => {
                self.learn_id(sender, from);
                Some(KadMessage::FindNodeResponse {
                    target,
                    contacts: self.closest_contacts(&target, 20),
                })
            }
            KadMessage::BootstrapRequest { sender } => {
                self.learn_id(sender, from);
                Some(KadMessage::BootstrapResponse {
                    sender: self.self_contact()?,
                    contacts: self.closest_contacts(&sender, 20),
                })
            }
            KadMessage::GetPeers { sender, key } | KadMessage::SearchKey { sender, key } => {
                self.learn_id(sender, from);
                Some(KadMessage::GetPeersResponse {
                    sender: self.local_id,
                    key,
                    values: self.store.get(&key).to_vec(),
                    contacts: self.closest_contacts(&key, 20),
                })
            }
            KadMessage::Publish { sender, key, value }
            | KadMessage::Store { sender, key, value } => {
                self.learn_id(sender, from);
                self.store.store(key, value);
                Some(KadMessage::PublishResponse {
                    sender: self.local_id,
                    key,
                })
            }
            KadMessage::BootstrapResponse { sender, contacts } => {
                self.learn_contact(sender);
                for contact in contacts {
                    self.learn_contact(contact);
                }
                None
            }
            KadMessage::FindNodeResponse { contacts, .. }
            | KadMessage::GetPeersResponse { contacts, .. } => {
                for contact in contacts {
                    self.learn_contact(contact);
                }
                None
            }
            KadMessage::PublishResponse { .. } => None,
            KadMessage::FirewallRequest { .. } | KadMessage::Firewall2Request { .. } => {
                // Report the IP the packet came from (little-endian wire
                // convention, like the rest of the workspace).
                let ip = match from.ip() {
                    std::net::IpAddr::V4(ip) => u32::from_le_bytes(ip.octets()),
                    std::net::IpAddr::V6(_) => return Ok(None),
                };
                Some(KadMessage::FirewallResponse { ip })
            }
            KadMessage::FirewallResponse { .. } => None,
        };

        if let Some(reply) = &reply {
            self.send(reply, from)?;
        }
        Ok(reply)
    }

    fn self_contact(&self) -> io::Result<KadContact> {
        let address = self.socket.local_addr()?;
        let std::net::SocketAddr::V4(address) = address else {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Kad node requires an IPv4 socket",
            ));
        };
        let ip = u32::from_le_bytes(address.ip().octets());
        Ok(KadContact::new(
            self.local_id,
            ip,
            address.port(),
            address.port(),
            1,
        ))
    }

    fn learn_id(&mut self, id: NodeId, from: SocketAddr) {
        self.table.add(Node::new(id, from.to_string(), now_secs()));
    }

    fn learn_contact(&mut self, contact: KadContact) {
        self.table.add(contact.to_node(now_secs()));
    }

    fn closest_contacts(&self, target: &NodeId, count: usize) -> Vec<KadContact> {
        self.table
            .closest(target, count)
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
            .collect()
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> NodeId {
        NodeId([byte; 16])
    }

    fn contact(node: &KadNode) -> KadContact {
        let addr = node.local_addr().unwrap();
        let std::net::SocketAddr::V4(addr) = addr else {
            panic!("ipv4");
        };
        KadContact::new(
            node.local_id(),
            u32::from_le_bytes(addr.ip().octets()),
            addr.port(),
            addr.port(),
            1,
        )
    }

    #[test]
    fn bootstrap_and_ping_between_two_nodes() {
        let mut a = KadNode::bind(id(0x01), "127.0.0.1:0").unwrap();
        let mut b = KadNode::bind(id(0x02), "127.0.0.1:0").unwrap();
        let b_contact = contact(&b);

        a.bootstrap(&[b_contact]).unwrap();
        let (message, from) = b.receive().unwrap().expect("bootstrap");
        assert!(matches!(message, KadMessage::BootstrapRequest { .. }));
        b.handle(message, from).unwrap();

        let (message, from) = a.receive().unwrap().expect("bootstrap response");
        assert!(matches!(message, KadMessage::BootstrapResponse { .. }));
        a.handle(message, from).unwrap();
        assert!(a.table().find(&id(0x02)).is_some());

        a.ping(&b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("ping");
        assert!(matches!(message, KadMessage::Ping { .. }));
        b.handle(message, from).unwrap();

        let (message, _) = a.receive().unwrap().expect("pong");
        assert!(matches!(message, KadMessage::Pong { .. }));
    }

    #[test]
    fn publish_and_get_peers() {
        let a = KadNode::bind(id(0x01), "127.0.0.1:0").unwrap();
        let mut b = KadNode::bind(id(0x02), "127.0.0.1:0").unwrap();
        let b_contact = contact(&b);
        let key = id(0xAA);
        let value = KadValue::Source(crate::values::KadSource::new(
            u32::from_le_bytes([127, 0, 0, 1]),
            4672,
            4662,
        ));

        a.publish(&key, value.clone(), &b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("publish");
        b.handle(message, from).unwrap();
        let (response, _) = a.receive().unwrap().expect("publish response");
        assert!(matches!(response, KadMessage::PublishResponse { .. }));

        assert_eq!(b.store().get(&key), &[value.clone()]);
        a.get_peers(&key, &b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("get peers");
        b.handle(message, from).unwrap();
        let (response, _) = a.receive().unwrap().expect("get peers response");
        match response {
            KadMessage::GetPeersResponse { values, .. } => assert_eq!(values, vec![value]),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn publish_keyword_and_search_key() {
        let a = KadNode::bind(id(0x01), "127.0.0.1:0").unwrap();
        let mut b = KadNode::bind(id(0x02), "127.0.0.1:0").unwrap();
        let b_contact = contact(&b);
        let key = id(0xBB);
        let keyword = KadValue::Keyword(crate::values::KadKeyword::new(
            [0x42; 16],
            "keyword.bin",
            4096,
        ));

        a.publish(&key, keyword.clone(), &b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("publish");
        b.handle(message, from).unwrap();
        let (response, _) = a.receive().unwrap().expect("publish response");
        assert!(matches!(response, KadMessage::PublishResponse { .. }));

        a.search_key(&key, &b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("search key");
        assert!(matches!(message, KadMessage::SearchKey { .. }));
        b.handle(message, from).unwrap();
        let (response, _) = a.receive().unwrap().expect("search key response");
        match response {
            KadMessage::GetPeersResponse { values, .. } => assert_eq!(values, vec![keyword]),
            other => panic!("unexpected {other:?}"),
        }
    }
}
