//! Minimal eMule-style A4AF (Allocation on Another File) planner.
//!
//! A peer connection that is queued for one download can be reused for
//! another pending download when the current file has no useful unclaimed
//! block (or the peer reports no needed part) or when the current file has no
//! active source connected. The swap is bounded per peer so one client cannot
//! bounce connections forever.

use std::collections::HashMap;

/// Maximum number of A4AF swaps allowed per peer address.
pub const MAX_A4AF_SWAPS_PER_PEER: u8 = 2;

/// Reason the queued connection may be moved to another file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A4afTrigger {
    NoUsefulBlocks,
    NoActiveSources,
}

/// Pending file candidate for an A4AF swap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A4afCandidate {
    pub file_hash: [u8; 16],
    pub has_common_source: bool,
    pub pending: bool,
    pub has_useful_blocks: bool,
    pub active_sources: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct A4afDecision {
    pub file_hash: [u8; 16],
    pub trigger: A4afTrigger,
}

/// Chooses a deterministic A4AF target, or `None` when the current file should
/// keep waiting or no pending file shares this peer.
pub fn choose_a4af_target(
    current_file: [u8; 16],
    local_has_unclaimed_block: bool,
    peer_has_useful_chunk: bool,
    current_active_sources: usize,
    candidates: impl IntoIterator<Item = A4afCandidate>,
) -> Option<A4afDecision> {
    let trigger = if !local_has_unclaimed_block || !peer_has_useful_chunk {
        A4afTrigger::NoUsefulBlocks
    } else if current_active_sources == 0 {
        A4afTrigger::NoActiveSources
    } else {
        return None;
    };
    candidates
        .into_iter()
        .filter(|candidate| {
            candidate.file_hash != current_file
                && candidate.has_common_source
                && candidate.pending
                && candidate.has_useful_blocks
        })
        .min_by_key(|candidate| (candidate.active_sources, candidate.file_hash))
        .map(|candidate| A4afDecision {
            file_hash: candidate.file_hash,
            trigger,
        })
}

/// Per-peer A4AF swap budget shared by download workers.
#[derive(Debug, Clone)]
pub struct A4afPeerLimit {
    max_swaps: u8,
    swaps: HashMap<(u32, u16), u8>,
}

impl Default for A4afPeerLimit {
    fn default() -> Self {
        Self::new(MAX_A4AF_SWAPS_PER_PEER)
    }
}

impl A4afPeerLimit {
    pub fn new(max_swaps: u8) -> Self {
        Self {
            max_swaps,
            swaps: HashMap::new(),
        }
    }

    pub fn swaps_for(&self, ip: u32, port: u16) -> u8 {
        self.swaps.get(&(ip, port)).copied().unwrap_or(0)
    }

    pub fn remaining(&self, ip: u32, port: u16) -> u8 {
        self.max_swaps.saturating_sub(self.swaps_for(ip, port))
    }

    pub fn can_swap(&self, ip: u32, port: u16) -> bool {
        self.remaining(ip, port) > 0
    }

    /// Records one A4AF swap for `(ip, port)`. Returns `false` when the
    /// per-peer budget is exhausted.
    pub fn try_acquire(&mut self, ip: u32, port: u16) -> bool {
        let count = self.swaps.entry((ip, port)).or_insert(0);
        if *count >= self.max_swaps {
            return false;
        }
        *count += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(byte: u8) -> [u8; 16] {
        [byte; 16]
    }

    #[test]
    fn chooses_common_pending_target_when_no_useful_block() {
        let decision = choose_a4af_target(
            hash(1),
            false,
            true,
            1,
            [
                A4afCandidate {
                    file_hash: hash(2),
                    has_common_source: true,
                    pending: true,
                    has_useful_blocks: true,
                    active_sources: 2,
                },
                A4afCandidate {
                    file_hash: hash(3),
                    has_common_source: true,
                    pending: true,
                    has_useful_blocks: true,
                    active_sources: 0,
                },
            ],
        )
        .unwrap();
        assert_eq!(decision.file_hash, hash(3));
        assert_eq!(decision.trigger, A4afTrigger::NoUsefulBlocks);
    }

    #[test]
    fn requires_common_source_and_skips_finished_or_active_files() {
        let decision = choose_a4af_target(
            hash(1),
            true,
            false,
            5,
            [
                A4afCandidate {
                    file_hash: hash(2),
                    has_common_source: false,
                    pending: true,
                    has_useful_blocks: true,
                    active_sources: 0,
                },
                A4afCandidate {
                    file_hash: hash(3),
                    has_common_source: true,
                    pending: false,
                    has_useful_blocks: true,
                    active_sources: 0,
                },
                A4afCandidate {
                    file_hash: hash(4),
                    has_common_source: true,
                    pending: true,
                    has_useful_blocks: false,
                    active_sources: 0,
                },
            ],
        );
        assert!(decision.is_none());
    }

    #[test]
    fn uses_no_active_sources_trigger_without_overriding_useful_blocks() {
        let candidates = [A4afCandidate {
            file_hash: hash(2),
            has_common_source: true,
            pending: true,
            has_useful_blocks: true,
            active_sources: 0,
        }];
        assert_eq!(
            choose_a4af_target(hash(1), true, true, 0, candidates.clone())
                .unwrap()
                .trigger,
            A4afTrigger::NoActiveSources
        );
        assert!(choose_a4af_target(hash(1), true, true, 1, candidates).is_none());
    }

    #[test]
    fn per_peer_budget_denies_swaps_after_limit() {
        let mut limit = A4afPeerLimit::new(2);
        assert!(limit.can_swap(10, 5000));
        assert!(limit.try_acquire(10, 5000));
        assert!(limit.try_acquire(10, 5000));
        assert_eq!(limit.swaps_for(10, 5000), 2);
        assert_eq!(limit.remaining(10, 5000), 0);
        assert!(!limit.can_swap(10, 5000));
        assert!(!limit.try_acquire(10, 5000));
        assert!(limit.try_acquire(10, 5001));
    }
}
