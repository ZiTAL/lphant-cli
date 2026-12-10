//! Minimal web front-end for the Lphant engine.
//!
//! A tiny blocking HTTP server rendering the session state as HTML and JSON.
//! Pages follow the amuleweb templates of 1.09/3.51 (`LoginPage.asp`,
//! `WelcomePage.asp`, `DownloadsPage.asp`, `ServersPage.asp`,
//! `UploadsPage.asp`, `ConfigurationPage.asp`) and are also reachable under
//! their clean names (`/login`, `/downloads`, ...).

pub mod server;

pub use server::*;
