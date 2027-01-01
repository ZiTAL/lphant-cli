//! eDonkey2000/eMule protocol constants.
//!
//! Ported from `Source/Kernel/eDonkey/Protocol.cs` of the GPL Lphant 1.01
//! source. Names and values are kept identical to simplify differential
//! testing against the 3.51 kernel oracle.

pub mod a4af;
pub mod client;
pub mod connection;
mod dead_sources;
pub mod download;
pub mod downloader;
pub mod obfuscation;
pub mod open_files;
pub mod packet;
pub mod part;
pub mod protocol;
pub mod reputation;
pub mod server;
pub mod servermet;
pub mod service;
pub mod shared;
pub mod source_queue;
pub mod tags;
pub mod udp;
pub mod upload;
pub mod uploader;

pub use a4af::*;
pub use client::*;
pub use connection::*;
pub use download::*;
pub use downloader::*;
pub use packet::*;
pub use part::*;
pub use protocol::*;
pub use reputation::*;
pub use server::*;
pub use servermet::*;
pub use service::Ed2kSearchHandle;
pub use shared::*;
pub use source_queue::*;
pub use tags::*;
pub use udp::*;
pub use upload::*;
pub use uploader::*;
