//! Shared eDonkey + BitTorrent hybrid downloads.

pub mod bt;
pub mod file;
pub mod matching;

pub use bt::{BtHybridWorker, HybridBtConfig};
pub use file::{HybridFile, HybridSource, HybridSpec, HybridStats, BT_BLOCK_SIZE};
pub use matching::{
    canonical_name, format_ed2k_link, match_confidence, normalize_name, MatchConfidence,
};
