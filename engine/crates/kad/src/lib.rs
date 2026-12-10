//! Kademlia DHT model (M7): node IDs, XOR distance and routing table.

pub mod id;
pub mod routing;

pub use id::NodeId;
pub use routing::{Node, RoutingTable};
