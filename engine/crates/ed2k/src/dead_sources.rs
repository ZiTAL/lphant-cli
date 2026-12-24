//! Per-file dead-source quarantine (aMule-style `DeadSourceList`).
//!
//! A source that fails for a file is kept out of the candidate set for a
//! bounded TTL. Transient failures start short and grow exponentially;
//! deterministic protocol failures stay quarantined longer. Success removes
//! the entry immediately and expired entries are purged lazily.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::client::Source;

/// Hard upper bound for dead entries retained for one file.
pub(crate) const MAX_DEAD_SOURCES_PER_FILE: usize = 1_000;
const TRANSIENT_BASE_TTL: Duration = Duration::from_secs(60);
const TRANSIENT_MAX_TTL: Duration = Duration::from_secs(60 * 60);
const HARD_TTL: Duration = Duration::from_secs(30 * 60);
const MAX_TRANSIENT_EXPONENT: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureKind {
    /// Timeout, reset, EOF, refused connection, or another retryable error.
    Transient,
    /// Protocol/hash failure or a peer explicitly reporting no file.
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeadSource {
    pub failures: u32,
    pub expires_at: Instant,
    pub kind: FailureKind,
}

#[derive(Debug, Default)]
pub(crate) struct DeadSources {
    files: HashMap<[u8; 16], HashMap<(u32, u16), DeadSource>>,
}

impl DeadSources {
    pub(crate) fn ttl_for(kind: FailureKind, failures: u32) -> Duration {
        match kind {
            FailureKind::Hard => HARD_TTL,
            FailureKind::Transient => {
                let exponent = failures.saturating_sub(1).min(MAX_TRANSIENT_EXPONENT);
                let seconds = TRANSIENT_BASE_TTL
                    .as_secs()
                    .saturating_mul(1u64 << exponent)
                    .min(TRANSIENT_MAX_TTL.as_secs());
                Duration::from_secs(seconds)
            }
        }
    }

    /// Marks `source` dead for `file_hash`, returning the applied TTL.
    pub(crate) fn mark_dead(
        &mut self,
        file_hash: &[u8; 16],
        source: Source,
        kind: FailureKind,
        now: Instant,
    ) -> Duration {
        let key = (source.ip, source.port);
        let file = self.files.entry(*file_hash).or_default();
        let failures = file
            .get(&key)
            .map(|entry| entry.failures.saturating_add(1))
            .unwrap_or(1);
        let ttl = Self::ttl_for(kind, failures);
        file.insert(
            key,
            DeadSource {
                failures,
                expires_at: now + ttl,
                kind,
            },
        );
        while file.len() > MAX_DEAD_SOURCES_PER_FILE {
            let Some(oldest) = file
                .iter()
                .min_by_key(|(_, entry)| entry.expires_at)
                .map(|(key, _)| *key)
            else {
                break;
            };
            file.remove(&oldest);
        }
        ttl
    }

    /// Removes all expired entries and empty per-file maps.
    pub(crate) fn purge_expired(&mut self, now: Instant) -> usize {
        let mut removed = 0;
        self.files.retain(|_, file| {
            let before = file.len();
            file.retain(|_, entry| entry.expires_at > now);
            removed += before - file.len();
            !file.is_empty()
        });
        removed
    }

    pub(crate) fn is_dead(&self, file_hash: &[u8; 16], source: &Source, now: Instant) -> bool {
        self.files
            .get(file_hash)
            .and_then(|file| file.get(&(source.ip, source.port)))
            .is_some_and(|entry| entry.expires_at > now)
    }

    pub(crate) fn note_success(&mut self, file_hash: &[u8; 16], source: &Source) -> bool {
        let Some(file) = self.files.get_mut(file_hash) else {
            return false;
        };
        let removed = file.remove(&(source.ip, source.port)).is_some();
        if file.is_empty() {
            self.files.remove(file_hash);
        }
        removed
    }

    pub(crate) fn failures(&self, file_hash: &[u8; 16], ip: u32, port: u16, now: Instant) -> u32 {
        self.files
            .get(file_hash)
            .and_then(|file| file.get(&(ip, port)))
            .filter(|entry| entry.expires_at > now)
            .map_or(0, |entry| entry.failures)
    }

    pub(crate) fn remaining(
        &self,
        file_hash: &[u8; 16],
        ip: u32,
        port: u16,
        now: Instant,
    ) -> Option<Duration> {
        self.files
            .get(file_hash)
            .and_then(|file| file.get(&(ip, port)))
            .filter(|entry| entry.expires_at > now)
            .map(|entry| entry.expires_at.saturating_duration_since(now))
    }

    pub(crate) fn next_expiry(&self, file_hash: &[u8; 16], now: Instant) -> Option<Instant> {
        self.files.get(file_hash).and_then(|file| {
            file.values()
                .filter(|entry| entry.expires_at > now)
                .map(|entry| entry.expires_at)
                .min()
        })
    }

    pub(crate) fn len_for_file(&self, file_hash: &[u8; 16], now: Instant) -> usize {
        self.files.get(file_hash).map_or(0, |file| {
            file.values().filter(|entry| entry.expires_at > now).count()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(port: u16) -> Source {
        Source::plain(u32::from_le_bytes([10, 0, 0, 1]), port)
    }

    #[test]
    fn transient_ttl_grows_and_caps_while_hard_uses_fixed_ttl() {
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 1),
            Duration::from_secs(60)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 2),
            Duration::from_secs(120)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 3),
            Duration::from_secs(240)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 4),
            Duration::from_secs(480)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 5),
            Duration::from_secs(960)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 6),
            Duration::from_secs(1920)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 7),
            Duration::from_secs(3600)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Transient, 99),
            Duration::from_secs(3600)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Hard, 1),
            Duration::from_secs(1800)
        );
        assert_eq!(
            DeadSources::ttl_for(FailureKind::Hard, 10),
            Duration::from_secs(1800)
        );
    }

    #[test]
    fn quarantines_per_file_and_expires_after_ttl() {
        let mut dead = DeadSources::default();
        let started = Instant::now();
        let file_a = [0xAA; 16];
        let file_b = [0xBB; 16];
        let peer = source(5000);

        dead.mark_dead(&file_a, peer, FailureKind::Transient, started);
        assert!(dead.is_dead(&file_a, &peer, started));
        assert!(!dead.is_dead(&file_b, &peer, started));
        assert_eq!(dead.len_for_file(&file_a, started), 1);
        assert_eq!(
            dead.next_expiry(&file_a, started),
            Some(started + Duration::from_secs(60))
        );

        let before_expiry = started + Duration::from_secs(59);
        assert!(dead.is_dead(&file_a, &peer, before_expiry));
        let at_expiry = started + Duration::from_secs(60);
        assert!(!dead.is_dead(&file_a, &peer, at_expiry));
        assert_eq!(dead.purge_expired(at_expiry), 1);
        assert_eq!(dead.len_for_file(&file_a, at_expiry), 0);
    }

    #[test]
    fn repeated_failures_extend_ttl_until_cap_and_success_clears_entry() {
        let mut dead = DeadSources::default();
        let file = [0xCC; 16];
        let peer = source(5001);
        let now = Instant::now();

        assert_eq!(
            dead.mark_dead(&file, peer, FailureKind::Transient, now),
            Duration::from_secs(60)
        );
        assert_eq!(
            dead.mark_dead(&file, peer, FailureKind::Transient, now),
            Duration::from_secs(120)
        );
        for _ in 0..10 {
            dead.mark_dead(&file, peer, FailureKind::Transient, now);
        }
        assert_eq!(
            dead.mark_dead(&file, peer, FailureKind::Transient, now),
            Duration::from_secs(3600)
        );
        assert_eq!(dead.failures(&file, peer.ip, peer.port, now), 13);
        assert!(dead.remaining(&file, peer.ip, peer.port, now).is_some());

        assert!(dead.note_success(&file, &peer));
        assert!(!dead.is_dead(&file, &peer, now));
        assert_eq!(dead.failures(&file, peer.ip, peer.port, now), 0);
        assert!(!dead.note_success(&file, &peer));
    }

    #[test]
    fn hard_failure_quarantine_is_longer_than_transient() {
        let mut dead = DeadSources::default();
        let file = [0xDD; 16];
        let peer = source(5002);
        let now = Instant::now();
        dead.mark_dead(&file, peer, FailureKind::Hard, now);
        let after_transient = now + Duration::from_secs(60);
        assert!(dead.is_dead(&file, &peer, after_transient));
        let after_hard = now + Duration::from_secs(1800);
        assert!(!dead.is_dead(&file, &peer, after_hard));
    }

    #[test]
    fn dead_list_is_bounded_per_file() {
        let mut dead = DeadSources::default();
        let file = [0xEE; 16];
        let now = Instant::now();
        for port in 0..(MAX_DEAD_SOURCES_PER_FILE as u16 + 20) {
            dead.mark_dead(&file, source(10_000 + port), FailureKind::Transient, now);
        }
        assert_eq!(dead.len_for_file(&file, now), MAX_DEAD_SOURCES_PER_FILE);
    }
}
