//! Kademlia DHT model (M7): node IDs, XOR distance and routing table.

pub mod id;
pub mod messages;
pub mod node;
pub mod routing;
pub mod service;
pub mod values;
mod wire;

pub use id::NodeId;
pub use messages::{
    bootstrap_targets, closest_contacts, handle_search_key, seed_routing_table, KadContact,
    KadMessage, KadOpcode, KADEMLIA_VERSION, KAD_PROTOCOL, KAD_PROTOCOL_COMPRESSED,
    KAD_REQUEST_FIND_NODE, KAD_REQUEST_FIND_VALUE, KAD_REQUEST_STORE,
};
pub use node::KadNode;
pub use routing::{Node, RoutingTable};
pub use service::{KadService, KadStatus};
pub use values::{KadKeyword, KadNote, KadSource, KadValue, ValueStore};
