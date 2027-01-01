//! Shared bandwidth throttling primitives.
//!
//! `MaxDownloadRate`/`MaxUploadRate` are configured in KB/s (1024 bytes/s);
//! `0` means unlimited. [`TokenBucket`] is a blocking, dynamically adjustable
//! byte limiter shared by all peer connections of an engine, and
//! [`allocate_rate_limits`] splits a global budget fairly between eDonkey and
//! BitTorrent.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Blocking token bucket measured in bytes per second.
///
/// `limit_bps`:
/// - `None` = unlimited (config value `0`)
/// - `Some(0)` = temporarily blocked (waits until the limit changes)
/// - `Some(rate)` = at most `rate` bytes/s, with a 1 s burst capacity
#[derive(Debug)]
pub struct TokenBucket {
    state: Mutex<BucketState>,
    wake: Condvar,
}

#[derive(Debug)]
struct BucketState {
    limit_bps: Option<u64>,
    tokens: f64,
    last: Instant,
    consumed: u64,
}

impl TokenBucket {
    pub fn new(limit_bps: Option<u64>) -> Self {
        Self {
            state: Mutex::new(BucketState {
                limit_bps,
                tokens: 0.0,
                last: Instant::now(),
                consumed: 0,
            }),
            wake: Condvar::new(),
        }
    }

    pub fn limit_bps(&self) -> Option<u64> {
        self.state.lock().unwrap().limit_bps
    }

    /// Total bytes granted by the limiter so far.
    pub fn consumed_bytes(&self) -> u64 {
        self.state.lock().unwrap().consumed
    }

    /// Updates the limit in place and wakes blocked callers so they can
    /// re-evaluate under the new rate.
    pub fn set_limit(&self, limit_bps: Option<u64>) {
        let mut state = self.state.lock().unwrap();
        refill(&mut state);
        if state.limit_bps == limit_bps {
            return;
        }
        state.limit_bps = limit_bps;
        if let Some(rate) = limit_bps {
            state.tokens = state.tokens.min(rate as f64);
        } else {
            state.tokens = 0.0;
        }
        self.wake.notify_all();
    }

    /// Blocks until `bytes` can be sent/received under the current limit.
    pub fn acquire(&self, bytes: u64) {
        if bytes == 0 {
            return;
        }
        let mut state = self.state.lock().unwrap();
        loop {
            refill(&mut state);
            match state.limit_bps {
                None => {
                    state.consumed = state.consumed.saturating_add(bytes);
                    return;
                }
                Some(0) => {
                    state = self.wake.wait(state).unwrap();
                }
                Some(rate) => {
                    let needed = bytes as f64;
                    let capacity = (rate as f64).max(needed);
                    if state.tokens > capacity {
                        state.tokens = capacity;
                    }
                    if state.tokens >= needed {
                        state.tokens -= needed;
                        state.consumed = state.consumed.saturating_add(bytes);
                        return;
                    }
                    let missing = needed - state.tokens;
                    let wait = (missing / rate as f64).clamp(0.001, 60.0);
                    let (next, _) = self
                        .wake
                        .wait_timeout(state, Duration::from_secs_f64(wait))
                        .unwrap();
                    state = next;
                }
            }
        }
    }
}

fn refill(state: &mut BucketState) {
    let now = Instant::now();
    let elapsed = now.duration_since(state.last).as_secs_f64();
    state.last = now;
    if let Some(rate) = state.limit_bps {
        state.tokens += elapsed * rate as f64;
    }
}

/// Splits one global rate limit between eDonkey and BitTorrent.
///
/// `None` = unlimited. When only one engine is active it gets the full budget
/// (the idle engine keeps a 1 B/s placeholder). When both are active they get
/// a fair half each; if one is using less than a quarter of its half while the
/// other is using its share, the unused capacity is reassigned to the busy
/// engine (reserving headroom for the quiet one).
pub fn allocate_rate_limits(
    total_bps: Option<u64>,
    edk_active: bool,
    bt_active: bool,
    edk_recent_bps: u64,
    bt_recent_bps: u64,
) -> (Option<u64>, Option<u64>) {
    let Some(total) = total_bps else {
        return (None, None);
    };
    if total == 0 {
        return (Some(0), Some(0));
    }
    if !edk_active && !bt_active {
        let edk = total / 2;
        return (Some(edk), Some(total - edk));
    }
    if edk_active && !bt_active {
        let bt = if total > 1 { 1 } else { total };
        return (Some(total - bt), Some(bt));
    }
    if !edk_active && bt_active {
        let edk = if total > 1 { 1 } else { total };
        return (Some(edk), Some(total - edk));
    }

    let edk_half = total / 2;
    let bt_half = total - edk_half;
    let quarter = edk_half / 4;
    if edk_half > 0 && edk_recent_bps < quarter && bt_recent_bps >= bt_half / 2 {
        let reserved = (edk_recent_bps.saturating_mul(2))
            .max(total / 8)
            .min(edk_half)
            .max(1);
        return (Some(reserved), Some(total - reserved));
    }
    if bt_half > 0 && bt_recent_bps < bt_half / 4 && edk_recent_bps >= edk_half / 2 {
        let reserved = (bt_recent_bps.saturating_mul(2))
            .max(total / 8)
            .min(bt_half)
            .max(1);
        return (Some(total - reserved), Some(reserved));
    }
    (Some(edk_half), Some(bt_half))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn unlimited_does_not_block_and_counts_bytes() {
        let bucket = TokenBucket::new(None);
        let start = Instant::now();
        bucket.acquire(100_000);
        assert!(start.elapsed() < Duration::from_millis(50));
        assert_eq!(bucket.consumed_bytes(), 100_000);
    }

    #[test]
    fn limited_bucket_spaces_acquires() {
        let bucket = TokenBucket::new(Some(10_000));
        let start = Instant::now();
        bucket.acquire(5_000);
        let first = start.elapsed();
        bucket.acquire(5_000);
        let total = start.elapsed();
        assert!(first >= Duration::from_millis(100), "{first:?}");
        assert!(total >= Duration::from_millis(500), "{total:?}");
        assert!(total < Duration::from_secs(2), "{total:?}");
    }

    #[test]
    fn limited_bucket_handles_chunks_larger_than_one_second_budget() {
        let bucket = TokenBucket::new(Some(1_000));
        let start = Instant::now();
        bucket.acquire(2_000);
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(1_000), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    }

    #[test]
    fn blocked_bucket_wakes_when_limit_changes() {
        let bucket = Arc::new(TokenBucket::new(Some(0)));
        let worker = {
            let bucket = Arc::clone(&bucket);
            thread::spawn(move || bucket.acquire(10))
        };
        thread::sleep(Duration::from_millis(30));
        bucket.set_limit(None);
        worker.join().unwrap();
        assert_eq!(bucket.consumed_bytes(), 10);
    }

    #[test]
    fn token_bucket_reports_and_updates_limit_for_shared_writes() {
        let bucket = TokenBucket::new(Some(4_096));
        assert_eq!(bucket.limit_bps(), Some(4_096));
        bucket.acquire(1_024);
        assert_eq!(bucket.consumed_bytes(), 1_024);
        bucket.set_limit(Some(8_192));
        assert_eq!(bucket.limit_bps(), Some(8_192));
        bucket.set_limit(None);
        assert_eq!(bucket.limit_bps(), None);
        bucket.acquire(512);
        assert_eq!(bucket.consumed_bytes(), 1_536);
        // Zero keeps the shared limiter blocked until reconfigured or disabled.
        bucket.set_limit(Some(0));
        assert_eq!(bucket.limit_bps(), Some(0));
        bucket.set_limit(None);
    }

    #[test]
    fn allocates_shared_budget_fairly() {
        assert_eq!(allocate_rate_limits(None, true, true, 0, 0), (None, None));
        assert_eq!(
            allocate_rate_limits(Some(100_000), true, false, 0, 0),
            (Some(99_999), Some(1))
        );
        assert_eq!(
            allocate_rate_limits(Some(100_000), false, true, 0, 0),
            (Some(1), Some(99_999))
        );
        assert_eq!(
            allocate_rate_limits(Some(100_000), true, true, 40_000, 40_000),
            (Some(50_000), Some(50_000))
        );
        // eDonkey is under-using its share, so BitTorrent gets the remainder.
        assert_eq!(
            allocate_rate_limits(Some(100_000), true, true, 5_000, 45_000),
            (Some(12_500), Some(87_500))
        );
        assert_eq!(
            allocate_rate_limits(Some(100_000), true, true, 45_000, 5_000),
            (Some(87_500), Some(12_500))
        );
    }
}
