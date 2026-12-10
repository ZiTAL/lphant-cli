//! BitTorrent data model: bencode and `.torrent` metadata (M8).

pub mod bencode;
pub mod torrent;

pub use bencode::Value;
pub use torrent::{TorrentError, TorrentFile, TorrentInfo};
