//! BitTorrent: bencode, `.torrent` metadata (M8) and the HTTP tracker
//! `announce` client (T11).

pub mod bencode;
pub mod torrent;
pub mod tracker;

pub use bencode::Value;
pub use torrent::{TorrentError, TorrentFile, TorrentInfo};
pub use tracker::{
    announce, announce_url, announce_with_timeout, AnnounceEvent, AnnounceRequest,
    AnnounceResponse, TrackerError, TrackerPeer,
};
