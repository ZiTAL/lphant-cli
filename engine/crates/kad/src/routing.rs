//! Kademlia routing table (bucket list).

use crate::id::NodeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub address: String,
    /// Monotonic timestamp (seconds) of the last successful contact.
    pub last_seen: u64,
}

impl Node {
    pub fn new(id: NodeId, address: impl Into<String>, last_seen: u64) -> Self {
        Self {
            id,
            address: address.into(),
            last_seen,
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
            buckets: vec![Vec::new(); 160],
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

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(first: u8) -> NodeId {
        let mut bytes = [0u8; 20];
        bytes[0] = first;
        NodeId(bytes)
    }

    fn id2(first: u8, second: u8) -> NodeId {
        let mut bytes = [0u8; 20];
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
}
