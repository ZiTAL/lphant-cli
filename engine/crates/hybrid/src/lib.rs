//! Shared eDonkey + BitTorrent hybrid downloads.

pub mod bt;
pub mod file;

pub use bt::{BtHybridWorker, HybridBtConfig};
pub use file::{HybridFile, HybridSource, HybridSpec, HybridStats, BT_BLOCK_SIZE};
