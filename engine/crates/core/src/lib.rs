//! Core primitives for the Lphant/Rust engine.
//!
//! Ported from the GPL Lphant 1.01 source (`Hash.cs`, `Protocol.cs`) and
//! validated against the verified 3.51 kernel oracle
//! (SHA-256 `20fb2ff1…d10a8b`).

pub mod config;
#[cfg(unix)]
pub mod control;
pub mod ed2k;
pub mod gaps;
pub mod md4;
pub mod md5;
pub mod page_cache;
pub mod partfile;
pub mod rate_limit;
