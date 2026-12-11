//! Kademlia routing table (bucket list).

use std::net::Ipv4Addr;

use crate::id::NodeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub address: String,
    /// Monotonic timestamp (seconds) of the last successful contact.
    pub last_seen: u64,
    /// Wire contact data, when the node was learned from a
    /// `KadContact` (see `messages::KadContact::to_node`). `None` for
    /// nodes added by hand with only a string address; such nodes take
    /// part in distance lookups but cannot be serialized back into a
    /// contact entry (e.g. in a `GetPeersResponse`).
    pub ip: Option<u32>,
    pub udp_port: Option<u16>,
    pub tcp_port: Option<u16>,
    pub version: Option<u8>,
}

impl Node {
    pub fn new(id: NodeId, address: impl Into<String>, last_seen: u64) -> Self {
        Self {
            id,
            address: address.into(),
            last_seen,
            ip: None,
            udp_port: None,
            tcp_port: None,
            version: None,
        }
    }

    /// Node learned from wire contact fields; `address` is derived as
    /// `ip:udp_port` with the same little-endian ip convention as
    /// `KadContact::socket_addr`.
    pub fn with_contact(
        id: NodeId,
        ip: u32,
        udp_port: u16,
        tcp_port: u16,
        version: u8,
        last_seen: u64,
    ) -> Self {
        Self {
            id,
            address: format!("{}:{udp_port}", Ipv4Addr::from(ip.to_le_bytes())),
            last_seen,
            ip: Some(ip),
            udp_port: Some(udp_port),
            tcp_port: Some(tcp_port),
            version: Some(version),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RoutingTable {
    local_id: NodeId,
    k: usize,
    buckets: Vec<Vec<Node>>,
}

impl RoutingTable {
    pub fn new(local_id: NodeId, k: usize) -> Self {
        Self {
            local_id,
            k: k.max(1),
            buckets: vec![Vec::new(); 128],
        }
    }

    pub fn local_id(&self) -> NodeId {
        self.local_id
    }

    /// Adds or refreshes a node. Full buckets drop the request (a real
    /// implementation would ping the oldest node first).
    pub fn add(&mut self, node: Node) {
        if node.id == self.local_id {
            return;
        }
        let index = self.local_id.bucket_index(&node.id);
        let bucket = &mut self.buckets[index];

        if let Some(existing) = bucket.iter_mut().find(|known| known.id == node.id) {
            existing.address = node.address;
            existing.last_seen = node.last_seen;
            existing.ip = node.ip;
            existing.udp_port = node.udp_port;
            existing.tcp_port = node.tcp_port;
            existing.version = node.version;
            return;
        }

        if bucket.len() < self.k {
            bucket.push(node);
        }
    }

    pub fn find(&self, id: &NodeId) -> Option<&Node> {
        let index = self.local_id.bucket_index(id);
        self.buckets[index].iter().find(|node| node.id == *id)
    }

    pub fn closest(&self, target: &NodeId, count: usize) -> Vec<&Node> {
        let mut nodes: Vec<&Node> = self.buckets.iter().flatten().collect();
        nodes.sort_by(|left, right| target.distance(&left.id).cmp(&target.distance(&right.id)));
        nodes.truncate(count);
        nodes
    }

    pub fn len(&self) -> usize {
        self.buckets.iter().map(Vec::len).sum()
    }

    /// Removes nodes whose `last_seen` is older than `before`.
    pub fn expire(&mut self, before: u64) -> usize {
        let mut removed = 0;
        for bucket in &mut self.buckets {
            let previous = bucket.len();
            bucket.retain(|node| node.last_seen >= before);
            removed += previous - bucket.len();
        }
        removed
    }

    /// Oldest node in each non-empty bucket (candidates to ping).
    pub fn oldest_per_bucket(&self) -> Vec<&Node> {
        self.buckets
            .iter()
            .filter_map(|bucket| bucket.iter().min_by_key(|node| node.last_seen))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(first: u8) -> NodeId {
        let mut bytes = [0u8; 16];
        bytes[0] = first;
        NodeId(bytes)
    }

    fn id2(first: u8, second: u8) -> NodeId {
        let mut bytes = [0u8; 16];
        bytes[0] = first;
        bytes[1] = second;
        NodeId(bytes)
    }

    #[test]
    fn add_refresh_and_closest() {
        let local = NodeId::default();
        let mut table = RoutingTable::new(local, 2);

        table.add(Node::new(id(0x01), "a:1", 1));
        table.add(Node::new(id(0x02), "b:1", 2));
        table.add(Node::new(id(0x80), "c:1", 3));
        assert_eq!(table.len(), 3);

        // Refreshing an existing node does not duplicate it.
        table.add(Node::new(id(0x01), "a:2", 4));
        assert_eq!(table.len(), 3);
        assert_eq!(table.find(&id(0x01)).unwrap().address, "a:2");

        let closest = table.closest(&local, 2);
        assert_eq!(closest[0].id, id(0x01));
        assert_eq!(closest[1].id, id(0x02));
    }

    #[test]
    fn expires_old_nodes_and_finds_oldest_per_bucket() {
        let mut table = RoutingTable::new(NodeId::default(), 4);
        table.add(Node::new(id(0x01), "old", 10));
        table.add(Node::new(id(0x02), "fresh", 100));
        table.add(Node::new(id(0x80), "other-bucket", 50));

        assert_eq!(table.oldest_per_bucket().len(), 3);
        assert_eq!(table.expire(40), 1);
        assert_eq!(table.len(), 2);
        assert!(table.find(&id(0x01)).is_none());
        assert!(table.find(&id(0x02)).is_some());
    }

    #[test]
    fn ignores_local_id_and_respects_k() {
        let local = NodeId::default();
        let mut table = RoutingTable::new(local, 1);
        table.add(Node::new(local, "self", 0));
        assert!(table.is_empty());

        // Same bucket (first differing byte is 0x01 -> bucket 7).
        table.add(Node::new(id2(0x01, 0x00), "a", 0));
        table.add(Node::new(id2(0x01, 0x01), "b", 0));
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn with_contact_stores_wire_fields_and_refresh_copies_them() {
        let mut table = RoutingTable::new(NodeId::default(), 8);
        let ip = u32::from_le_bytes([192, 168, 0, 7]);
        table.add(Node::with_contact(id(0x01), ip, 4672, 4662, 9, 1));
        let node = table.find(&id(0x01)).unwrap();
        assert_eq!(node.address, "192.168.0.7:4672");
        assert_eq!(node.ip, Some(ip));
        assert_eq!(node.udp_port, Some(4672));
        assert_eq!(node.tcp_port, Some(4662));
        assert_eq!(node.version, Some(9));

        // Refreshing updates the wire fields, not just the address.
        table.add(Node::with_contact(id(0x01), ip, 4673, 4662, 10, 2));
        let node = table.find(&id(0x01)).unwrap();
        assert_eq!(table.len(), 1);
        assert_eq!(node.udp_port, Some(4673));
        assert_eq!(node.version, Some(10));
        assert_eq!(node.last_seen, 2);

        // Nodes added by hand carry no wire contact data.
        let bare = Node::new(id(0x02), "b:1", 0);
        assert_eq!(bare.ip, None);
    }
}
