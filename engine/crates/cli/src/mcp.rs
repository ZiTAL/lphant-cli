//! Minimal Model Context Protocol (MCP) server over stdio for lphant-engine.
//!
//! The server speaks newline-delimited JSON-RPC 2.0 on stdin/stdout and
//! forwards tool calls to the running daemon's Unix control socket. Keeping it
//! in-process avoids shelling out and gives MCP clients typed tools for
//! status, files, shared files, searches, downloads and BitTorrent controls.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

const MCP_PROTOCOL_VERSION: &str = "2024-11-05";
const SOCKET_TIMEOUT: Duration = Duration::from_secs(15);

/// Serves MCP JSON-RPC messages from stdin until EOF.
pub fn run_stdio(socket: PathBuf) -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_line(&socket, &line) {
            serde_json::to_writer(&mut stdout, &response)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

/// Handles one raw JSON-RPC line (used by `run_stdio` and unit tests).
pub fn handle_line(socket: &Path, line: &str) -> Option<Value> {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(_) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": "Parse error" }
            }));
        }
    };
    handle_request(socket, &request)
}

/// Handles one parsed JSON-RPC request; notifications (no `id`) return `None`.
pub fn handle_request(socket: &Path, request: &Value) -> Option<Value> {
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(Value::as_str);
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let response = |result: Value| {
        id.as_ref().map(|id| {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result
            })
        })
    };
    let error = |code: i64, message: String| {
        id.as_ref().map(|id| {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message }
            })
        })
    };
    let Some(method) = method else {
        return error(-32600, "Invalid Request: missing method".to_string());
    };
    match method {
        "initialize" => {
            let protocol = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_PROTOCOL_VERSION);
            response(json!({
                "protocolVersion": protocol,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": {
                    "name": "lphant",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }))
        }
        "notifications/initialized" | "initialized" => None,
        "ping" => response(json!({})),
        "tools/list" => response(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return error(-32602, "Invalid params: missing tool name".to_string());
            };
            let empty = json!({});
            let arguments = params.get("arguments").unwrap_or(&empty);
            match dispatch_tool(socket, name, arguments) {
                Ok((text, is_error)) => response(json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": is_error
                })),
                Err(message) => error(-32602, message),
            }
        }
        "resources/list" => response(json!({ "resources": [] })),
        "prompts/list" => response(json!({ "prompts": [] })),
        other => error(-32601, format!("Method not found: {other}")),
    }
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "lphant_status",
            "description": "Show lphant engine status: connected server, downloaded/uploaded totals and current speeds.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "lphant_files",
            "description": "List the eDonkey/Kad download queue with size, progress, source counts and speed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filter": {
                        "type": "string",
                        "enum": ["all", "downloading", "started", "stopped"],
                        "description": "Optional queue filter (default all)."
                    }
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_shared",
            "description": "List files currently shared by the engine.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "lphant_search",
            "description": "Search eDonkey and Kad for a query. Returns numbered results for both engines; set download_all=true to queue every result found.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "File name or keyword to search." },
                    "download_all": {
                        "type": "boolean",
                        "description": "Queue all eDonkey and Kad results found (default false)."
                    }
                },
                "required": ["query"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_download",
            "description": "Queue one result from the last eDonkey or Kad search.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 0 },
                    "engine": { "type": "string", "enum": ["ed2k", "kad"], "default": "ed2k" }
                },
                "required": ["index"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_add_link",
            "description": "Add an eDonkey ed2k:// link to the download queue.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "link": { "type": "string", "description": "ed2k://|file|...|/ link" }
                },
                "required": ["link"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_bittorrent_list",
            "description": "List managed BitTorrent torrents with state, progress and upload speed.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "lphant_bittorrent_action",
            "description": "Pause, resume or remove a managed BitTorrent torrent by id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["pause", "resume", "remove"] },
                    "id": { "type": "integer", "minimum": 0 },
                    "delete_files": {
                        "type": "boolean",
                        "description": "Only for remove: also delete downloaded files (default false)."
                    }
                },
                "required": ["action", "id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_sources",
            "description": "List known/active sources for a queued download index.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 0 },
                    "only_downloading": {
                        "type": "boolean",
                        "description": "Only show the currently transferring source (default false)."
                    }
                },
                "required": ["index"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_fileinfo",
            "description": "Show detailed information for a queued download index (chunks, sizes, sources, errors).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 0 }
                },
                "required": ["index"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_uploads",
            "description": "List current upload slots with uploaded bytes and speed.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "lphant_config",
            "description": "Read configuration (all keys, or one key) or set a key value.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "key": { "type": "string", "description": "Configuration key (e.g. MaxUploadRate)." },
                    "value": { "type": "string", "description": "New value for key; omit to read." }
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_kad",
            "description": "Show Kad status (id, nodes, value keys).",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "lphant_stop",
            "description": "Stop one queued download by index or all downloads.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 0 },
                    "all": { "type": "boolean", "description": "Stop every queued download." }
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_resume",
            "description": "Resume one queued download by index or all downloads.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 0 },
                    "all": { "type": "boolean", "description": "Resume every queued download." }
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_cancel",
            "description": "Cancel/remove one queued download by index (keeps completed files on disk).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 0 }
                },
                "required": ["index"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_match",
            "description": "Find cross-network eDonkey/Kad candidates for a managed torrent.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "torrent_id": { "type": "integer", "minimum": 0 },
                    "query": { "type": "string", "description": "Optional search text override." }
                },
                "required": ["torrent_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_match_attach",
            "description": "Attach one cross-network candidate to a managed torrent.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "torrent_id": { "type": "integer", "minimum": 0 },
                    "index": { "type": "integer", "minimum": 0 }
                },
                "required": ["torrent_id", "index"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_bt_add",
            "description": "Add a torrent magnet/URL or local .torrent path to the BitTorrent session.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string", "description": "magnet:..., http(s) URL, or local .torrent path." }
                },
                "required": ["target"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_bt_trackers",
            "description": "Show configured trackers for a managed BitTorrent torrent id.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "integer", "minimum": 0 } },
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_bt_probe",
            "description": "Probe configured trackers for a managed BitTorrent torrent id.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "integer", "minimum": 0 } },
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "lphant_bt_dht",
            "description": "Show BitTorrent DHT diagnostics.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
    ]
}

fn dispatch_tool(socket: &Path, name: &str, arguments: &Value) -> Result<(String, bool), String> {
    match name {
        "lphant_status" => Ok(socket_tool(socket, "status")),
        "lphant_files" => {
            let filter = optional_string(arguments, "filter")?.unwrap_or_else(|| "all".into());
            let command = match filter.as_str() {
                "all" => "files".to_string(),
                "downloading" => "files /d".to_string(),
                "started" => "files /started".to_string(),
                "stopped" => "files /stopped".to_string(),
                other => return Err(format!("Invalid filter: {other}")),
            };
            Ok(socket_tool(socket, &command))
        }
        "lphant_shared" => Ok(socket_tool(socket, "shared")),
        "lphant_search" => tool_search(socket, arguments),
        "lphant_download" => tool_download(socket, arguments),
        "lphant_add_link" => {
            let link = required_string(arguments, "link")?;
            if !link.starts_with("ed2k://") {
                return Err("link must start with ed2k://".to_string());
            }
            Ok(socket_tool(socket, &link))
        }
        "lphant_bittorrent_list" => Ok(socket_tool(socket, "bt")),
        "lphant_bittorrent_action" => tool_bittorrent_action(socket, arguments),
        "lphant_sources" => {
            let index = required_usize(arguments, "index")?;
            let only = arguments
                .get("only_downloading")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let command = if only {
                format!("sources {index} /D")
            } else {
                format!("sources {index}")
            };
            Ok(socket_tool(socket, &command))
        }
        "lphant_fileinfo" => {
            let index = required_usize(arguments, "index")?;
            Ok(socket_tool(socket, &format!("fileinfo {index}")))
        }
        "lphant_uploads" => Ok(socket_tool(socket, "uploads")),
        "lphant_config" => tool_config(socket, arguments),
        "lphant_kad" => Ok(socket_tool(socket, "kad")),
        "lphant_stop" => tool_stop_resume(socket, arguments, "stop"),
        "lphant_resume" => tool_stop_resume(socket, arguments, "resume"),
        "lphant_cancel" => {
            let index = required_usize(arguments, "index")?;
            Ok(socket_tool(socket, &format!("cancel {index}")))
        }
        "lphant_match" => {
            let torrent_id = required_usize(arguments, "torrent_id")?;
            let query = optional_string(arguments, "query")?;
            let command = match query.filter(|value| !value.trim().is_empty()) {
                Some(query) => format!("match-torrent {torrent_id} {}", query.trim()),
                None => format!("match-torrent {torrent_id}"),
            };
            Ok(socket_tool(socket, &command))
        }
        "lphant_match_attach" => {
            let torrent_id = required_usize(arguments, "torrent_id")?;
            let index = required_usize(arguments, "index")?;
            Ok(socket_tool(
                socket,
                &format!("match-attach {torrent_id} {index}"),
            ))
        }
        "lphant_bt_add" => {
            let target = required_string(arguments, "target")?;
            if target.trim().is_empty() || target.chars().any(char::is_control) {
                return Err("target must not be empty or contain control characters".to_string());
            }
            Ok(socket_tool(socket, &format!("bt add {}", target.trim())))
        }
        "lphant_bt_trackers" => {
            let id = required_usize(arguments, "id")?;
            Ok(socket_tool(socket, &format!("bt trackers {id}")))
        }
        "lphant_bt_probe" => {
            let id = required_usize(arguments, "id")?;
            Ok(socket_tool(socket, &format!("bt probe {id}")))
        }
        "lphant_bt_dht" => Ok(socket_tool(socket, "bt dht")),
        other => Err(format!("Unknown tool: {other}")),
    }
}

fn tool_search(socket: &Path, arguments: &Value) -> Result<(String, bool), String> {
    let query = required_string(arguments, "query")?;
    let query = query.trim();
    if query.is_empty() {
        return Err("query must not be empty".to_string());
    }
    let download_all = arguments
        .get("download_all")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ed2k = call_socket(socket, &format!("search {query}"))?;
    let kad_key = kad_keyword_key(query);
    let kad = call_socket(socket, &format!("kad searchkey {kad_key}"))?;
    let ed2k_indices = parse_ed2k_indices(&ed2k);
    let kad_count = parse_kad_count(&kad);
    let mut out = format!("eDonkey results:\n{ed2k}\nKad results:\n{kad}");
    if download_all {
        out.push_str("\nQueued downloads:\n");
        for index in ed2k_indices {
            match call_socket(socket, &format!("download {index}")) {
                Ok(reply) => {
                    out.push_str(&format!("[ed2k {index}] {}", reply.trim_end()));
                    out.push('\n');
                }
                Err(error) => {
                    out.push_str(&format!("[ed2k {index}] error: {error}\n"));
                }
            }
        }
        for index in 0..kad_count {
            match call_socket(socket, &format!("kad download {index}")) {
                Ok(reply) => {
                    out.push_str(&format!("[kad {index}] {}", reply.trim_end()));
                    out.push('\n');
                }
                Err(error) => {
                    out.push_str(&format!("[kad {index}] error: {error}\n"));
                }
            }
        }
    }
    let is_error =
        ed2k.trim_start().starts_with("search:") || kad.trim_start().starts_with("kad searchkey:");
    Ok((out, is_error))
}

fn tool_download(socket: &Path, arguments: &Value) -> Result<(String, bool), String> {
    let index = required_usize(arguments, "index")?;
    let engine = optional_string(arguments, "engine")?.unwrap_or_else(|| "ed2k".into());
    let command = match engine.as_str() {
        "ed2k" => format!("download {index}"),
        "kad" => format!("kad download {index}"),
        other => return Err(format!("Invalid engine: {other}")),
    };
    let reply = call_socket(socket, &command)?;
    let is_error = reply.trim_start().starts_with("download:")
        || reply.trim_start().starts_with("kad download:");
    Ok((reply, is_error))
}

fn tool_bittorrent_action(socket: &Path, arguments: &Value) -> Result<(String, bool), String> {
    let action = required_string(arguments, "action")?;
    let id = required_usize(arguments, "id")?;
    let command = match action.as_str() {
        "pause" => format!("bt pause {id}"),
        "resume" => format!("bt resume {id}"),
        "remove" => {
            let delete = arguments
                .get("delete_files")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if delete {
                format!("bt remove {id} /delete")
            } else {
                format!("bt remove {id}")
            }
        }
        other => return Err(format!("Invalid BitTorrent action: {other}")),
    };
    Ok(socket_tool(socket, &command))
}

fn tool_config(socket: &Path, arguments: &Value) -> Result<(String, bool), String> {
    let key = optional_string(arguments, "key")?;
    let value = optional_string(arguments, "value")?;
    match (key, value) {
        (None, None) => Ok(socket_tool(socket, "config")),
        (Some(key), None) => {
            validate_config_key(&key)?;
            let all = call_socket(socket, "config")?;
            let prefix = format!("{key} = ");
            let matches: Vec<&str> = all
                .lines()
                .filter(|line| line.trim_start().starts_with(&prefix))
                .collect();
            if matches.is_empty() {
                Ok((format!("{key} not found\n"), true))
            } else {
                let mut out = matches.join("\n");
                out.push('\n');
                Ok((out, false))
            }
        }
        (Some(key), Some(value)) => {
            validate_config_key(&key)?;
            if value.is_empty() || value.chars().any(char::is_control) {
                return Err("value must not be empty or contain control characters".to_string());
            }
            Ok(socket_tool(socket, &format!("setconfig {key} {value}")))
        }
        (None, Some(_)) => Err("value requires a key".to_string()),
    }
}

fn validate_config_key(key: &str) -> Result<(), String> {
    if key.is_empty()
        || !key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return Err("invalid configuration key".to_string());
    }
    Ok(())
}

fn tool_stop_resume(
    socket: &Path,
    arguments: &Value,
    verb: &str,
) -> Result<(String, bool), String> {
    let all = arguments
        .get("all")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let command = if all {
        format!("{verb} /all")
    } else {
        let index = required_usize(arguments, "index")?;
        format!("{verb} {index}")
    };
    Ok(socket_tool(socket, &command))
}

fn socket_tool(socket: &Path, command: &str) -> (String, bool) {
    match call_socket(socket, command) {
        Ok(text) => {
            let trimmed = text.trim_start();
            let is_error = trimmed.starts_with("error:")
                || trimmed.starts_with("addlink:")
                || trimmed.starts_with("download:")
                || trimmed.starts_with("kad download:")
                || trimmed.starts_with("bt remove:")
                || trimmed.starts_with("bt pause:")
                || trimmed.starts_with("bt resume:")
                || trimmed.starts_with("sources:")
                || trimmed.starts_with("fileinfo:")
                || trimmed.starts_with("setconfig:")
                || trimmed.starts_with("cancel:")
                || trimmed.starts_with("stop:")
                || trimmed.starts_with("resume:")
                || trimmed.starts_with("kad:")
                || trimmed.starts_with("bt add:")
                || trimmed.starts_with("bt trackers:")
                || trimmed.starts_with("bt probe:")
                || trimmed.starts_with("bt dht:")
                || trimmed.starts_with("match-torrent:")
                || trimmed.starts_with("match-attach:")
                || trimmed.starts_with("attach:");
            (text, is_error)
        }
        Err(error) => (format!("control socket error: {error}"), true),
    }
}

fn call_socket(socket: &Path, command: &str) -> Result<String, String> {
    if command.is_empty() || command.contains(['\r', '\n']) {
        return Err("invalid control command".to_string());
    }
    crate::daemon::request_with_timeout(socket, command, SOCKET_TIMEOUT)
        .map_err(|error| error.to_string())
}

fn required_string(arguments: &Value, key: &str) -> Result<String, String> {
    let value = arguments
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string argument: {key}"))?;
    if value.contains(['\r', '\n']) {
        return Err(format!("invalid characters in {key}"));
    }
    Ok(value.to_string())
}

fn optional_string(arguments: &Value, key: &str) -> Result<Option<String>, String> {
    match arguments.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => {
            if value.contains(['\r', '\n']) {
                return Err(format!("invalid characters in {key}"));
            }
            Ok(Some(value.clone()))
        }
        Some(_) => Err(format!("{key} must be a string")),
    }
}

fn required_usize(arguments: &Value, key: &str) -> Result<usize, String> {
    let value = arguments
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("missing non-negative integer argument: {key}"))?;
    usize::try_from(value).map_err(|_| format!("{key} is too large"))
}

fn parse_ed2k_indices(text: &str) -> Vec<usize> {
    let mut indices = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if let Some((prefix, _)) = line.split_once(": ") {
            if let Ok(index) = prefix.parse::<usize>() {
                if !indices.contains(&index) {
                    indices.push(index);
                }
            }
        }
    }
    indices
}

fn parse_kad_count(text: &str) -> usize {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("kad: ") {
            if let Some((count, _)) = rest.split_once(" keyword result") {
                if let Ok(count) = count.trim().parse::<usize>() {
                    return count;
                }
            }
        }
    }
    0
}

fn kad_keyword_key(query: &str) -> String {
    let digest = lphant_core::md4::md4(query.as_bytes());
    let mut bytes = [0u8; 16];
    for index in 0..4 {
        let base = index * 4;
        bytes[base..base + 4].copy_from_slice(&[
            digest[base + 3],
            digest[base + 2],
            digest[base + 1],
            digest[base],
        ]);
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::thread;

    fn temp_socket(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "lphant-mcp-{tag}-{}-{nanos}.sock",
            std::process::id()
        ))
    }

    fn spawn_mock(
        socket: &Path,
        replies: Vec<(&'static str, &'static str)>,
    ) -> (Arc<Mutex<Vec<String>>>, thread::JoinHandle<()>) {
        let listener = UnixListener::bind(socket).unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen_clone = Arc::clone(&seen);
        let handle = thread::spawn(move || {
            for (expected, reply) in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                reader.read_line(&mut line).unwrap();
                let trimmed = line.trim_end().to_string();
                assert_eq!(trimmed, expected);
                seen_clone.lock().unwrap().push(trimmed);
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        (seen, handle)
    }

    #[test]
    fn initialize_and_tools_list_expose_lphant_tools() {
        let socket = temp_socket("init");
        let init = handle_request(
            &socket,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05" }
            }),
        )
        .unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(init["result"]["serverInfo"]["name"], "lphant");
        assert!(init["result"]["capabilities"]["tools"].is_object());

        let notification = handle_request(
            &socket,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        );
        assert!(notification.is_none());

        let list = handle_request(
            &socket,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        )
        .unwrap();
        let names: Vec<&str> = list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        for expected in [
            "lphant_status",
            "lphant_files",
            "lphant_shared",
            "lphant_search",
            "lphant_download",
            "lphant_add_link",
            "lphant_bittorrent_list",
            "lphant_bittorrent_action",
            "lphant_sources",
            "lphant_fileinfo",
            "lphant_uploads",
            "lphant_config",
            "lphant_kad",
            "lphant_stop",
            "lphant_resume",
            "lphant_cancel",
            "lphant_match",
            "lphant_match_attach",
            "lphant_bt_add",
            "lphant_bt_trackers",
            "lphant_bt_probe",
            "lphant_bt_dht",
        ] {
            assert!(names.contains(&expected), "missing {expected}: {names:?}");
        }
    }

    #[test]
    fn status_tool_reads_control_socket() {
        let socket = temp_socket("status");
        let (_seen, server) = spawn_mock(&socket, vec![("status", "Connected to: Mock\n")]);
        let response = handle_request(
            &socket,
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "lphant_status", "arguments": {} }
            }),
        )
        .unwrap();
        assert_eq!(
            response["result"]["content"][0]["text"],
            "Connected to: Mock\n"
        );
        assert_eq!(response["result"]["isError"], false);
        server.join().unwrap();
        let _ = std::fs::remove_file(socket);
    }

    #[test]
    fn search_download_all_queues_both_engines() {
        let socket = temp_socket("search");
        let key = kad_keyword_key("foo");
        let kad_command: &'static str = Box::leak(format!("kad searchkey {key}").into_boxed_str());
        let (_seen, server) =
            spawn_mock(
                &socket,
                vec![
                (
                    "search foo",
                    "   0: first.bin (10 bytes) sources=2\n   1: second.bin (20 bytes) sources=1\n",
                ),
                (
                    kad_command,
                    "kad: 1 keyword result(s) for key\n  third.bin size=30 hash=00\n",
                ),
                ("download 0", "queued first.bin (10 bytes) with 2 source(s)\n"),
                ("download 1", "queued second.bin (20 bytes) with 1 source(s)\n"),
                ("kad download 0", "queued third.bin (30 bytes) from Kad with 1 source(s)\n"),
            ],
            );
        let response = handle_request(
            &socket,
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {
                    "name": "lphant_search",
                    "arguments": { "query": "foo", "download_all": true }
                }
            }),
        )
        .unwrap();
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("eDonkey results:"));
        assert!(text.contains("first.bin"));
        assert!(text.contains("Kad results:"));
        assert!(text.contains("[ed2k 0] queued first.bin"));
        assert!(text.contains("[ed2k 1] queued second.bin"));
        assert!(text.contains("[kad 0] queued third.bin"));
        assert_eq!(response["result"]["isError"], false);
        server.join().unwrap();
        let _ = std::fs::remove_file(socket);
    }

    #[test]
    fn rejects_command_injection_in_add_link() {
        let socket = temp_socket("inject");
        let invalid = handle_request(
            &socket,
            &json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": {
                    "name": "lphant_add_link",
                    "arguments": { "link": "ed2k://|file|a|1|0123456789abcdef0123456789abcdef|/\nshutdown" }
                }
            }),
        )
        .unwrap();
        assert!(invalid.get("error").is_some(), "{invalid}");

        let wrong_scheme = handle_request(
            &socket,
            &json!({
                "jsonrpc": "2.0",
                "id": 6,
                "method": "tools/call",
                "params": {
                    "name": "lphant_add_link",
                    "arguments": { "link": "status" }
                }
            }),
        )
        .unwrap();
        assert!(wrong_scheme.get("error").is_some(), "{wrong_scheme}");
    }

    #[test]
    fn expanded_tools_dispatch_control_commands() {
        let socket = temp_socket("expanded");
        let (_seen, server) = spawn_mock(
            &socket,
            vec![
                ("sources 2 /D", "   0: 1.2.3.4:4662\n"),
                ("fileinfo 1", "File info :\nName : movie.mkv\n"),
                ("uploads", "No uploads right now.\n"),
                (
                    "config",
                    "lphant config\nMaxUploadRate = 1024\nMaxConnections = 100\n",
                ),
                ("setconfig MaxUploadRate 2048", "MaxUploadRate = 2048\n"),
                ("cancel 0", "cancelled movie.mkv\n"),
                ("resume /all", "resumed 7 file(s)\n"),
                ("stop 0", "stopped 1 file(s)\n"),
                ("kad", "kad: nodes: 42\n"),
            ],
        );
        let call = |id: u64, name: &str, arguments: Value| {
            handle_request(
                &socket,
                &json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": { "name": name, "arguments": arguments }
                }),
            )
            .unwrap()
        };
        let sources = call(
            10,
            "lphant_sources",
            json!({ "index": 2, "only_downloading": true }),
        );
        assert!(sources["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("1.2.3.4"));
        let fileinfo = call(11, "lphant_fileinfo", json!({ "index": 1 }));
        assert!(fileinfo["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("movie.mkv"));
        let uploads = call(12, "lphant_uploads", json!({}));
        assert_eq!(uploads["result"]["isError"], false);
        let config = call(13, "lphant_config", json!({ "key": "MaxUploadRate" }));
        assert_eq!(
            config["result"]["content"][0]["text"],
            "MaxUploadRate = 1024\n"
        );
        let set = call(
            14,
            "lphant_config",
            json!({ "key": "MaxUploadRate", "value": "2048" }),
        );
        assert_eq!(set["result"]["isError"], false);
        let cancel = call(15, "lphant_cancel", json!({ "index": 0 }));
        assert!(cancel["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("cancelled"));
        let resume = call(16, "lphant_resume", json!({ "all": true }));
        assert!(resume["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("resumed"));
        let stop = call(17, "lphant_stop", json!({ "index": 0 }));
        assert!(stop["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("stopped"));
        let kad = call(18, "lphant_kad", json!({}));
        assert!(kad["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("nodes: 42"));
        server.join().unwrap();
        let _ = std::fs::remove_file(socket);
    }

    #[test]
    fn match_and_bittorrent_tools_dispatch() {
        let socket = temp_socket("btmatch");
        let (_seen, server) = spawn_mock(
            &socket,
            vec![
                ("match-torrent 0 mitologia vasca", "candidate 0: foo\n"),
                (
                    "match-attach 0 1",
                    "attached ed2k://link to torrent 0 (hybrid)\n",
                ),
                ("bt add magnet:?xt=urn:btih:abcdef", "bt: added torrent 2\n"),
                ("bt trackers 2", "trackers:\n  http://tracker\n"),
                ("bt probe 2", "probe:\n  http://tracker\n"),
                ("bt dht", "dht: enabled nodes=10\n"),
            ],
        );
        let call = |id: u64, name: &str, arguments: Value| {
            handle_request(
                &socket,
                &json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": { "name": name, "arguments": arguments }
                }),
            )
            .unwrap()
        };
        let matched = call(
            20,
            "lphant_match",
            json!({ "torrent_id": 0, "query": "mitologia vasca" }),
        );
        assert!(matched["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("candidate 0"));
        let attached = call(
            21,
            "lphant_match_attach",
            json!({ "torrent_id": 0, "index": 1 }),
        );
        assert_eq!(attached["result"]["isError"], false);
        let added = call(
            22,
            "lphant_bt_add",
            json!({ "target": "magnet:?xt=urn:btih:abcdef" }),
        );
        assert!(added["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("added torrent"));
        let trackers = call(23, "lphant_bt_trackers", json!({ "id": 2 }));
        assert!(trackers["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("http://tracker"));
        let probe = call(24, "lphant_bt_probe", json!({ "id": 2 }));
        assert_eq!(probe["result"]["isError"], false);
        let dht = call(25, "lphant_bt_dht", json!({}));
        assert!(dht["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("nodes=10"));
        server.join().unwrap();
        let _ = std::fs::remove_file(socket);
    }

    #[test]
    fn parse_errors_and_unknown_methods_use_jsonrpc_codes() {
        let socket = temp_socket("errors");
        let parse = handle_line(&socket, "{not json").unwrap();
        assert_eq!(parse["error"]["code"], -32700);
        let unknown = handle_request(
            &socket,
            &json!({ "jsonrpc": "2.0", "id": 7, "method": "nope" }),
        )
        .unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
        let unknown_tool = handle_request(
            &socket,
            &json!({
                "jsonrpc": "2.0",
                "id": 8,
                "method": "tools/call",
                "params": { "name": "missing", "arguments": {} }
            }),
        )
        .unwrap();
        assert_eq!(unknown_tool["error"]["code"], -32602);
    }
}
