//! Upload queue and credits model (M4).

use crate::download::{
    PRIORITY_AUTO, PRIORITY_HIGH, PRIORITY_LOW, PRIORITY_NORMAL, PRIORITY_VERY_HIGH,
    PRIORITY_VERY_LOW,
};

/// Semantic rank of a `Constants.Priority` value for upload-slot order.
///
/// The stored values do not order numerically (`VeryLow = 4`, `Auto = 5`),
/// so slot selection must compare this rank instead of the raw byte:
/// `VeryLow < Low < Normal <= Auto < High < VeryHigh`. `Auto` has no fixed
/// weight for uploads and falls back to `Normal`. Unknown values rank
/// above every named priority, ordered by their raw value.
pub fn priority_rank(priority: u8) -> u16 {
    match priority {
        PRIORITY_VERY_LOW => 0,
        PRIORITY_LOW => 10,
        PRIORITY_NORMAL | PRIORITY_AUTO => 20,
        PRIORITY_HIGH => 30,
        PRIORITY_VERY_HIGH => 40,
        other => 50 + other as u16,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadPeer {
    pub user_hash: [u8; 16],
    pub user_name: String,
    /// Bytes the peer wants to download.
    pub requested: u64,
    /// Upload priority of the requested file (`Constants.Priority` value,
    /// usually inherited from `SharedFile.priority`). Defaults to
    /// `PRIORITY_NORMAL` for peers built with [`UploadPeer::new`].
    pub priority: u8,
    /// File being requested when known, used to report its origin network.
    pub file_hash: Option<[u8; 16]>,
}

impl UploadPeer {
    pub fn new(user_hash: [u8; 16], user_name: impl Into<String>, requested: u64) -> Self {
        Self {
            user_hash,
            user_name: user_name.into(),
            requested,
            priority: PRIORITY_NORMAL,
            file_hash: None,
        }
    }

    pub fn new_with_priority(
        user_hash: [u8; 16],
        user_name: impl Into<String>,
        requested: u64,
        priority: u8,
    ) -> Self {
        Self {
            user_hash,
            user_name: user_name.into(),
            requested,
            priority,
            file_hash: None,
        }
    }

    /// Sets the upload priority of the requested file.
    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    /// Associates the requested file hash, when known.
    pub fn with_file_hash(mut self, file_hash: [u8; 16]) -> Self {
        self.file_hash = Some(file_hash);
        self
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

    /// Enqueues `peer` with the upload priority of the file it requests
    /// (see [`UploadPeer::priority`]), overriding any priority already set
    /// on the peer.
    pub fn enqueue_with_priority(&mut self, mut peer: UploadPeer, priority: u8) {
        peer.priority = priority;
        self.enqueue(peer);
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
    ///
    /// The waiting peer with the highest semantic upload priority (see
    /// [`priority_rank`]) is granted first; ties keep enqueue order (FIFO).
    /// Peers enqueued through [`UploadPeer::new`] all carry
    /// `PRIORITY_NORMAL`, so the historical FIFO behaviour is preserved.
    pub fn grant_next(&mut self) -> Option<&UploadSlot> {
        if self.active.len() >= self.max_slots || self.waiting.is_empty() {
            return None;
        }
        let mut best = 0;
        for index in 1..self.waiting.len() {
            if priority_rank(self.waiting[index].priority)
                > priority_rank(self.waiting[best].priority)
            {
                best = index;
            }
        }
        let peer = self.waiting.remove(best);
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

    fn peer_with_priority(id: u8, priority: u8) -> UploadPeer {
        UploadPeer::new_with_priority([id; 16], format!("peer-{id}"), 1_000, priority)
    }

    #[test]
    fn grants_highest_priority_first_regardless_of_enqueue_order() {
        let mut queue = UploadQueue::new(1);
        // Two peers/files: the low-priority file is requested first, the
        // high-priority one second; the slot must still go to the latter.
        queue.enqueue_with_priority(peer(1), PRIORITY_LOW);
        queue.enqueue_with_priority(peer(2), PRIORITY_VERY_HIGH);
        queue.enqueue_with_priority(peer(3), PRIORITY_NORMAL);
        assert_eq!(queue.waiting()[0].priority, PRIORITY_LOW);
        assert_eq!(queue.waiting()[1].priority, PRIORITY_VERY_HIGH);

        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [2; 16]);
        queue.complete(&[2; 16]).unwrap();
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [3; 16]);
        queue.complete(&[3; 16]).unwrap();
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [1; 16]);
    }

    #[test]
    fn very_low_loses_to_normal_despite_larger_raw_value() {
        // `PRIORITY_VERY_LOW = 4` numerically exceeds `PRIORITY_NORMAL = 1`,
        // but semantically it is the lowest priority.
        assert!(priority_rank(PRIORITY_VERY_LOW) < priority_rank(PRIORITY_LOW));
        assert!(priority_rank(PRIORITY_LOW) < priority_rank(PRIORITY_NORMAL));
        assert!(priority_rank(PRIORITY_NORMAL) < priority_rank(PRIORITY_HIGH));
        assert!(priority_rank(PRIORITY_HIGH) < priority_rank(PRIORITY_VERY_HIGH));

        let mut queue = UploadQueue::new(1);
        queue.enqueue(peer_with_priority(1, PRIORITY_VERY_LOW));
        queue.enqueue(peer_with_priority(2, PRIORITY_NORMAL));
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [2; 16]);
    }

    #[test]
    fn fifo_within_the_same_priority_and_old_api_still_fifo() {
        // Old API: `UploadPeer::new` peers all default to `PRIORITY_NORMAL`
        // and are granted in enqueue order.
        let mut queue = UploadQueue::new(1);
        queue.enqueue(peer(1));
        queue.enqueue(peer(2));
        queue.enqueue(peer(3));
        assert!(queue
            .waiting()
            .iter()
            .all(|peer| peer.priority == PRIORITY_NORMAL));
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [1; 16]);
        queue.complete(&[1; 16]).unwrap();
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [2; 16]);

        // Same explicit priority: FIFO order is kept (via both builders).
        let mut queue = UploadQueue::new(1);
        queue.enqueue(peer_with_priority(1, PRIORITY_HIGH));
        queue.enqueue(peer(2).with_priority(PRIORITY_HIGH));
        queue.enqueue_with_priority(peer(3), PRIORITY_HIGH);
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [1; 16]);
        queue.complete(&[1; 16]).unwrap();
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [2; 16]);
        queue.complete(&[2; 16]).unwrap();
        assert_eq!(queue.grant_next().unwrap().peer.user_hash, [3; 16]);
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
