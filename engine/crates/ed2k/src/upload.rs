//! Upload queue and credits model (M4).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadPeer {
    pub user_hash: [u8; 16],
    pub user_name: String,
    /// Bytes the peer wants to download.
    pub requested: u64,
}

impl UploadPeer {
    pub fn new(user_hash: [u8; 16], user_name: impl Into<String>, requested: u64) -> Self {
        Self {
            user_hash,
            user_name: user_name.into(),
            requested,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadSlot {
    pub peer: UploadPeer,
    /// Bytes granted so far in this slot.
    pub granted: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadQueue {
    pub max_slots: usize,
    waiting: Vec<UploadPeer>,
    active: Vec<UploadSlot>,
}

impl UploadQueue {
    pub fn new(max_slots: usize) -> Self {
        Self {
            max_slots,
            waiting: Vec::new(),
            active: Vec::new(),
        }
    }

    pub fn enqueue(&mut self, peer: UploadPeer) {
        if !self
            .waiting
            .iter()
            .chain(self.active.iter().map(|slot| &slot.peer))
            .any(|known| known.user_hash == peer.user_hash)
        {
            self.waiting.push(peer);
        }
    }

    pub fn waiting(&self) -> &[UploadPeer] {
        &self.waiting
    }

    pub fn active(&self) -> &[UploadSlot] {
        &self.active
    }

    pub fn len(&self) -> usize {
        self.waiting.len() + self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty() && self.active.is_empty()
    }

    /// Moves the next waiting peer into an upload slot, if one is free.
    pub fn grant_next(&mut self) -> Option<&UploadSlot> {
        if self.active.len() >= self.max_slots || self.waiting.is_empty() {
            return None;
        }
        let peer = self.waiting.remove(0);
        self.active.push(UploadSlot { peer, granted: 0 });
        self.active.last()
    }

    pub fn record_granted(&mut self, user_hash: &[u8; 16], bytes: u64) {
        if let Some(slot) = self
            .active
            .iter_mut()
            .find(|slot| slot.peer.user_hash == *user_hash)
        {
            slot.granted = slot.granted.saturating_add(bytes);
        }
    }

    pub fn is_active(&self, user_hash: &[u8; 16]) -> bool {
        self.active
            .iter()
            .any(|slot| slot.peer.user_hash == *user_hash)
    }

    pub fn complete(&mut self, user_hash: &[u8; 16]) -> Option<UploadSlot> {
        let index = self
            .active
            .iter()
            .position(|slot| slot.peer.user_hash == *user_hash)?;
        Some(self.active.remove(index))
    }
}

/// Simple upload/download credit ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CreditLedger {
    pub uploaded: u64,
    pub downloaded: u64,
}

impl CreditLedger {
    pub fn record_upload(&mut self, bytes: u64) {
        self.uploaded = self.uploaded.saturating_add(bytes);
    }

    pub fn record_download(&mut self, bytes: u64) {
        self.downloaded = self.downloaded.saturating_add(bytes);
    }

    /// Positive when we have uploaded more than we downloaded.
    pub fn balance(&self) -> i64 {
        self.uploaded as i64 - self.downloaded as i64
    }

    /// eMule-style ratio, 1.0 when nothing was downloaded.
    pub fn ratio(&self) -> f64 {
        if self.downloaded == 0 {
            1.0
        } else {
            self.uploaded as f64 / self.downloaded as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(id: u8) -> UploadPeer {
        UploadPeer::new([id; 16], format!("peer-{id}"), 1_000)
    }

    #[test]
    fn grants_up_to_max_slots() {
        let mut queue = UploadQueue::new(2);
        queue.enqueue(peer(1));
        queue.enqueue(peer(2));
        queue.enqueue(peer(3));
        assert_eq!(queue.len(), 3);

        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [1; 16]);
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [2; 16]);
        assert!(queue.grant_next().is_none());
        assert_eq!(queue.active().len(), 2);
        assert_eq!(queue.waiting().len(), 1);

        queue.complete(&[1; 16]).unwrap();
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [3; 16]);
    }

    #[test]
    fn ignores_duplicate_peers() {
        let mut queue = UploadQueue::new(4);
        queue.enqueue(peer(1));
        queue.enqueue(peer(1));
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn tracks_grants_and_credits() {
        let mut queue = UploadQueue::new(1);
        queue.enqueue(peer(1));
        queue.grant_next();
        queue.record_granted(&[1; 16], 500);
        assert_eq!(queue.active()[0].granted, 500);

        let mut ledger = CreditLedger::default();
        ledger.record_upload(1_000);
        ledger.record_download(250);
        assert_eq!(ledger.balance(), 750);
        assert_eq!(ledger.ratio(), 4.0);
    }
}
