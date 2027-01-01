//! BitTorrent: bencode, `.torrent` metadata (M8), the HTTP tracker
//! `announce` client (T11), and the peer wire protocol with piece
//! manager (T12).

pub mod bencode;
pub mod peer;
pub mod piece;
pub mod session;
pub mod sha1;
pub mod torrent;
pub mod tracker;
pub mod udp_tracker;

pub use bencode::Value;
pub use peer::{
    connect, download_all, download_piece, exchange_handshake, read_handshake, read_message,
    write_handshake, write_message, Handshake, Message, PeerError,
};
pub use piece::{PieceError, PieceManager};
pub use session::{
    inspect_fastresume_bitv, sanitize_tracker_url, BtConfig, BtDhtStats, BtError,
    BtFastresumeReport, BtPeer, BtSession, BtTorrent, BtTrackerProbe,
};
pub use sha1::sha1;
pub use torrent::{TorrentError, TorrentFile, TorrentInfo};
pub use tracker::{
    announce, announce_url, announce_with_timeout, AnnounceEvent, AnnounceRequest,
    AnnounceResponse, TrackerError, TrackerPeer,
};
pub use udp_tracker::{announce_tracker_with_timeout, announce_udp, announce_udp_with_timeout};
