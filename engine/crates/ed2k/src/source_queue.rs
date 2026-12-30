//! Per-server budgets for legacy UDP `GlobalGetSources` lookups.
//!
//! Mirrors the pacing needs observed by aMule against public servers
//! (especially Lugdunum): a server may receive at most a small burst of
//! packet requests per minute, a limited number of hashes over ~22 minutes,
//! and the same hash is not re-asked until the server would have forgotten
//! the previous request.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// aMule's legacy global source budgets.
pub const GLOBAL_SOURCE_HASHES: u32 = 35;
pub const GLOBAL_SOURCE_PACKETS: u32 = 5;
/// `UDPSERVERREASKTIME` (1,300,000 ms): server-side hash suppression window.
pub const GLOBAL_SOURCE_REASK_INTERVAL: Duration = Duration::from_millis(1_300_000);
pub const GLOBAL_SOURCE_PACKET_INTERVAL: Duration = Duration::from_secs(60);
pub const GLOBAL_SOURCE_NEW_GAP: Duration = Duration::from_secs(15);
pub const GLOBAL_SOURCE_OLD_GAP: Duration = Duration::from_secs(60);
/// One hash token every `1,300,000 / 35` ms, as in aMule's `CRefill`.
pub const GLOBAL_SOURCE_HASH_INTERVAL: Duration =
    Duration::from_micros(1_300_000_000 / GLOBAL_SOURCE_HASHES as u64);

#[derive(Debug, Clone)]
struct Refill {
    capacity: u32,
    interval: Duration,
    tokens: u32,
    last: Instant,
}

impl Refill {
    fn new(capacity: u32, interval: Duration, now: Instant) -> Self {
        Self {
            capacity,
            interval,
            tokens: capacity,
            last: now,
        }
    }

    fn refill(&mut self, now: Instant) {
        if now <= self.last {
            return;
        }
        if self.tokens == self.capacity {
            self.last = now;
            return;
        }
        let interval_ns = self.interval.as_nanos().max(1);
        let elapsed_ns = now.duration_since(self.last).as_nanos();
        let units = (elapsed_ns / interval_ns).min(u128::from(u32::MAX)) as u32;
        if units > 0 {
            self.tokens = self.tokens.saturating_add(units).min(self.capacity);
            if self.tokens == self.capacity {
                self.last = now;
            } else {
                self.last += self.interval.saturating_mul(units);
            }
        }
    }

    fn available(&self) -> u32 {
        self.tokens
    }

    fn spend(&mut self, units: u32) {
        self.tokens = self.tokens.saturating_sub(units);
    }
}

#[derive(Debug, Clone)]
struct ServerBudget {
    hashes: Refill,
    packets: Refill,
    last_request: Option<Instant>,
    recent: HashMap<[u8; 16], Instant>,
}

impl ServerBudget {
    fn new(now: Instant) -> Self {
        Self {
            hashes: Refill::new(GLOBAL_SOURCE_HASHES, GLOBAL_SOURCE_HASH_INTERVAL, now),
            packets: Refill::new(GLOBAL_SOURCE_PACKETS, GLOBAL_SOURCE_PACKET_INTERVAL, now),
            last_request: None,
            recent: HashMap::new(),
        }
    }

    fn prune(&mut self, now: Instant) {
        self.recent.retain(|_, asked| {
            now.saturating_duration_since(*asked) < GLOBAL_SOURCE_REASK_INTERVAL
        });
        self.hashes.refill(now);
        self.packets.refill(now);
    }

    fn take(&mut self, now: Instant, file_hash: [u8; 16], is_new: bool) -> bool {
        self.prune(now);
        if self.recent.contains_key(&file_hash) {
            return false;
        }
        let gap = if is_new {
            GLOBAL_SOURCE_NEW_GAP
        } else {
            GLOBAL_SOURCE_OLD_GAP
        };
        if let Some(last) = self.last_request {
            if now.saturating_duration_since(last) < gap {
                return false;
            }
        }
        if self.hashes.available() == 0 || self.packets.available() == 0 {
            return false;
        }
        self.hashes.spend(1);
        self.packets.spend(1);
        self.recent.insert(file_hash, now);
        self.last_request = Some(now);
        true
    }
}

/// Scheduler that returns the subset of servers allowed to be asked for a
/// specific download hash at `now`.
#[derive(Debug, Default)]
pub struct GlobalSourceScheduler {
    servers: HashMap<SocketAddr, ServerBudget>,
    new_hashes: HashSet<[u8; 16]>,
}

impl GlobalSourceScheduler {
    /// Marks a hash as belonging to a newly added/resumed download, which may
    /// use the shorter 15-second inter-request gap.
    pub fn note_new(&mut self, file_hash: [u8; 16]) {
        self.new_hashes.insert(file_hash);
    }

    /// Selects every known server whose budgets and gaps allow asking for
    /// `file_hash` right now. Selected servers are charged immediately.
    pub fn select_targets(
        &mut self,
        now: Instant,
        targets: &[SocketAddr],
        file_hash: [u8; 16],
    ) -> Vec<SocketAddr> {
        let known: HashSet<SocketAddr> = targets.iter().copied().collect();
        self.servers.retain(|address, _| known.contains(address));
        let is_new = self.new_hashes.contains(&file_hash);
        let mut selected = Vec::new();
        for address in targets {
            let budget = self
                .servers
                .entry(*address)
                .or_insert_with(|| ServerBudget::new(now));
            if budget.take(now, file_hash, is_new) {
                selected.push(*address);
            }
        }
        if !selected.is_empty() {
            self.new_hashes.remove(&file_hash);
        }
        selected
    }

    /// Number of tracked servers (for tests and diagnostics).
    pub fn tracked_servers(&self) -> usize {
        self.servers.len()
    }

    pub fn forget_hash(&mut self, file_hash: &[u8; 16]) {
        self.new_hashes.remove(file_hash);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;
    use std::net::SocketAddrV4;

    fn addr(port: u16) -> SocketAddr {
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))
    }

    #[test]
    fn refill_limits_bursts_and_recovers() {
        let t0 = Instant::now();
        let mut refill = Refill::new(GLOBAL_SOURCE_PACKETS, GLOBAL_SOURCE_PACKET_INTERVAL, t0);
        assert_eq!(refill.available(), GLOBAL_SOURCE_PACKETS);
        for _ in 0..GLOBAL_SOURCE_PACKETS {
            refill.refill(t0);
            refill.spend(1);
        }
        assert_eq!(refill.available(), 0);
        refill.refill(t0 + Duration::from_secs(59));
        assert_eq!(refill.available(), 0);
        refill.refill(t0 + GLOBAL_SOURCE_PACKET_INTERVAL);
        assert_eq!(refill.available(), 1);
    }

    #[test]
    fn same_hash_is_suppressed_for_reask_interval() {
        let t0 = Instant::now();
        let mut scheduler = GlobalSourceScheduler::default();
        let targets = [addr(5001)];
        let hash = [0x42; 16];
        assert_eq!(scheduler.select_targets(t0, &targets, hash).len(), 1);
        assert!(scheduler
            .select_targets(t0 + Duration::from_secs(60), &targets, hash)
            .is_empty());
        assert!(scheduler
            .select_targets(
                t0 + GLOBAL_SOURCE_REASK_INTERVAL - Duration::from_millis(1),
                &targets,
                hash
            )
            .is_empty());
        assert_eq!(
            scheduler
                .select_targets(t0 + GLOBAL_SOURCE_REASK_INTERVAL, &targets, hash)
                .len(),
            1
        );
    }

    #[test]
    fn hash_and_packet_refills_have_expected_capacities() {
        let t0 = Instant::now();
        let mut hashes = Refill::new(GLOBAL_SOURCE_HASHES, GLOBAL_SOURCE_HASH_INTERVAL, t0);
        for _ in 0..GLOBAL_SOURCE_HASHES {
            hashes.spend(1);
        }
        assert_eq!(hashes.available(), 0);
        hashes.refill(t0 + GLOBAL_SOURCE_HASH_INTERVAL - Duration::from_millis(1));
        assert_eq!(hashes.available(), 0);
        hashes.refill(t0 + GLOBAL_SOURCE_HASH_INTERVAL);
        assert_eq!(hashes.available(), 1);

        let mut scheduler = GlobalSourceScheduler::default();
        let targets = [addr(5002)];
        let mut accepted = 0;
        let mut blocked = false;
        for index in 0..80u8 {
            let now = t0 + Duration::from_secs(u64::from(index) * 15);
            let mut hash = [0u8; 16];
            hash[0] = index;
            if scheduler.select_targets(now, &targets, hash).is_empty() {
                blocked = true;
            } else {
                accepted += 1;
            }
        }
        assert!(blocked, "per-server budget never engaged");
        assert!((1..80).contains(&accepted), "accepted={accepted}");
        assert_eq!(scheduler.tracked_servers(), 1);
    }

    #[test]
    fn new_hash_uses_short_gap_and_old_uses_long_gap() {
        let t0 = Instant::now();
        let mut scheduler = GlobalSourceScheduler::default();
        let targets = [addr(5003)];
        scheduler.note_new([1; 16]);
        scheduler.note_new([2; 16]);
        assert_eq!(scheduler.select_targets(t0, &targets, [1; 16]).len(), 1);
        assert!(scheduler
            .select_targets(t0 + Duration::from_secs(14), &targets, [2; 16])
            .is_empty());
        assert_eq!(
            scheduler
                .select_targets(t0 + GLOBAL_SOURCE_NEW_GAP, &targets, [2; 16])
                .len(),
            1
        );
        // An old hash must wait the longer 60 s gap after the previous request.
        assert!(scheduler
            .select_targets(t0 + Duration::from_secs(31), &targets, [3; 16])
            .is_empty());
        assert_eq!(
            scheduler
                .select_targets(
                    t0 + GLOBAL_SOURCE_NEW_GAP + GLOBAL_SOURCE_OLD_GAP,
                    &targets,
                    [3; 16]
                )
                .len(),
            1
        );
    }
}
