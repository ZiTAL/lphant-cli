//! Per-peer corruption reputation.
//!
//! A peer that contributes a large share of corrupt bytes is temporarily
//! banned across every download and from incoming uploads. The 32% threshold
//! and good/bad accounting mirror aMule's `CorruptionBlackBox`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const CORRUPT_BAN_PERCENT: u64 = 32;
pub const DEFAULT_CORRUPT_BAN: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReputationStats {
    /// Cumulative corrupt bytes observed across peers (never decreases).
    pub corrupt_bytes: u64,
    /// Peers currently serving a ban.
    pub banned_peers: usize,
    /// Known peers with a reputation record.
    pub tracked_peers: usize,
}

#[derive(Debug, Clone, Default)]
struct PeerRecord {
    good_bytes: u64,
    bad_bytes: u64,
    banned_until: Option<Instant>,
}

/// Corruption accounting keyed by peer IPv4 address (the stable identity
/// available for both source-exchange and incoming upload connections).
#[derive(Debug, Clone)]
pub struct PeerReputation {
    peers: HashMap<u32, PeerRecord>,
    ban_duration: Duration,
    corrupt_bytes: u64,
}

impl Default for PeerReputation {
    fn default() -> Self {
        Self::new(DEFAULT_CORRUPT_BAN)
    }
}

impl PeerReputation {
    pub fn new(ban_duration: Duration) -> Self {
        Self {
            peers: HashMap::new(),
            ban_duration,
            corrupt_bytes: 0,
        }
    }

    fn reset_if_expired(record: &mut PeerRecord, now: Instant) {
        if record.banned_until.is_some_and(|until| now >= until) {
            record.banned_until = None;
            record.good_bytes = 0;
            record.bad_bytes = 0;
        }
    }

    /// Records verified bytes from `ip`. Ignored while the peer is banned.
    pub fn record_good(&mut self, ip: u32, bytes: u64, now: Instant) {
        if bytes == 0 {
            return;
        }
        let record = self.peers.entry(ip).or_default();
        Self::reset_if_expired(record, now);
        if record.banned_until.is_some() {
            return;
        }
        record.good_bytes = record.good_bytes.saturating_add(bytes);
    }

    /// Records corrupt bytes from `ip` and applies/extends a ban when the
    /// corrupt share exceeds [`CORRUPT_BAN_PERCENT`]. Returns `true` if the
    /// peer became banned (or had its ban extended) on this call.
    pub fn record_bad(&mut self, ip: u32, bytes: u64, now: Instant) -> bool {
        if bytes == 0 {
            return false;
        }
        self.corrupt_bytes = self.corrupt_bytes.saturating_add(bytes);
        let record = self.peers.entry(ip).or_default();
        Self::reset_if_expired(record, now);
        record.bad_bytes = record.bad_bytes.saturating_add(bytes);
        let total = record.good_bytes.saturating_add(record.bad_bytes);
        let corrupt_percent = record
            .bad_bytes
            .saturating_mul(100)
            .checked_div(total)
            .unwrap_or(0);
        if corrupt_percent > CORRUPT_BAN_PERCENT {
            record.banned_until = Some(now + self.ban_duration);
            true
        } else {
            false
        }
    }

    pub fn is_banned(&self, ip: u32, now: Instant) -> bool {
        self.peers
            .get(&ip)
            .and_then(|record| record.banned_until)
            .is_some_and(|until| now < until)
    }

    pub fn stats(&self, now: Instant) -> ReputationStats {
        ReputationStats {
            corrupt_bytes: self.corrupt_bytes,
            banned_peers: self
                .peers
                .values()
                .filter(|record| record.banned_until.is_some_and(|until| now < until))
                .count(),
            tracked_peers: self.peers.len(),
        }
    }

    /// Forgets expired bans and their counters to keep the map bounded.
    pub fn purge_expired(&mut self, now: Instant) {
        self.peers.retain(|_, record| {
            Self::reset_if_expired(record, now);
            record.good_bytes > 0 || record.bad_bytes > 0 || record.banned_until.is_some()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_share_above_threshold_bans_and_expires() {
        let t0 = Instant::now();
        let mut reputation = PeerReputation::new(Duration::from_secs(60));
        let ip = 0x0100_0001;
        reputation.record_good(ip, 100, t0);
        assert!(!reputation.record_bad(ip, 20, t0));
        assert!(!reputation.is_banned(ip, t0));
        assert!(reputation.record_bad(ip, 100, t0));
        assert!(reputation.is_banned(ip, t0));
        assert!(reputation.is_banned(ip, t0 + Duration::from_secs(59)));
        assert!(!reputation.is_banned(ip, t0 + Duration::from_secs(60)));
        assert_eq!(reputation.stats(t0).corrupt_bytes, 120);
        assert_eq!(reputation.stats(t0).banned_peers, 1);
        assert_eq!(
            reputation.stats(t0 + Duration::from_secs(60)).banned_peers,
            0
        );
    }

    #[test]
    fn banned_peer_good_bytes_are_ignored_until_expiry() {
        let t0 = Instant::now();
        let mut reputation = PeerReputation::new(Duration::from_secs(30));
        let ip = 0x0200_0001;
        assert!(reputation.record_bad(ip, 10_000, t0));
        reputation.record_good(ip, 1_000_000, t0);
        assert!(reputation.is_banned(ip, t0 + Duration::from_secs(1)));
        // After expiry good/bad counters reset so one old corrupt chunk does
        // not immediately re-ban a peer that proves good again.
        let later = t0 + Duration::from_secs(31);
        reputation.record_good(ip, 1_000, later);
        assert!(!reputation.record_bad(ip, 10, later));
        assert!(!reputation.is_banned(ip, later));
    }

    #[test]
    fn good_bytes_raise_the_bar_for_a_ban() {
        let t0 = Instant::now();
        let mut reputation = PeerReputation::default();
        let ip = 0x0300_0001;
        reputation.record_good(ip, 300, t0);
        assert!(!reputation.record_bad(ip, 100, t0));
        assert!(!reputation.is_banned(ip, t0));
        // 100 bad out of 400 is 25%; another 50 makes 150/450 = 33%.
        assert!(reputation.record_bad(ip, 50, t0));
        assert!(reputation.is_banned(ip, t0));
    }
}
