//! Minimal web front-end for the Lphant engine.
//!
//! This is the first M5 slice: a tiny blocking HTTP server that renders the
//! session state (status/downloads/servers) as HTML and JSON. The full
//! amuleweb-style pages and login are still pending.

pub mod server;

pub use server::*;
