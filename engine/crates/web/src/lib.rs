//! Minimal web front-end for the Lphant engine.
//!
//! A tiny blocking HTTP server rendering the session state as HTML and JSON.
//! In daemon mode `POST /control` forwards allow-listed download/BitTorrent
//! commands to the daemon control socket configured in
//! [`WebState::control_socket`]; in the foreground the pages show a notice
//! pointing at the CLI instead. Pages are served under clean canonical routes
//! (`/`, `/login`, `/downloads`, ...); historical amuleweb `.asp` aliases
//! (`LoginPage.asp`, `WelcomePage.asp`, ...) redirect to those routes.

pub mod i18n;
pub mod server;

pub use server::*;
