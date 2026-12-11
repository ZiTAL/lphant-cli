//! Minimal web front-end for the Lphant engine.
//!
//! A tiny blocking HTTP server rendering the session state as HTML and JSON.
//! In daemon mode `POST /control` forwards allow-listed download/BitTorrent
//! commands to the daemon control socket configured in
//! [`WebState::control_socket`]; in the foreground the pages show a notice
//! pointing at the CLI instead. Pages follow the amuleweb templates of 1.09/3.51 (`LoginPage.asp`,
//! `WelcomePage.asp`, `DownloadsPage.asp`, `ServersPage.asp`,
//! `UploadsPage.asp`, `ConfigurationPage.asp`) and are also reachable under
//! their clean names (`/login`, `/downloads`, ...).

pub mod server;

pub use server::*;
