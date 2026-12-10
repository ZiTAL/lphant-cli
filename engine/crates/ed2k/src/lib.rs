//! eDonkey2000/eMule protocol constants.
//!
//! Ported from `Source/Kernel/eDonkey/Protocol.cs` of the GPL Lphant 1.01
//! source. Names and values are kept identical to simplify differential
//! testing against the 3.51 kernel oracle.

pub mod part;
pub mod protocol;
pub mod tags;

pub use part::*;
pub use protocol::*;
pub use tags::*;
