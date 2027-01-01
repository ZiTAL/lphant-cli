//! Background Kad service used by the engine CLI.
//!
//! Owns a [`KadNode`] behind a mutex and runs its receive/dispatch loop on
//! a dedicated thread. This is the "UDP loop" from roadmap M7: incoming
//! Kad packets are parsed, answered and folded into the routing table and
//! value store without the CLI having to poll.

use std::collections::HashSet;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::id::NodeId;
use crate::messages::{KadContact, KadMessage};
use crate::node::KadNode;
use crate::values::{KadKeyword, KadNote, KadSource, KadValue};

/// How often the background loop expires nodes and pings stale buckets.
const MAINTENANCE_INTERVAL: Duration = Duration::from_secs(60);
/// Nodes not seen for this long are dropped.
const MAX_NODE_AGE: u64 = 3_600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LookupKind {
    Sources,
    Keywords,
    Notes,
}

/// Snapshot of a running Kad node for `kad status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KadStatus {
    pub addr: SocketAddr,
    pub id: NodeId,
    pub nodes: usize,
    pub value_keys: usize,
}

/// A [`KadNode`] with a background receive loop.
pub struct KadService {
    node: Arc<Mutex<KadNode>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    addr: SocketAddr,
    id: NodeId,
}

impl KadService {
    /// Binds the UDP socket and starts the receive loop.
    pub fn start(local_id: NodeId, addr: impl ToSocketAddrs) -> io::Result<Self> {
        let node = KadNode::bind(local_id, addr)?;
        node.set_nonblocking(true)?;
        let addr = node.local_addr()?;
        let node = Arc::new(Mutex::new(node));
        let stop = Arc::new(AtomicBool::new(false));

        let thread_node = Arc::clone(&node);
        let thread_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("lphant-kad".to_string())
            .spawn(move || {
                let mut last_maintenance = Instant::now();
                while !thread_stop.load(Ordering::Relaxed) {
                    let mut node = lock(&thread_node);
                    if last_maintenance.elapsed() >= MAINTENANCE_INTERVAL {
                        let _ = node.refresh(MAX_NODE_AGE);
                        last_maintenance = Instant::now();
                    }
                    match node.receive() {
                        Ok(Some((message, from))) => {
                            let _ = node.handle(message, from);
                        }
                        Ok(None) => {
                            drop(node);
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => {
                            drop(node);
                            thread::sleep(Duration::from_millis(20));
                        }
                    }
                }
            })?;

        Ok(Self {
            node,
            stop,
            thread: Some(thread),
            addr,
            id: local_id,
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn local_id(&self) -> NodeId {
        self.id
    }

    /// Contact closest to our own id (candidate for a firewall probe).
    pub fn closest_contact(&self) -> Option<KadContact> {
        self.with_node(|node| node.closest(&node.local_id(), 1).into_iter().next())
    }

    /// Sends a UDP firewall probe and waits for the reported external IP.
    /// `Ok(None)` means no answer before `timeout`.
    pub fn probe_firewall(
        &self,
        contact: &KadContact,
        timeout: Duration,
    ) -> io::Result<Option<u32>> {
        self.with_node(|node| {
            node.firewall_probe(contact)?;
            let deadline = Instant::now() + timeout;
            while Instant::now() < deadline {
                match node.receive()? {
                    Some((KadMessage::FirewallResponse { ip }, _)) => return Ok(Some(ip)),
                    Some((message, from)) => {
                        let _ = node.handle(message, from);
                    }
                    None => thread::sleep(Duration::from_millis(2)),
                }
            }
            Ok(None)
        })
    }

    /// Runs one maintenance pass (expire stale nodes + ping old buckets).
    pub fn refresh(&self) -> io::Result<usize> {
        self.with_node(|node| node.refresh(MAX_NODE_AGE))
    }

    /// Runs `f` with exclusive access to the node.
    pub fn with_node<R>(&self, f: impl FnOnce(&mut KadNode) -> R) -> R {
        f(&mut lock(&self.node))
    }

    pub fn status(&self) -> KadStatus {
        self.with_node(|node| KadStatus {
            addr: self.addr,
            id: self.id,
            nodes: node.node_count(),
            value_keys: node.value_key_count(),
        })
    }

    /// Sends a bootstrap request to a seed node.
    pub fn bootstrap(&self, addr: SocketAddr) -> io::Result<()> {
        self.with_node(|node| node.bootstrap_addr(addr))
    }

    /// Asks the closest known contacts for the values stored under `key`.
    /// Returns how many requests were sent.
    pub fn get_peers(&self, key: NodeId) -> io::Result<usize> {
        self.with_node(|node| {
            let contacts = node.closest(&key, 8);
            for contact in &contacts {
                node.get_peers(&key, contact)?;
            }
            Ok(contacts.len())
        })
    }

    /// Asks the closest known contacts for the keyword values stored
    /// under `key` (`KADEMLIA2_SEARCH_KEY_REQ`). Returns how many requests
    /// were sent.
    pub fn search_keys(&self, key: NodeId) -> io::Result<usize> {
        self.with_node(|node| {
            let contacts = node.closest(&key, 8);
            for contact in &contacts {
                node.search_key(&key, contact)?;
            }
            Ok(contacts.len())
        })
    }

    /// Iterative source lookup (`KADEMLIA2_SEARCH_SOURCE_REQ`).
    ///
    /// Starts from up to eight of the closest known contacts, sends
    /// `get_peers` in rounds and folds the learned contacts back into the
    /// routing table until no closer nodes appear or `timeout` expires.
    /// The receive loop is paused for the duration of the call (the node
    /// mutex is held), so the answers are collected here.
    pub fn lookup_sources(&self, key: NodeId, timeout: Duration) -> io::Result<Vec<KadSource>> {
        let values = self.lookup_values(key, timeout, LookupKind::Sources)?;
        Ok(values
            .into_iter()
            .filter_map(|value| match value {
                KadValue::Source(source) => Some(source),
                _ => None,
            })
            .collect())
    }

    /// Iterative keyword lookup (`KADEMLIA2_SEARCH_KEY_REQ`).
    ///
    /// Mirrors [`Self::lookup_sources`] with `SearchKey` requests and
    /// returns only the [`KadKeyword`] values found under `key`.
    pub fn lookup_keywords(&self, key: NodeId, timeout: Duration) -> io::Result<Vec<KadKeyword>> {
        let values = self.lookup_values(key, timeout, LookupKind::Keywords)?;
        Ok(values
            .into_iter()
            .filter_map(|value| match value {
                KadValue::Keyword(keyword) => Some(keyword),
                _ => None,
            })
            .collect())
    }

    /// Iterative notes lookup (`KADEMLIA2_SEARCH_NOTES_REQ`).
    pub fn lookup_notes(&self, key: NodeId, timeout: Duration) -> io::Result<Vec<KadNote>> {
        let values = self.lookup_values(key, timeout, LookupKind::Notes)?;
        Ok(values
            .into_iter()
            .filter_map(|value| match value {
                KadValue::Note(note) => Some(note),
                _ => None,
            })
            .collect())
    }

    fn lookup_values(
        &self,
        key: NodeId,
        timeout: Duration,
        kind: LookupKind,
    ) -> io::Result<Vec<KadValue>> {
        self.with_node(|node| {
            let deadline = Instant::now() + timeout;

            // Phase 1: iterative node lookup via KADEMLIA2_REQ so we focus
            // the actual search on nodes close to the target key.
            let mut find_queried: HashSet<NodeId> = HashSet::new();
            for _ in 0..4 {
                if Instant::now() >= deadline {
                    break;
                }
                let mut batch = Vec::new();
                for contact in node.closest(&key, 32) {
                    if batch.len() >= 8 {
                        break;
                    }
                    if !find_queried.contains(&contact.id) {
                        batch.push(contact);
                    }
                }
                for contact in &batch {
                    find_queried.insert(contact.id);
                    node.find_node(&key, contact)?;
                }
                if batch.is_empty() {
                    break;
                }
                let before = node.node_count();
                let round_deadline = (Instant::now() + Duration::from_millis(300)).min(deadline);
                while Instant::now() < round_deadline {
                    match node.receive()? {
                        Some((message, from)) => {
                            let _ = node.handle(message, from);
                        }
                        None => {
                            if Instant::now() >= deadline {
                                break;
                            }
                            thread::sleep(Duration::from_millis(2));
                        }
                    }
                }
                if node.node_count() == before {
                    break;
                }
            }

            // Phase 2: ask the closest contacts for the published values.
            let mut values: Vec<KadValue> = Vec::new();
            let mut queried: HashSet<NodeId> = HashSet::new();
            for _ in 0..4 {
                if Instant::now() >= deadline {
                    break;
                }
                let mut batch = Vec::new();
                for contact in node.closest(&key, 64) {
                    if batch.len() >= 8 {
                        break;
                    }
                    if queried.insert(contact.id) {
                        batch.push(contact);
                    }
                }
                if batch.is_empty() {
                    break;
                }
                for contact in &batch {
                    match kind {
                        LookupKind::Sources => node.get_peers(&key, contact)?,
                        LookupKind::Keywords => node.search_key(&key, contact)?,
                        LookupKind::Notes => node.search_notes(&key, 0, contact)?,
                    }
                }

                let round_deadline = (Instant::now() + Duration::from_millis(600)).min(deadline);
                while Instant::now() < round_deadline {
                    match node.receive()? {
                        Some((message, from)) => {
                            if let KadMessage::GetPeersResponse {
                                values: returned, ..
                            } = &message
                            {
                                for value in returned {
                                    let wanted = match kind {
                                        LookupKind::Sources => value.is_source(),
                                        LookupKind::Keywords => value.is_keyword(),
                                        LookupKind::Notes => value.is_note(),
                                    };
                                    if wanted && !values.contains(value) {
                                        values.push(value.clone());
                                    }
                                }
                            }
                            let _ = node.handle(message, from);
                        }
                        None => {
                            if Instant::now() >= deadline {
                                break;
                            }
                            thread::sleep(Duration::from_millis(2));
                        }
                    }
                }
                if !values.is_empty() || Instant::now() >= deadline {
                    break;
                }
            }
            Ok(values)
        })
    }

    /// Publishes a value to the closest known contacts. Returns how many
    /// requests were sent.
    pub fn publish(&self, key: NodeId, value: KadValue) -> io::Result<usize> {
        self.with_node(|node| {
            let contacts = node.closest(&key, 8);
            for contact in &contacts {
                node.publish(&key, value.clone(), contact)?;
            }
            Ok(contacts.len())
        })
    }

    /// Publishes a comment/rating note for `key` using our local Kad id.
    pub fn publish_note(
        &self,
        key: NodeId,
        name: &str,
        comment: &str,
        rating: u8,
        size: u64,
    ) -> io::Result<usize> {
        let note = KadNote::new(self.id.0, name, comment, rating, size);
        self.publish(key, KadValue::Note(note))
    }
}

impl Drop for KadService {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lock(node: &Arc<Mutex<KadNode>>) -> MutexGuard<'_, KadNode> {
    node.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> NodeId {
        NodeId([byte; 16])
    }

    fn wait_for<F: Fn() -> bool>(condition: F) -> bool {
        for _ in 0..100 {
            if condition() {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn wildcard_start_receives_ipv4_peer_and_normalizes_source() {
        let service = KadService::start(id(0x12), "0.0.0.0:0").unwrap();
        let port = service.local_addr().port();
        let peer = KadNode::bind(id(0x34), "127.0.0.1:0").unwrap();
        let contact = KadContact::new(id(0x12), u32::from_le_bytes([127, 0, 0, 1]), port, port, 8);
        let key = id(0xEE);
        peer.publish(
            &key,
            KadValue::Source(KadSource::new(0, 4672, 4662)),
            &contact,
        )
        .expect("send publish to ipv4 contact");
        assert!(wait_for(|| service.status().value_keys >= 1));
        let stored = service.with_node(|node| node.store().get(&key).to_vec());
        match &stored[0] {
            KadValue::Source(source) => {
                assert_eq!(source.ip, u32::from_le_bytes([127, 0, 0, 1]));
            }
            other => panic!("unexpected stored value: {other:?}"),
        }
    }

    #[test]
    fn background_loop_answers_bootstrap_and_learns_contacts() {
        let a = KadService::start(id(0x11), "127.0.0.1:0").unwrap();
        let b = KadService::start(id(0x22), "127.0.0.1:0").unwrap();

        a.bootstrap(b.local_addr()).unwrap();
        assert!(wait_for(|| a.status().nodes >= 1));

        let status = a.status();
        assert_eq!(status.id, id(0x11));
        assert_eq!(status.addr, a.local_addr());
    }

    #[test]
    fn iterative_lookup_finds_a_published_source() {
        let a = KadService::start(id(0x55), "127.0.0.1:0").unwrap();
        let b = KadService::start(id(0x66), "127.0.0.1:0").unwrap();
        let key = id(0xAA);
        let source = KadSource::new(u32::from_le_bytes([127, 0, 0, 1]), 4672, 4662);

        a.bootstrap(b.local_addr()).unwrap();
        assert!(wait_for(|| a.status().nodes >= 1));
        assert!(a.publish(key, KadValue::Source(source)).unwrap() >= 1);
        assert!(wait_for(|| b.status().value_keys >= 1));

        let sources = a.lookup_sources(key, Duration::from_secs(2)).unwrap();
        assert!(sources.contains(&source), "{sources:?}");
    }

    #[test]
    fn iterative_keyword_lookup_finds_a_published_file() {
        let a = KadService::start(id(0x71), "127.0.0.1:0").unwrap();
        let b = KadService::start(id(0x72), "127.0.0.1:0").unwrap();
        let key = id(0xBB);
        let keyword = KadKeyword::new([0x42; 16], "keyword.bin", 4096);

        a.bootstrap(b.local_addr()).unwrap();
        assert!(wait_for(|| a.status().nodes >= 1));
        assert!(a.publish(key, KadValue::Keyword(keyword.clone())).unwrap() >= 1);
        assert!(wait_for(|| b.status().value_keys >= 1));

        let keywords = a.lookup_keywords(key, Duration::from_secs(2)).unwrap();
        assert_eq!(keywords, vec![keyword]);
        assert!(a
            .lookup_sources(key, Duration::from_millis(200))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn iterative_keyword_lookup_falls_back_past_unresponsive_closest_nodes() {
        let key = NodeId([0x10; 16]);
        let dead: Vec<KadContact> = (1..=8u8)
            .map(|index| {
                let mut id = [0x10u8; 16];
                id[15] = index;
                KadContact::new(
                    NodeId(id),
                    u32::from_le_bytes([127, 0, 0, 1]),
                    65_000 + index as u16,
                    4662,
                    8,
                )
            })
            .collect();

        let b = KadService::start(id(0xE0), "127.0.0.1:0").unwrap();
        let b_addr = b.local_addr();
        let mut contacts = dead;
        contacts.push(KadContact::new(
            id(0xE0),
            u32::from_le_bytes([127, 0, 0, 1]),
            b_addr.port(),
            4662,
            8,
        ));

        let fake = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        fake.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let fake_addr = fake.local_addr().unwrap();
        let fake_thread = thread::spawn(move || {
            let mut buffer = [0u8; 2048];
            let (length, from) = fake.recv_from(&mut buffer).unwrap();
            assert_eq!(
                KadMessage::parse(&buffer[..length]).unwrap(),
                KadMessage::BootstrapRequest
            );
            let response = KadMessage::BootstrapResponse {
                sender_id: id(0x90),
                tcp_port: 4662,
                version: 8,
                contacts,
            };
            fake.send_to(&response.to_bytes(), from).unwrap();
        });

        let a = KadService::start(id(0x80), "127.0.0.1:0").unwrap();
        a.bootstrap(fake_addr).unwrap();
        assert!(wait_for(|| a.status().nodes >= 9));
        fake_thread.join().unwrap();

        let keyword = KadKeyword::new([0x42; 16], "fallback.bin", 4096);
        b.with_node(|node| {
            let _ = node.handle(
                KadMessage::PublishKeyword {
                    key,
                    entries: vec![keyword.clone()],
                },
                fake_addr,
            );
        });

        let keywords = a.lookup_keywords(key, Duration::from_secs(3)).unwrap();
        assert_eq!(keywords, vec![keyword]);
    }

    #[test]
    fn refresh_pings_known_contacts_and_keeps_fresh_nodes() {
        let a = KadService::start(id(0x77), "127.0.0.1:0").unwrap();
        let b = KadService::start(id(0x88), "127.0.0.1:0").unwrap();
        a.bootstrap(b.local_addr()).unwrap();
        assert!(wait_for(|| a.status().nodes >= 1));

        assert!(a.refresh().unwrap() >= 1);
        let (message, from) = b.with_node(|node| node.receive()).unwrap().expect("ping");
        assert!(matches!(message, KadMessage::Ping));
        b.with_node(|node| node.handle(message, from)).unwrap();
        assert_eq!(a.status().nodes, 1);
    }

    #[test]
    fn firewall_probe_reports_the_external_ip() {
        let a = KadService::start(id(0x99), "127.0.0.1:0").unwrap();
        let b = KadService::start(id(0xAA), "127.0.0.1:0").unwrap();
        a.bootstrap(b.local_addr()).unwrap();
        assert!(wait_for(|| a.status().nodes >= 1));

        let contact = a.closest_contact().expect("known contact");
        let ip = a
            .probe_firewall(&contact, Duration::from_secs(2))
            .unwrap()
            .expect("firewall response");
        assert_eq!(ip, u32::from_le_bytes([127, 0, 0, 1]));
    }

    #[test]
    fn get_peers_without_contacts_sends_nothing() {
        let node = KadService::start(id(0x33), "127.0.0.1:0").unwrap();
        assert_eq!(node.get_peers(id(0x44)).unwrap(), 0);
        assert_eq!(node.status().value_keys, 0);
    }
}
