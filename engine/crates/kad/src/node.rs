//! Blocking Kad2 UDP node: bootstrap, ping, find_node, get_peers and
//! publish. Wire formats mirror aMule/eMule Kad2.

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::Duration;

use crate::id::NodeId;
use crate::messages::{
    handle_search_notes, KadContact, KadMessage, KADEMLIA_VERSION, KAD_REQUEST_FIND_NODE,
};
use crate::routing::RoutingTable;
use crate::values::{KadValue, ValueStore};

pub struct KadNode {
    socket: UdpSocket,
    dual_stack: bool,
    local_id: NodeId,
    table: RoutingTable,
    store: ValueStore,
}

fn bind_dual_stack_udp(port: u16) -> io::Result<UdpSocket> {
    let socket = socket2::Socket::new(
        socket2::Domain::IPV6,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )?;
    socket.set_only_v6(false)?;
    let addr = SocketAddr::from((Ipv6Addr::UNSPECIFIED, port));
    socket.bind(&addr.into())?;
    Ok(socket.into())
}

fn bind_udp(addr: SocketAddr) -> io::Result<(UdpSocket, bool)> {
    let unspecified_port = match addr {
        SocketAddr::V4(v4) if v4.ip().is_unspecified() => Some(v4.port()),
        SocketAddr::V6(v6) if v6.ip().is_unspecified() => Some(v6.port()),
        _ => None,
    };
    if let Some(port) = unspecified_port {
        match bind_dual_stack_udp(port) {
            Ok(socket) => return Ok((socket, true)),
            Err(v6_error) => {
                let v4 = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
                return match UdpSocket::bind(v4) {
                    Ok(socket) => Ok((socket, false)),
                    Err(v4_error) => Err(io::Error::new(
                        v4_error.kind(),
                        format!("[::]:{port}: {v6_error}; 0.0.0.0:{port}: {v4_error}"),
                    )),
                };
            }
        }
    }
    Ok((UdpSocket::bind(addr)?, false))
}

impl KadNode {
    /// Binds the UDP socket. Wildcard addresses (`0.0.0.0:port` or
    /// `[::]:port`) first try a dual-stack IPv6/IPv4 listener and fall back
    /// to IPv4 (`0.0.0.0:port`) when IPv6 is unavailable or cannot be made
    /// dual-stack.
    pub fn bind(local_id: NodeId, addr: impl ToSocketAddrs) -> io::Result<Self> {
        let addr = addr
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no socket address"))?;
        let (socket, dual_stack) = bind_udp(addr)?;
        socket.set_read_timeout(Some(Duration::from_millis(200)))?;
        Ok(Self {
            socket,
            dual_stack,
            local_id,
            table: RoutingTable::new(local_id, 10),
            store: ValueStore::new(),
        })
    }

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
        let to = if self.dual_stack {
            match to {
                SocketAddr::V4(v4) => SocketAddr::V6(std::net::SocketAddrV6::new(
                    v4.ip().to_ipv6_mapped(),
                    v4.port(),
                    0,
                    0,
                )),
                other => other,
            }
        } else {
            to
        };
        self.socket.send_to(&message.to_bytes(), to)?;
        Ok(())
    }

    pub fn bootstrap_addr(&self, addr: SocketAddr) -> io::Result<()> {
        self.send(&KadMessage::BootstrapRequest, addr)
    }

    pub fn closest(&self, target: &NodeId, count: usize) -> Vec<KadContact> {
        self.closest_contacts(target, count)
    }

    pub fn node_count(&self) -> usize {
        self.table.len()
    }

    pub fn value_key_count(&self) -> usize {
        self.store.len()
    }

    pub fn expire(&mut self, max_age: u64) -> usize {
        let before = now_secs().saturating_sub(max_age);
        self.table.expire(before)
    }

    pub fn firewall_probe(&self, contact: &KadContact) -> io::Result<()> {
        let address = self.socket.local_addr()?;
        self.send(
            &KadMessage::FirewallRequest {
                tcp_port: address.port(),
            },
            contact.socket_addr(),
        )
    }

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
            self.send(&KadMessage::BootstrapRequest, contact.socket_addr())?;
            sent += 1;
        }
        Ok(sent)
    }

    pub fn ping(&self, contact: &KadContact) -> io::Result<()> {
        self.send(&KadMessage::Ping, contact.socket_addr())
    }

    pub fn find_node(&self, target: &NodeId, contact: &KadContact) -> io::Result<()> {
        self.send(
            &KadMessage::FindNode {
                requested: KAD_REQUEST_FIND_NODE,
                target: *target,
                receiver: contact.id,
            },
            contact.socket_addr(),
        )
    }

    pub fn get_peers(&self, key: &NodeId, contact: &KadContact) -> io::Result<()> {
        self.send(&KadMessage::GetPeers { key: *key }, contact.socket_addr())
    }

    pub fn search_key(&self, key: &NodeId, contact: &KadContact) -> io::Result<()> {
        self.send(&KadMessage::SearchKey { key: *key }, contact.socket_addr())
    }

    pub fn search_notes(
        &self,
        key: &NodeId,
        file_size: u64,
        contact: &KadContact,
    ) -> io::Result<()> {
        self.send(
            &KadMessage::SearchNotes {
                key: *key,
                file_size,
            },
            contact.socket_addr(),
        )
    }

    pub fn publish(&self, key: &NodeId, value: KadValue, contact: &KadContact) -> io::Result<()> {
        let message = match value {
            KadValue::Source(source) => KadMessage::PublishSource {
                key: *key,
                source_id: self.local_id,
                source,
            },
            KadValue::Keyword(keyword) => KadMessage::PublishKeyword {
                key: *key,
                entries: vec![keyword],
            },
            KadValue::Note(mut note) => {
                if note.source_id == [0; 16] {
                    note.source_id = self.local_id.0;
                }
                KadMessage::PublishNotes { key: *key, note }
            }
        };
        self.send(&message, contact.socket_addr())
    }

    pub fn receive(&self) -> io::Result<Option<(KadMessage, SocketAddr)>> {
        let mut buffer = [0u8; 8192];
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

    pub fn handle(
        &mut self,
        message: KadMessage,
        from: SocketAddr,
    ) -> io::Result<Option<KadMessage>> {
        let reply = match message {
            KadMessage::Ping => Some(KadMessage::Pong { port: from.port() }),
            KadMessage::Pong { .. } => None,
            KadMessage::FindNode {
                requested,
                target,
                receiver,
            } => {
                if receiver == self.local_id {
                    let count = (requested & 0x1F) as usize;
                    if count == 0 {
                        None
                    } else {
                        Some(KadMessage::FindNodeResponse {
                            target,
                            contacts: self.closest_contacts(&target, count.min(32)),
                        })
                    }
                } else {
                    None
                }
            }
            KadMessage::FindNodeResponse { contacts, .. } => {
                for contact in contacts {
                    self.learn_contact(contact);
                }
                None
            }
            KadMessage::BootstrapRequest => {
                let tcp_port = self.socket.local_addr().map(|addr| addr.port())?;
                Some(KadMessage::BootstrapResponse {
                    sender_id: self.local_id,
                    tcp_port,
                    version: KADEMLIA_VERSION,
                    contacts: self.closest_contacts(&self.local_id, 20),
                })
            }
            KadMessage::BootstrapResponse {
                sender_id,
                tcp_port,
                version,
                contacts,
            } => {
                if let Some(ip) = ip_from_addr(from) {
                    let sender =
                        KadContact::new(sender_id, ip, from.port(), tcp_port, version.max(1));
                    self.learn_contact(sender);
                }
                for contact in contacts {
                    self.learn_contact(contact);
                }
                None
            }
            KadMessage::GetPeers { key } | KadMessage::SearchKey { key } => {
                Some(KadMessage::GetPeersResponse {
                    sender: self.local_id,
                    key,
                    values: self.store.get(&key).to_vec(),
                })
            }
            KadMessage::SearchNotes { key, file_size } => Some(handle_search_notes(
                &self.store,
                self.local_id,
                &key,
                file_size,
            )),
            KadMessage::GetPeersResponse { .. } => None,
            KadMessage::PublishSource {
                key,
                source_id: _,
                mut source,
            } => {
                if source.ip == 0 {
                    if let Some(ip) = ip_from_addr(from) {
                        source.ip = ip;
                    }
                }
                self.store.store(key, KadValue::Source(source));
                Some(KadMessage::PublishResponse { key, load: 0 })
            }
            KadMessage::PublishKeyword { key, entries } => {
                for entry in entries {
                    self.store.store(key, KadValue::Keyword(entry));
                }
                Some(KadMessage::PublishResponse { key, load: 0 })
            }
            KadMessage::PublishNotes { key, note } => {
                self.store.store(key, KadValue::Note(note));
                Some(KadMessage::PublishResponse { key, load: 0 })
            }
            KadMessage::PublishResponse { .. } => None,
            KadMessage::FirewallRequest { .. } | KadMessage::Firewall2Request { .. } => {
                let Some(ip) = ip_from_addr(from) else {
                    return Ok(None);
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

fn ip_from_addr(from: SocketAddr) -> Option<u32> {
    match from.ip() {
        std::net::IpAddr::V4(ip) => Some(u32::from_le_bytes(ip.octets())),
        std::net::IpAddr::V6(ip) => ip
            .to_ipv4_mapped()
            .map(|ipv4| u32::from_le_bytes(ipv4.octets())),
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
            8,
        )
    }

    #[test]
    fn bootstrap_and_ping_between_two_nodes() {
        let mut a = KadNode::bind(id(0x01), "127.0.0.1:0").unwrap();
        let mut b = KadNode::bind(id(0x02), "127.0.0.1:0").unwrap();
        let b_contact = contact(&b);

        a.bootstrap(&[b_contact]).unwrap();
        let (message, from) = b.receive().unwrap().expect("bootstrap");
        assert!(matches!(message, KadMessage::BootstrapRequest));
        b.handle(message, from).unwrap();

        let (message, from) = a.receive().unwrap().expect("bootstrap response");
        assert!(matches!(message, KadMessage::BootstrapResponse { .. }));
        a.handle(message, from).unwrap();
        assert!(a.table().find(&id(0x02)).is_some());

        a.ping(&b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("ping");
        assert!(matches!(message, KadMessage::Ping));
        b.handle(message, from).unwrap();

        let (message, _) = a.receive().unwrap().expect("pong");
        assert!(matches!(message, KadMessage::Pong { .. }));
    }

    #[test]
    fn dual_stack_receives_ipv4_and_normalizes_mapped_addresses() {
        let mut node = KadNode::bind(id(0x31), "0.0.0.0:0").unwrap();
        let addr = node.local_addr().unwrap();
        assert_ne!(addr.port(), 0);
        let target = SocketAddr::from((Ipv4Addr::LOCALHOST, addr.port()));
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();

        let key = id(0xDD);
        let publish = KadMessage::PublishSource {
            key,
            source_id: id(0x44),
            source: crate::values::KadSource::new(0, 4672, 4662),
        };
        client
            .send_to(&publish.to_bytes(), target)
            .expect("send ipv4 datagram to dual-stack socket");
        let (message, from) = node.receive().unwrap().expect("publish from ipv4");
        if let SocketAddr::V6(v6) = from {
            assert_eq!(v6.ip().to_ipv4_mapped(), Some(Ipv4Addr::LOCALHOST));
        }
        let reply = node
            .handle(message, from)
            .unwrap()
            .expect("publish response");
        assert!(matches!(reply, KadMessage::PublishResponse { .. }));

        let mut buffer = [0u8; 2048];
        let (length, _) = client.recv_from(&mut buffer).unwrap();
        assert!(matches!(
            KadMessage::parse(&buffer[..length]).unwrap(),
            KadMessage::PublishResponse { .. }
        ));
        let stored = node.store().get(&key);
        assert_eq!(stored.len(), 1);
        match &stored[0] {
            KadValue::Source(source) => {
                assert_eq!(source.ip, u32::from_le_bytes([127, 0, 0, 1]));
            }
            other => panic!("unexpected stored value: {other:?}"),
        }

        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        node.send(&KadMessage::Ping, peer.local_addr().unwrap())
            .expect("send to ipv4 from dual-stack socket");
        let (length, _) = peer.recv_from(&mut buffer).unwrap();
        assert!(matches!(
            KadMessage::parse(&buffer[..length]).unwrap(),
            KadMessage::Ping
        ));
    }

    #[test]
    fn wildcard_bind_falls_back_to_ipv4_when_dual_stack_is_unavailable() {
        let Ok(blocker) = socket2::Socket::new(
            socket2::Domain::IPV6,
            socket2::Type::DGRAM,
            Some(socket2::Protocol::UDP),
        ) else {
            return;
        };
        if blocker.set_only_v6(true).is_err() {
            return;
        }
        let v6 = SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0));
        if blocker.bind(&v6.into()).is_err() {
            return;
        }
        let port = blocker
            .local_addr()
            .ok()
            .and_then(|addr| addr.as_socket())
            .expect("blocker address")
            .port();
        let node = KadNode::bind(id(0x32), SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)))
            .expect("ipv4 fallback bind");
        let local = node.local_addr().unwrap();
        assert!(local.is_ipv4(), "expected IPv4 fallback, got {local}");
        assert_eq!(local.port(), port);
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

        assert_eq!(b.store().get(&key), std::slice::from_ref(&value));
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
    #[test]
    fn publish_and_search_notes_filters_by_size() {
        let a = KadNode::bind(id(0x01), "127.0.0.1:0").unwrap();
        let mut b = KadNode::bind(id(0x02), "127.0.0.1:0").unwrap();
        let b_contact = contact(&b);
        let key = id(0xCC);
        let note = crate::values::KadNote::new([0x02; 16], "noted.bin", "muy bueno", 4, 8192);
        let value = KadValue::Note(note.clone());

        a.publish(&key, value.clone(), &b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("publish note");
        b.handle(message, from).unwrap();
        let (response, _) = a.receive().unwrap().expect("publish response");
        assert!(matches!(response, KadMessage::PublishResponse { .. }));

        a.search_notes(&key, 8192, &b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("search notes");
        assert!(matches!(message, KadMessage::SearchNotes { .. }));
        b.handle(message, from).unwrap();
        let (response, _) = a.receive().unwrap().expect("notes response");
        match response {
            KadMessage::GetPeersResponse { values, .. } => assert_eq!(values, vec![value]),
            other => panic!("unexpected {other:?}"),
        }

        a.search_notes(&key, 123, &b_contact).unwrap();
        let (message, from) = b.receive().unwrap().expect("search notes mismatch");
        b.handle(message, from).unwrap();
        let (response, _) = a.receive().unwrap().expect("notes response mismatch");
        match response {
            KadMessage::GetPeersResponse { values, .. } => assert!(values.is_empty()),
            other => panic!("unexpected {other:?}"),
        }
    }
}
