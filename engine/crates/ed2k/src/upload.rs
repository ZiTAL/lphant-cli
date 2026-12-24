//! Upload queue and credits model (M4).

use std::collections::{HashMap, VecDeque};

use crate::download::{
    PRIORITY_AUTO, PRIORITY_HIGH, PRIORITY_LOW, PRIORITY_NORMAL, PRIORITY_VERY_HIGH,
    PRIORITY_VERY_LOW,
};
use crate::protocol::BLOCK_SIZE;

/// Maximum number of queued upload blocks (including one in flight) per peer.
pub const MAX_BLOCK_REQUESTS: usize = 256;

/// One block of at most [`BLOCK_SIZE`] bytes queued for upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UploadBlock {
    pub file_hash: [u8; 16],
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadFairQueueError {
    InvalidBlock {
        start: u64,
        end: u64,
        file_size: u64,
    },
    TooManyRequests {
        requested: usize,
        max: usize,
    },
}

impl std::fmt::Display for UploadFairQueueError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidBlock {
                start,
                end,
                file_size,
            } => write!(
                formatter,
                "requested block [{start}, {end}) outside {file_size} bytes"
            ),
            Self::TooManyRequests { requested, max } => write!(
                formatter,
                "peer requested {requested} upload blocks (maximum {max})"
            ),
        }
    }
}

impl std::error::Error for UploadFairQueueError {}

#[derive(Debug, Default)]
struct FairPeerState {
    pending: VecDeque<UploadBlock>,
    in_flight: Option<UploadBlock>,
}

/// Round-robin queue of upload blocks split across peers.
///
/// Each peer may have at most [`MAX_BLOCK_REQUESTS`] blocks pending or in
/// flight. A peer is handed at most one block per turn; peers with no work or
/// with an in-flight block do not block the others.
#[derive(Debug, Default)]
pub struct UploadFairQueue {
    peers: HashMap<[u8; 16], FairPeerState>,
    order: VecDeque<[u8; 16]>,
}

impl UploadFairQueue {
    /// Splits every requested range at [`BLOCK_SIZE`] and queues the blocks
    /// for `user_hash` after validating all ranges and the per-peer cap.
    /// Nothing is queued if any range or the total size is rejected.
    pub fn enqueue(
        &mut self,
        user_hash: &[u8; 16],
        file_hash: [u8; 16],
        file_size: u64,
        blocks: &[(u64, u64)],
    ) -> Result<usize, UploadFairQueueError> {
        let mut expanded = Vec::new();
        for &(start, end) in blocks {
            if end < start || end > file_size {
                return Err(UploadFairQueueError::InvalidBlock {
                    start,
                    end,
                    file_size,
                });
            }
            let mut cursor = start;
            while cursor < end {
                let next = if end - cursor > BLOCK_SIZE {
                    cursor + BLOCK_SIZE
                } else {
                    end
                };
                expanded.push(UploadBlock {
                    file_hash,
                    start: cursor,
                    end: next,
                });
                cursor = next;
            }
        }
        let added = expanded.len();
        let requested = self.pending(user_hash) + added;
        if requested > MAX_BLOCK_REQUESTS {
            return Err(UploadFairQueueError::TooManyRequests {
                requested,
                max: MAX_BLOCK_REQUESTS,
            });
        }
        if added == 0 {
            return Ok(0);
        }
        let state = self.peers.entry(*user_hash).or_default();
        let was_empty = state.pending.is_empty();
        state.pending.extend(expanded);
        if was_empty {
            self.order.push_back(*user_hash);
        }
        Ok(added)
    }

    /// Returns the next block for `user_hash` if it currently holds the
    /// round-robin turn, marking the block in flight.
    pub fn try_next_block(&mut self, user_hash: &[u8; 16]) -> Option<UploadBlock> {
        let turns = self.order.len();
        for _ in 0..turns {
            let front = *self.order.front()?;
            let ready = self
                .peers
                .get(&front)
                .is_some_and(|state| !state.pending.is_empty() && state.in_flight.is_none());
            if ready {
                if front != *user_hash {
                    return None;
                }
                let block = {
                    let state = self.peers.get_mut(&front)?;
                    let block = state.pending.pop_front()?;
                    state.in_flight = Some(block);
                    block
                };
                self.order.pop_front();
                if self
                    .peers
                    .get(&front)
                    .is_some_and(|state| !state.pending.is_empty())
                {
                    self.order.push_back(front);
                }
                return Some(block);
            }
            self.order.pop_front();
            let keep = self
                .peers
                .get(&front)
                .is_some_and(|state| !state.pending.is_empty());
            if keep {
                self.order.push_back(front);
            } else if self
                .peers
                .get(&front)
                .is_some_and(|state| state.in_flight.is_none())
            {
                self.peers.remove(&front);
            }
        }
        None
    }

    /// Marks the block handed to `user_hash` as sent.
    pub fn complete_block(&mut self, user_hash: &[u8; 16]) {
        let remove = if let Some(state) = self.peers.get_mut(user_hash) {
            state.in_flight = None;
            state.pending.is_empty()
        } else {
            false
        };
        if remove {
            self.peers.remove(user_hash);
            self.order.retain(|queued| queued != user_hash);
        }
    }

    /// Drops all pending and in-flight work for `user_hash`, returning how
    /// many blocks were discarded.
    pub fn cancel(&mut self, user_hash: &[u8; 16]) -> usize {
        let cancelled = self.peers.remove(user_hash).map_or(0, |state| {
            state.pending.len() + usize::from(state.in_flight.is_some())
        });
        self.order.retain(|queued| queued != user_hash);
        cancelled
    }

    /// Pending plus in-flight block count for one peer.
    pub fn pending(&self, user_hash: &[u8; 16]) -> usize {
        self.peers.get(user_hash).map_or(0, |state| {
            state.pending.len() + usize::from(state.in_flight.is_some())
        })
    }

    pub fn has_pending(&self, user_hash: &[u8; 16]) -> bool {
        self.pending(user_hash) > 0
    }

    pub fn in_flight(&self, user_hash: &[u8; 16]) -> Option<UploadBlock> {
        self.peers.get(user_hash).and_then(|state| state.in_flight)
    }

    pub fn pending_total(&self) -> usize {
        self.peers
            .values()
            .map(|state| state.pending.len() + usize::from(state.in_flight.is_some()))
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.pending_total() == 0
    }
}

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
    fn fair_queue_validates_ranges_before_mutating() {
        let mut queue = UploadFairQueue::default();
        let peer = [0x10; 16];
        let file = [0x20; 16];
        assert_eq!(
            queue.enqueue(&peer, file, 1_000, &[(0, 2_000)]),
            Err(UploadFairQueueError::InvalidBlock {
                start: 0,
                end: 2_000,
                file_size: 1_000,
            })
        );
        assert!(queue.is_empty());
        // A valid range alongside an invalid one must not be accepted partially.
        assert_eq!(
            queue.enqueue(&peer, file, 1_000, &[(0, 100), (900, 1_001)]),
            Err(UploadFairQueueError::InvalidBlock {
                start: 900,
                end: 1_001,
                file_size: 1_000,
            })
        );
        assert!(queue.is_empty());
        assert!(queue.enqueue(&peer, file, 1_000, &[(200, 100)]).is_err());
        assert!(queue.is_empty());
    }

    #[test]
    fn fair_queue_accumulates_requests_splits_blocks_and_enforces_cap() {
        let mut queue = UploadFairQueue::default();
        let peer = [0x11; 16];
        let file = [0x21; 16];
        let file_size = BLOCK_SIZE * 2 + 10;
        assert_eq!(
            queue.enqueue(&peer, file, file_size, &[(0, BLOCK_SIZE + 5)]),
            Ok(2)
        );
        assert_eq!(
            queue.enqueue(&peer, file, file_size, &[(BLOCK_SIZE + 5, file_size)]),
            Ok(2)
        );
        assert_eq!(queue.pending(&peer), 4);
        assert_eq!(queue.pending_total(), 4);
        assert_eq!(
            queue.try_next_block(&peer),
            Some(UploadBlock {
                file_hash: file,
                start: 0,
                end: BLOCK_SIZE,
            })
        );
        assert!(queue.try_next_block(&peer).is_none());
        queue.complete_block(&peer);
        assert_eq!(
            queue.try_next_block(&peer),
            Some(UploadBlock {
                file_hash: file,
                start: BLOCK_SIZE,
                end: BLOCK_SIZE + 5,
            })
        );
        queue.complete_block(&peer);
        assert_eq!(
            queue.try_next_block(&peer),
            Some(UploadBlock {
                file_hash: file,
                start: BLOCK_SIZE + 5,
                end: BLOCK_SIZE * 2 + 5,
            })
        );
        queue.complete_block(&peer);
        assert_eq!(
            queue.try_next_block(&peer),
            Some(UploadBlock {
                file_hash: file,
                start: BLOCK_SIZE * 2 + 5,
                end: BLOCK_SIZE * 2 + 10,
            })
        );

        let mut capped = UploadFairQueue::default();
        let range_end = MAX_BLOCK_REQUESTS as u64 * BLOCK_SIZE;
        assert_eq!(
            capped.enqueue(&peer, file, range_end, &[(0, range_end)]),
            Ok(MAX_BLOCK_REQUESTS)
        );
        assert_eq!(capped.pending_total(), MAX_BLOCK_REQUESTS);
        assert_eq!(
            capped.enqueue(&peer, file, range_end, &[(0, 1)]),
            Err(UploadFairQueueError::TooManyRequests {
                requested: MAX_BLOCK_REQUESTS + 1,
                max: MAX_BLOCK_REQUESTS,
            })
        );
        assert_eq!(capped.pending_total(), MAX_BLOCK_REQUESTS);
        assert_eq!(capped.try_next_block(&peer).unwrap().start, 0);
        // The in-flight block still counts against the cap.
        assert_eq!(
            capped.enqueue(&peer, file, range_end, &[(0, 1)]),
            Err(UploadFairQueueError::TooManyRequests {
                requested: MAX_BLOCK_REQUESTS + 1,
                max: MAX_BLOCK_REQUESTS,
            })
        );
        capped.complete_block(&peer);
        assert_eq!(capped.enqueue(&peer, file, range_end, &[(0, 1)]), Ok(1));
        assert_eq!(capped.pending(&peer), MAX_BLOCK_REQUESTS);
    }

    #[test]
    fn fair_queue_round_robins_and_skips_in_flight_peers() {
        let mut queue = UploadFairQueue::default();
        let file = [0x30; 16];
        let a = [1; 16];
        let b = [2; 16];
        let c = [3; 16];
        for (peer, start) in [(&a, 0u64), (&b, 400_000), (&c, 800_000)] {
            assert_eq!(
                queue.enqueue(peer, file, 2_000_000, &[(start, start + BLOCK_SIZE + 100)]),
                Ok(2)
            );
        }
        assert_eq!(queue.try_next_block(&a).unwrap().start, 0);
        assert!(queue.try_next_block(&a).is_none());
        assert_eq!(queue.try_next_block(&b).unwrap().start, 400_000);
        assert_eq!(queue.try_next_block(&c).unwrap().start, 800_000);
        // All three have one block in flight and another pending.
        assert!(queue.try_next_block(&a).is_none());
        assert!(queue.try_next_block(&b).is_none());

        // Complete B and C but leave A stalled in flight: they must not wait
        // for A to finish its turn.
        queue.complete_block(&b);
        queue.complete_block(&c);
        assert_eq!(
            queue.try_next_block(&b).unwrap().start,
            400_000 + BLOCK_SIZE
        );
        assert_eq!(
            queue.try_next_block(&c).unwrap().start,
            800_000 + BLOCK_SIZE
        );
        queue.complete_block(&a);
        assert_eq!(queue.try_next_block(&a).unwrap().start, BLOCK_SIZE);
    }

    #[test]
    fn fair_queue_cancel_clears_only_target_and_advances_turn() {
        let mut queue = UploadFairQueue::default();
        let file = [0x40; 16];
        let a = [1; 16];
        let b = [2; 16];
        assert_eq!(queue.enqueue(&a, file, 1_000, &[(0, 200)]), Ok(1));
        assert_eq!(queue.enqueue(&a, file, 1_000, &[(200, 400)]), Ok(1));
        assert_eq!(
            queue.enqueue(&b, file, 1_000, &[(400, 600), (600, 800)]),
            Ok(2)
        );
        assert_eq!(queue.try_next_block(&a).unwrap().start, 0);
        assert_eq!(queue.cancel(&a), 2);
        assert_eq!(queue.pending(&a), 0);
        assert!(queue.in_flight(&a).is_none());
        assert_eq!(queue.pending(&b), 2);
        assert_eq!(queue.try_next_block(&b).unwrap().start, 400);
        queue.complete_block(&b);
        // A new request after cancellation joins at the back; B finishes first.
        assert_eq!(queue.enqueue(&a, file, 1_000, &[(800, 1_000)]), Ok(1));
        assert_eq!(queue.try_next_block(&b).unwrap().start, 600);
        queue.complete_block(&b);
        assert_eq!(queue.try_next_block(&a).unwrap().start, 800);
        assert_eq!(queue.pending_total(), 1);
        queue.complete_block(&a);
        assert!(queue.is_empty());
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
