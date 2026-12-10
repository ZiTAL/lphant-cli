//! CLI session state and command rendering.
//!
//! Wires the parsed commands to the pieces that already work (`config.xml` and
//! `server.met`). Network commands are reported as not implemented until the
//! connection layer is integrated.

use std::fmt::Write as _;
use std::path::Path;

use lphant_core::config::{Config, Value};
use lphant_ed2k::download::DownloadQueue;
use lphant_ed2k::servermet::{parse_server_met, ServerMetEntry};

use crate::command::{help_text, Command};

pub struct Session {
    pub config: Config,
    pub servers: Vec<ServerMetEntry>,
    pub downloads: DownloadQueue,
}

impl Session {
    pub fn new(config: Config, servers: Vec<ServerMetEntry>) -> Self {
        Self {
            config,
            servers,
            downloads: DownloadQueue::new(),
        }
    }

    pub fn load(config_path: Option<&Path>, server_met_path: Option<&Path>) -> Self {
        let config = config_path
            .and_then(|path| Config::parse_file(path).ok())
            .unwrap_or_else(|| Config::new("0.02"));

        let servers = server_met_path
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| parse_server_met(&bytes).ok())
            .unwrap_or_default();

        Self::new(config, servers)
    }

    pub fn handle(&mut self, command: Command) -> String {
        match command {
            Command::Exit | Command::Empty => String::new(),
            Command::Help => help_text().to_string(),
            Command::Config => self.render_config(),
            Command::Status => self.render_status(),
            Command::Servers { limit } => self.render_servers(limit),
            other => format!("not implemented yet: {other:?}\n"),
        }
    }

    pub fn render_config(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "lphant config");
        for property in &self.config.properties {
            let _ = writeln!(out, "{} = {}", property.key, format_value(&property.value));
        }
        out
    }

    pub fn render_status(&self) -> String {
        format!(
            "Connected to: Not Connected (Files: {} Users: 0)\n\
             HighID: False\n\
             Downloaded:0(Webcache: 0)\n\
             Uploaded:0\n\
             Avg. Down speed:0\n\
             Download Speed:0\n\
             Upload Speed:0\n\
             Connections:0\n",
            self.downloads.len()
        )
    }

    pub fn render_servers(&self, limit: Option<usize>) -> String {
        if self.servers.is_empty() {
            return "No servers loaded (pass --server-met PATH)\n".to_string();
        }

        let limit = limit.unwrap_or(20).min(self.servers.len());
        let mut out = String::new();
        for (index, server) in self.servers.iter().take(limit).enumerate() {
            let name = server.name().unwrap_or("(unnamed)");
            let users = server
                .users()
                .map(|value| value.to_string())
                .unwrap_or_default();
            let files = server
                .files()
                .map(|value| value.to_string())
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "{index:>4}: {name} ({ip}:{port}) users={users} files={files}",
                ip = format_ip(server.ip),
                port = server.port
            );
        }
        out
    }
}

fn format_value(value: &Value) -> String {
    match value {
        Value::Bool(value) => if *value { "True" } else { "False" }.to_string(),
        Value::Int(value) => value.to_string(),
        Value::UInt(value) => value.to_string(),
        Value::Short(value) => value.to_string(),
        Value::UShort(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
        Value::String(value) => value.clone(),
        Value::StringArray(values) => values.join(", "),
    }
}

fn format_ip(ip: u32) -> String {
    let bytes = ip.to_le_bytes();
    format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_config_and_status() {
        let mut config = Config::new("0.02");
        config.set("Language", "string", Value::String("en-US".into()));
        config.set("MaxConnections", "int", Value::Int(140));

        let session = Session::new(config, Vec::new());
        let config_text = session.render_config();
        assert!(config_text.contains("Language = en-US"));
        assert!(config_text.contains("MaxConnections = 140"));

        let status = session.render_status();
        assert!(status.contains("Connected to: Not Connected (Files: 0"));
        assert!(status.contains("HighID: False"));
    }

    #[test]
    fn formats_ip_little_endian() {
        assert_eq!(format_ip(0xC3F5_F4F3_u32.swap_bytes()), "195.245.244.243");
    }
}
