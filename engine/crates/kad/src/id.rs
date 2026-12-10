//! 160-bit Kademlia node identifiers.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct NodeId(pub [u8; 20]);

impl NodeId {
    pub fn from_bytes(bytes: [u8; 20]) -> Self {
        Self(bytes)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 40 {
            return None;
        }
        let mut bytes = [0u8; 20];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok()?;
        }
        Some(Self(bytes))
    }

    pub fn hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn distance(&self, other: &NodeId) -> [u8; 20] {
        let mut distance = [0u8; 20];
        for (index, byte) in distance.iter_mut().enumerate() {
            *byte = self.0[index] ^ other.0[index];
        }
        distance
    }

    /// Index of the routing bucket for `other` relative to this node.
    ///
    /// 0 is the farthest bucket (most significant differing bit), 159 the
    /// closest. Identical IDs map to 159.
    pub fn bucket_index(&self, other: &NodeId) -> usize {
        let distance = self.distance(other);
        for (index, byte) in distance.iter().enumerate() {
            if *byte != 0 {
                return index * 8 + byte.leading_zeros() as usize;
            }
        }
        159
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xor_distance_and_buckets() {
        let zero = NodeId::default();
        let mut high = [0u8; 20];
        high[0] = 0x80;
        assert_eq!(zero.bucket_index(&NodeId(high)), 0);

        let mut next = [0u8; 20];
        next[0] = 0x01;
        assert_eq!(zero.bucket_index(&NodeId(next)), 7);

        let mut second = [0u8; 20];
        second[1] = 0x80;
        assert_eq!(zero.bucket_index(&NodeId(second)), 8);

        assert_eq!(zero.distance(&zero), [0u8; 20]);
        assert_eq!(zero.bucket_index(&zero), 159);
    }

    #[test]
    fn hex_round_trip() {
        let hex = "0123456789abcdef0123456789abcdef01234567";
        let id = NodeId::from_hex(hex).unwrap();
        assert_eq!(id.hex(), hex);
        assert!(NodeId::from_hex("bad").is_none());
    }
}
