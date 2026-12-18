//! BitTorrent HTTP tracker client (BEP 3 `announce`).
//!
//! Builds the announce URL (binary `info_hash`/`peer_id` percent-encoded),
//! performs the GET over a plain `TcpStream` and parses the bencoded
//! response (`interval`, seed/peer counts and the peer list, compact or
//! dictionary model). `https://` and `udp://` tracker URLs are rejected:
//! this crate has no TLS or UDP-tracker transport yet.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::time::Duration;

use crate::bencode::{self, BencodeError, Value};

/// Default timeout for one announce exchange.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
/// Upper bound for a tracker HTTP response.
const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;

/// Optional `event` parameter of an announce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnounceEvent {
    Started,
    Stopped,
    Completed,
}

impl AnnounceEvent {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Stopped => "stopped",
            Self::Completed => "completed",
        }
    }
}

/// Parameters of one tracker `announce` (all counters in bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnounceRequest {
    pub info_hash: [u8; 20],
    pub peer_id: [u8; 20],
    /// Listening port of this client, as reported to the tracker.
    pub port: u16,
    pub uploaded: u64,
    pub downloaded: u64,
    /// Bytes still needed to complete the torrent.
    pub left: u64,
    pub event: Option<AnnounceEvent>,
    /// Ask for the compact peer list (`compact=1`).
    pub compact: bool,
    /// Maximum number of peers wanted (`numwant`), if any.
    pub numwant: Option<u64>,
}

impl AnnounceRequest {
    pub fn new(info_hash: [u8; 20], peer_id: [u8; 20], port: u16, left: u64) -> Self {
        Self {
            info_hash,
            peer_id,
            port,
            uploaded: 0,
            downloaded: 0,
            left,
            event: None,
            compact: true,
            numwant: None,
        }
    }
}

/// One peer returned by a tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackerPeer {
    pub ip: Ipv4Addr,
    pub port: u16,
}

impl TrackerPeer {
    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::V4(SocketAddrV4::new(self.ip, self.port))
    }
}

/// Parsed tracker response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnounceResponse {
    /// Seconds the client should wait between announces.
    pub interval: u64,
    pub min_interval: Option<u64>,
    pub tracker_id: Option<Vec<u8>>,
    /// Number of seeders (`complete`).
    pub complete: u64,
    /// Number of non-seeding peers (`incomplete`).
    pub incomplete: u64,
    pub warning: Option<String>,
    pub peers: Vec<TrackerPeer>,
}

impl AnnounceResponse {
    /// Parses a bencoded announce response body.
    pub fn parse(body: &[u8]) -> Result<Self, TrackerError> {
        let value = bencode::decode(body)?;
        let root = value.as_dict().ok_or(TrackerError::Invalid(
            "tracker response is not a dictionary",
        ))?;

        if let Some(reason) = root.get("failure reason") {
            return Err(TrackerError::FailureReason(
                reason.as_str().map(str::to_string).unwrap_or_else(|| {
                    String::from_utf8_lossy(reason.as_bytes().unwrap_or_default()).into_owned()
                }),
            ));
        }

        let interval = required_u64(root, "interval")?;
        let complete = optional_u64(root, "complete")?.unwrap_or(0);
        let incomplete = optional_u64(root, "incomplete")?.unwrap_or(0);
        let min_interval = optional_u64(root, "min interval")?;
        let tracker_id = root
            .get("tracker id")
            .and_then(Value::as_bytes)
            .map(|bytes| bytes.to_vec());
        let warning = root.get("warning message").map(value_text);

        let peers = match root.get("peers") {
            None => Vec::new(),
            Some(Value::Bytes(bytes)) => parse_compact_peers(bytes)?,
            Some(Value::List(items)) => parse_dictionary_peers(items)?,
            Some(_) => return Err(TrackerError::Invalid("peers")),
        };

        Ok(Self {
            interval,
            min_interval,
            tracker_id,
            complete,
            incomplete,
            warning,
            peers,
        })
    }
}

#[derive(Debug)]
pub enum TrackerError {
    Io(io::Error),
    Bencode(BencodeError),
    Http(u16),
    FailureReason(String),
    Missing(&'static str),
    Invalid(&'static str),
    InvalidUrl(String),
    UnsupportedScheme(String),
}

impl fmt::Display for TrackerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "tracker io error: {error}"),
            Self::Bencode(error) => write!(f, "{error}"),
            Self::Http(status) => write!(f, "tracker returned HTTP {status}"),
            Self::FailureReason(reason) => write!(f, "tracker failure: {reason}"),
            Self::Missing(field) => write!(f, "missing tracker field: {field}"),
            Self::Invalid(field) => write!(f, "invalid tracker field: {field}"),
            Self::InvalidUrl(url) => write!(f, "invalid tracker url: {url}"),
            Self::UnsupportedScheme(scheme) => {
                write!(f, "unsupported tracker scheme: {scheme} (only http://)")
            }
        }
    }
}

impl std::error::Error for TrackerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Bencode(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for TrackerError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<BencodeError> for TrackerError {
    fn from(error: BencodeError) -> Self {
        Self::Bencode(error)
    }
}

/// Builds the full announce URL for `tracker_url`, percent-encoding the
/// binary `info_hash` and `peer_id` query values.
pub fn announce_url(tracker_url: &str, request: &AnnounceRequest) -> Result<String, TrackerError> {
    parse_http_url(tracker_url)?;

    let mut params = vec![
        format!("info_hash={}", percent_encode(&request.info_hash)),
        format!("peer_id={}", percent_encode(&request.peer_id)),
        format!("port={}", request.port),
        format!("uploaded={}", request.uploaded),
        format!("downloaded={}", request.downloaded),
        format!("left={}", request.left),
    ];
    if request.compact {
        params.push("compact=1".to_string());
    }
    if let Some(event) = request.event {
        params.push(format!("event={}", event.as_str()));
    }
    if let Some(numwant) = request.numwant {
        params.push(format!("numwant={numwant}"));
    }

    let separator = if tracker_url.contains('?') {
        if tracker_url.ends_with('?') || tracker_url.ends_with('&') {
            ""
        } else {
            "&"
        }
    } else {
        "?"
    };
    Ok(format!("{tracker_url}{separator}{}", params.join("&")))
}

/// Performs one HTTP announce against `tracker_url`.
pub fn announce(
    tracker_url: &str,
    request: &AnnounceRequest,
) -> Result<AnnounceResponse, TrackerError> {
    announce_with_timeout(tracker_url, request, DEFAULT_TIMEOUT)
}

/// Like [`announce`], with a caller-chosen exchange timeout.
pub fn announce_with_timeout(
    tracker_url: &str,
    request: &AnnounceRequest,
    timeout: Duration,
) -> Result<AnnounceResponse, TrackerError> {
    let url = announce_url(tracker_url, request)?;
    let parsed = parse_http_url(tracker_url)?;
    let after_authority = url.strip_prefix("http://").unwrap_or(&url);
    let target = match after_authority.find('/') {
        Some(index) => after_authority[index..].to_string(),
        None => "/".to_string(),
    };
    let host_header = if parsed.explicit_port {
        if parsed.host.contains(':') {
            format!("[{}]:{}", parsed.host, parsed.port)
        } else {
            format!("{}:{}", parsed.host, parsed.port)
        }
    } else if parsed.host.contains(':') {
        format!("[{}]", parsed.host)
    } else {
        parsed.host.clone()
    };

    let mut stream = TcpStream::connect((parsed.host.as_str(), parsed.port))?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let request_text = format!(
        "GET {target} HTTP/1.1\r\n\
         Host: {host_header}\r\n\
         User-Agent: lphant-bittorrent/0.1.0\r\n\
         Accept: application/octet-stream\r\n\
         Connection: close\r\n\r\n"
    );
    stream.write_all(request_text.as_bytes())?;
    stream.flush()?;

    let raw = read_limited(&mut stream, MAX_RESPONSE_BYTES)?;
    let (status, body) = parse_http_response(&raw)?;
    if status != 200 {
        return Err(TrackerError::Http(status));
    }
    AnnounceResponse::parse(&body)
}

fn read_limited<R: Read>(reader: &mut R, limit: u64) -> Result<Vec<u8>, TrackerError> {
    let mut raw = Vec::new();
    reader.take(limit + 1).read_to_end(&mut raw)?;
    if raw.len() as u64 > limit {
        return Err(TrackerError::Invalid("tracker response too large"));
    }
    Ok(raw)
}

fn parse_compact_peers(bytes: &[u8]) -> Result<Vec<TrackerPeer>, TrackerError> {
    if !bytes.len().is_multiple_of(6) {
        return Err(TrackerError::Invalid("compact peers length"));
    }
    Ok(bytes
        .as_chunks::<6>()
        .0
        .iter()
        .map(|chunk| TrackerPeer {
            ip: Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]),
            port: u16::from_be_bytes([chunk[4], chunk[5]]),
        })
        .collect())
}

fn parse_dictionary_peers(items: &[Value]) -> Result<Vec<TrackerPeer>, TrackerError> {
    let mut peers = Vec::with_capacity(items.len());
    for item in items {
        let dict = item
            .as_dict()
            .ok_or(TrackerError::Invalid("peers entry is not a dictionary"))?;
        let ip_text = dict
            .get("ip")
            .and_then(Value::as_str)
            .ok_or(TrackerError::Missing("peers.ip"))?;
        let ip: Ipv4Addr = ip_text
            .parse()
            .map_err(|_| TrackerError::Invalid("peers.ip"))?;
        let port = dict
            .get("port")
            .and_then(Value::as_int)
            .ok_or(TrackerError::Missing("peers.port"))?;
        let port = u16::try_from(port).map_err(|_| TrackerError::Invalid("peers.port"))?;
        peers.push(TrackerPeer { ip, port });
    }
    Ok(peers)
}

fn required_u64(
    dict: &std::collections::BTreeMap<String, Value>,
    key: &'static str,
) -> Result<u64, TrackerError> {
    let value = dict
        .get(key)
        .and_then(Value::as_int)
        .ok_or(TrackerError::Missing(key))?;
    non_negative(value, key)
}

fn optional_u64(
    dict: &std::collections::BTreeMap<String, Value>,
    key: &'static str,
) -> Result<Option<u64>, TrackerError> {
    match dict.get(key) {
        None => Ok(None),
        Some(value) => {
            let value = value.as_int().ok_or(TrackerError::Invalid(key))?;
            Ok(Some(non_negative(value, key)?))
        }
    }
}

fn non_negative(value: i64, field: &'static str) -> Result<u64, TrackerError> {
    u64::try_from(value).map_err(|_| TrackerError::Invalid(field))
}

fn value_text(value: &Value) -> String {
    value.as_str().map(str::to_string).unwrap_or_else(|| {
        String::from_utf8_lossy(value.as_bytes().unwrap_or_default()).into_owned()
    })
}

fn percent_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for &byte in bytes {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

struct ParsedUrl {
    host: String,
    port: u16,
    explicit_port: bool,
}

fn parse_http_url(url: &str) -> Result<ParsedUrl, TrackerError> {
    let rest = match url.strip_prefix("http://") {
        Some(rest) => rest,
        None => {
            return Err(match url.split_once("://") {
                Some((scheme, _)) => TrackerError::UnsupportedScheme(scheme.to_string()),
                None => TrackerError::InvalidUrl(url.to_string()),
            });
        }
    };
    let authority = rest.split('/').next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    if authority.is_empty() {
        return Err(TrackerError::InvalidUrl(url.to_string()));
    }

    let (host, port, explicit_port) = if let Some(rest) = authority.strip_prefix('[') {
        let (host, tail) = rest
            .split_once(']')
            .ok_or_else(|| TrackerError::InvalidUrl(url.to_string()))?;
        match tail.strip_prefix(':') {
            Some(port_text) => (host.to_string(), parse_port(port_text, url)?, true),
            None if tail.is_empty() => (host.to_string(), 80, false),
            None => return Err(TrackerError::InvalidUrl(url.to_string())),
        }
    } else if let Some((host, port_text)) = authority.rsplit_once(':') {
        if port_text.is_empty() || !port_text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(TrackerError::InvalidUrl(url.to_string()));
        }
        (host.to_string(), parse_port(port_text, url)?, true)
    } else {
        (authority.to_string(), 80, false)
    };

    if host.is_empty() {
        return Err(TrackerError::InvalidUrl(url.to_string()));
    }
    Ok(ParsedUrl {
        host,
        port,
        explicit_port,
    })
}

fn parse_port(text: &str, url: &str) -> Result<u16, TrackerError> {
    text.parse()
        .map_err(|_| TrackerError::InvalidUrl(url.to_string()))
}

fn parse_http_response(raw: &[u8]) -> Result<(u16, Vec<u8>), TrackerError> {
    let (head, body) = split_head_body(raw).ok_or(TrackerError::Invalid(
        "http response has no header terminator",
    ))?;
    let head_text = String::from_utf8_lossy(head);
    let mut lines = head_text.lines();
    let status_line = lines.next().unwrap_or_default();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|token| token.parse().ok())
        .ok_or(TrackerError::Invalid("http status line"))?;

    let chunked = lines
        .filter_map(|line| line.split_once(':'))
        .any(|(name, value)| {
            name.trim().eq_ignore_ascii_case("transfer-encoding")
                && value.to_ascii_lowercase().contains("chunked")
        });
    let body = if chunked {
        decode_chunked(body)?
    } else {
        body.to_vec()
    };
    Ok((status, body))
}

fn split_head_body(raw: &[u8]) -> Option<(&[u8], &[u8])> {
    find_subslice(raw, b"\r\n\r\n")
        .map(|index| (&raw[..index], &raw[index + 4..]))
        .or_else(|| find_subslice(raw, b"\n\n").map(|index| (&raw[..index], &raw[index + 2..])))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn decode_chunked(body: &[u8]) -> Result<Vec<u8>, TrackerError> {
    let mut out = Vec::new();
    let mut position = 0usize;
    loop {
        let line_end = find_subslice(&body[position..], b"\n")
            .map(|index| position + index)
            .ok_or(TrackerError::Invalid("chunked body"))?;
        let size_line = String::from_utf8_lossy(&body[position..line_end]);
        let size_text = size_line.trim().split(';').next().unwrap_or_default();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| TrackerError::Invalid("chunk size"))?;
        position = line_end + 1;
        if size == 0 {
            return Ok(out);
        }
        let end = position
            .checked_add(size)
            .ok_or(TrackerError::Invalid("chunk size"))?;
        if end > body.len() {
            return Err(TrackerError::Invalid("chunked body"));
        }
        out.extend_from_slice(&body[position..end]);
        position = end;
        // Skip the CRLF (or bare LF) terminating the chunk data.
        if body[position..].starts_with(b"\r\n") {
            position += 2;
        } else if body[position..].starts_with(b"\n") {
            position += 1;
        } else {
            return Err(TrackerError::Invalid("chunked body"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bencode::Value;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    fn sample_request() -> AnnounceRequest {
        let mut info_hash = [b'A'; 20];
        info_hash[1] = 0x00;
        info_hash[2] = 0xFF;
        info_hash[3] = b'/';
        AnnounceRequest {
            info_hash,
            peer_id: *b"-LT0001-1234567890AB",
            port: 6881,
            uploaded: 100,
            downloaded: 200,
            left: 300,
            event: Some(AnnounceEvent::Started),
            compact: true,
            numwant: Some(50),
        }
    }

    fn expected_info_hash() -> String {
        let mut encoded = "A%00%FF%2F".to_string();
        encoded.push_str(&"A".repeat(16));
        encoded
    }

    fn tracker_dict(peers: Value) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        dict.insert("interval".into(), Value::int(1800));
        dict.insert("min interval".into(), Value::int(60));
        dict.insert("complete".into(), Value::int(3));
        dict.insert("incomplete".into(), Value::int(5));
        dict.insert("tracker id".into(), Value::text("tid-1"));
        dict.insert("peers".into(), peers);
        bencode::encode(&Value::dict(dict))
    }

    fn compact_peer_bytes() -> Vec<u8> {
        let mut bytes = vec![192, 168, 0, 1];
        bytes.extend_from_slice(&6881u16.to_be_bytes());
        bytes.extend_from_slice(&[10, 0, 0, 2]);
        bytes.extend_from_slice(&80u16.to_be_bytes());
        bytes
    }

    /// Spawns a one-shot mock tracker answering `status` with `body`.
    /// Returns the tracker URL and a handle yielding the captured request.
    fn mock_tracker(status: u16, body: Vec<u8>, chunked: bool) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://127.0.0.1:{}/announce",
            listener.local_addr().unwrap().port()
        );
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut captured = Vec::new();
            let mut buffer = [0u8; 1024];
            while find_subslice(&captured, b"\r\n\r\n").is_none() {
                let received = stream.read(&mut buffer).unwrap();
                assert!(received > 0, "unexpected EOF from announce client");
                captured.extend_from_slice(&buffer[..received]);
            }
            let head = String::from_utf8_lossy(&captured).into_owned();

            let reason = if status == 200 { "OK" } else { "Error" };
            let mut response =
                format!("HTTP/1.1 {status} {reason}\r\nContent-Type: application/octet-stream\r\n")
                    .into_bytes();
            if chunked {
                response.extend_from_slice(b"Transfer-Encoding: chunked\r\n\r\n");
                response.extend_from_slice(format!("{:X}\r\n", body.len()).as_bytes());
                response.extend_from_slice(&body);
                response.extend_from_slice(b"\r\n0\r\n\r\n");
            } else {
                response.extend_from_slice(
                    format!(
                        "Content-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .as_bytes(),
                );
                response.extend_from_slice(&body);
            }
            stream.write_all(&response).unwrap();
            stream.flush().unwrap();
            head
        });
        (url, handle)
    }

    #[test]
    fn announce_url_percent_encodes_binary_values() {
        let url = announce_url("http://tracker.example:6969/announce", &sample_request()).unwrap();
        assert!(url.starts_with("http://tracker.example:6969/announce?"));
        assert!(url.contains(&format!("info_hash={}", expected_info_hash())));
        assert!(url.contains("peer_id=-LT0001-1234567890AB"));
        assert!(url.contains("port=6881"));
        assert!(url.contains("uploaded=100"));
        assert!(url.contains("downloaded=200"));
        assert!(url.contains("left=300"));
        assert!(url.contains("compact=1"));
        assert!(url.contains("event=started"));
        assert!(url.contains("numwant=50"));
    }

    #[test]
    fn announce_url_appends_to_existing_query() {
        let url = announce_url(
            "http://tracker.example/announce?passkey=xyz",
            &sample_request(),
        )
        .unwrap();
        assert!(url.contains("announce?passkey=xyz&info_hash="));

        let mut request = sample_request();
        request.compact = false;
        request.event = None;
        request.numwant = None;
        let url = announce_url("http://tracker.example/announce?", &request).unwrap();
        assert!(url.contains("announce?info_hash="));
        assert!(!url.contains("compact=1"));
        assert!(!url.contains("event="));
        assert!(!url.contains("numwant="));
    }

    #[test]
    fn announce_url_rejects_non_http_schemes() {
        assert!(matches!(
            announce_url("https://tracker.example/announce", &sample_request()),
            Err(TrackerError::UnsupportedScheme(scheme)) if scheme == "https"
        ));
        assert!(matches!(
            announce_url("udp://tracker.example:1337/announce", &sample_request()),
            Err(TrackerError::UnsupportedScheme(scheme)) if scheme == "udp"
        ));
        assert!(matches!(
            announce_url("tracker.example/announce", &sample_request()),
            Err(TrackerError::InvalidUrl(_))
        ));
    }

    #[test]
    fn announce_against_mock_tracker_returns_compact_peers() {
        let (url, handle) =
            mock_tracker(200, tracker_dict(Value::bytes(compact_peer_bytes())), false);
        let response = announce(&url, &sample_request()).unwrap();
        let request_head = handle.join().unwrap();

        assert!(request_head.starts_with("GET /announce?"));
        assert!(request_head.contains(&format!("info_hash={}", expected_info_hash())));
        assert!(request_head.contains("peer_id=-LT0001-1234567890AB"));
        assert!(request_head.contains("event=started"));
        assert!(request_head.contains("left=300"));

        assert_eq!(response.interval, 1800);
        assert_eq!(response.min_interval, Some(60));
        assert_eq!(response.tracker_id.as_deref(), Some(b"tid-1".as_slice()));
        assert_eq!(response.complete, 3);
        assert_eq!(response.incomplete, 5);
        assert_eq!(
            response.peers,
            vec![
                TrackerPeer {
                    ip: Ipv4Addr::new(192, 168, 0, 1),
                    port: 6881,
                },
                TrackerPeer {
                    ip: Ipv4Addr::new(10, 0, 0, 2),
                    port: 80,
                },
            ]
        );
        assert_eq!(
            response.peers[0].socket_addr().to_string(),
            "192.168.0.1:6881"
        );
    }

    #[test]
    fn announce_against_mock_tracker_handles_chunked_body() {
        let (url, handle) =
            mock_tracker(200, tracker_dict(Value::bytes(compact_peer_bytes())), true);
        let response = announce(&url, &sample_request()).unwrap();
        handle.join().unwrap();
        assert_eq!(response.peers.len(), 2);
        assert_eq!(response.interval, 1800);
    }

    #[test]
    fn announce_non_200_is_http_error() {
        let (url, handle) = mock_tracker(404, b"bogon".to_vec(), false);
        let error = announce(&url, &sample_request()).unwrap_err();
        handle.join().unwrap();
        assert!(matches!(error, TrackerError::Http(404)));
    }

    #[test]
    fn parses_dictionary_peers() {
        let mut first = BTreeMap::new();
        first.insert("ip".into(), Value::text("203.0.113.7"));
        first.insert("port".into(), Value::int(51413));
        first.insert("peer id".into(), Value::bytes(vec![0xAA; 20]));
        let mut second = BTreeMap::new();
        second.insert("ip".into(), Value::text("198.51.100.2"));
        second.insert("port".into(), Value::int(6881));

        let response = AnnounceResponse::parse(&tracker_dict(Value::list(vec![
            Value::dict(first),
            Value::dict(second),
        ])))
        .unwrap();
        assert_eq!(
            response.peers,
            vec![
                TrackerPeer {
                    ip: Ipv4Addr::new(203, 0, 113, 7),
                    port: 51413,
                },
                TrackerPeer {
                    ip: Ipv4Addr::new(198, 51, 100, 2),
                    port: 6881,
                },
            ]
        );
    }

    #[test]
    fn parse_failure_reason_is_error() {
        let mut dict = BTreeMap::new();
        dict.insert("failure reason".into(), Value::text("invalid info_hash"));
        let body = bencode::encode(&Value::dict(dict));
        assert!(matches!(
            AnnounceResponse::parse(&body),
            Err(TrackerError::FailureReason(reason)) if reason == "invalid info_hash"
        ));
    }

    #[test]
    fn parse_rejects_bad_compact_peers_and_missing_interval() {
        let bad_peers = tracker_dict(Value::bytes(vec![1, 2, 3, 4, 5]));
        assert!(matches!(
            AnnounceResponse::parse(&bad_peers),
            Err(TrackerError::Invalid("compact peers length"))
        ));

        let mut dict = BTreeMap::new();
        dict.insert("complete".into(), Value::int(1));
        let body = bencode::encode(&Value::dict(dict));
        assert!(matches!(
            AnnounceResponse::parse(&body),
            Err(TrackerError::Missing("interval"))
        ));
    }

    #[test]
    fn decodes_chunked_body_with_extensions_and_trailers() {
        let body = b"4;ext=1\r\nWiki\r\n5\r\npedia\r\n0\r\nX-Trailer: x\r\n\r\n";
        assert_eq!(decode_chunked(body).unwrap(), b"Wikipedia");
    }

    #[test]
    fn rejects_oversized_and_malformed_tracker_responses() {
        let mut oversized = vec![0u8; 33];
        let error = read_limited(&mut std::io::Cursor::new(&mut oversized), 32).unwrap_err();
        assert!(error.to_string().contains("too large"), "{error}");

        let mut state = 0x2468_ACE0u32;
        for length in 0..96u32 {
            for _ in 0..8 {
                let mut bytes = Vec::with_capacity(length as usize);
                for _ in 0..length {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    bytes.push(state as u8);
                }
                let _ = parse_http_response(&bytes);
                let _ = decode_chunked(&bytes);
            }
        }
    }
}
