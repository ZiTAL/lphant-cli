//! eDonkey server packets: login, ident, ID change, messages and search.
//!
//! Ported from Lphant 1.09 `CServerHello`, `CServerDescription`,
//! `CServerSearchResults` and `CServerRequestSearch`.

use std::io::{self, Cursor, Read};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use crate::client::{parse_found_sources, Source};
use crate::packet::Packet;
use crate::protocol::{FileTag, ProtocolType, ServerCommand};
use crate::tags::{read_u16, read_u32, Tag, TagId, TagValue};

/// Highest user ID still considered a LowID (`Protocol.LowIDLimit` in
/// Lphant 1.01): high IDs are strictly greater than this limit.
pub const LOW_ID_LIMIT: u32 = 16_777_216;
/// Number of reconnect attempts when a previously HighID session gets a
/// LowID (`Protocol.MaxRetriesLowID` in Lphant 1.01).
pub const MAX_LOW_ID_RETRIES: u8 = 3;

/// Whether `id` is a HighID (routable, strictly above [`LOW_ID_LIMIT`]).
pub fn is_high_id(id: u32) -> bool {
    id > LOW_ID_LIMIT
}

/// Whether `id` is a LowID (server-assigned, non-zero and at most
/// [`LOW_ID_LIMIT`]).
pub fn is_low_id(id: u32) -> bool {
    id != 0 && id <= LOW_ID_LIMIT
}

/// Tracks whether a server should be retried after a LowID, mirroring
/// Lphant 1.01 `CLowIDRetryHelper`.
///
/// If a previous session ended with a HighID, the next LowID is declined
/// up to [`MAX_LOW_ID_RETRIES`] times (closing the connection to retry),
/// unless the configured ports changed. A fresh session starts with no
/// retries and accepts the first LowID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowIdRetryHelper {
    remaining: u8,
    tcp_port: u16,
    udp_port: u16,
}

impl LowIdRetryHelper {
    pub fn new(last_id: u32, tcp_port: u16, udp_port: u16) -> Self {
        // On a fresh start the persisted `ID` is usually 0 (it is not written
        // by the server IDChange handler). If we advertise a non-zero TCP
        // port, assume HighID is possible and retry transient LowID
        // assignments instead of staying LowID until the next manual
        // reconnect. Explicit LowID networks still accept LowID after 3 tries.
        if is_high_id(last_id) || (last_id == 0 && tcp_port != 0) {
            Self {
                remaining: MAX_LOW_ID_RETRIES,
                tcp_port,
                udp_port,
            }
        } else {
            Self {
                remaining: 0,
                tcp_port,
                udp_port,
            }
        }
    }

    /// Decides whether to decline the LowID and retry the connection.
    pub fn should_retry(&mut self, tcp_port: u16, udp_port: u16) -> bool {
        if self.remaining == 0 {
            return false;
        }
        if self.tcp_port != tcp_port || self.udp_port != udp_port {
            self.remaining = 0;
            return false;
        }
        self.remaining -= 1;
        true
    }

    /// Records a HighID and refills the retry budget.
    pub fn got_high_id(&mut self, tcp_port: u16, udp_port: u16) {
        self.remaining = MAX_LOW_ID_RETRIES;
        self.tcp_port = tcp_port;
        self.udp_port = udp_port;
    }

    pub fn remaining(&self) -> u8 {
        self.remaining
    }
}

const MAX_ITEMS: usize = 10_000;
/// Maximum number of search result items parsed from one packet.
const MAX_SEARCH_RESULT_ITEMS: usize = 10_000;
const MAX_TEXT: usize = 65_536;

/// `LoginRequest` tag 32 (capabilities) as written by the 3.51 kernel
/// (`jx`): base flags `0x119` plus the protocol-obfuscation bits (0x200
/// client, 0x400 server) that the default 3.51 config enables.
const LOGIN_CAPABILITIES_TAG: u32 = 0x119 | 0x200 | 0x400;

/// `LoginRequest` tag 251 (eMule version) as written by the 3.51 kernel
/// (`jx`).
const LOGIN_VERSION_TAG: u32 = 336_120_832;

/// `LoginRequest` (server command 0x01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRequest {
    pub user_hash: [u8; 16],
    pub user_id: u32,
    pub tcp_port: u16,
    pub user_name: String,
}

impl LoginRequest {
    pub fn new(
        user_hash: [u8; 16],
        user_id: u32,
        tcp_port: u16,
        user_name: impl Into<String>,
    ) -> Self {
        Self {
            user_hash,
            user_id,
            tcp_port,
            user_name: user_name.into(),
        }
    }

    pub fn to_packet(&self) -> Packet {
        let mut payload = Vec::new();
        payload.extend_from_slice(&self.user_hash);
        payload.extend_from_slice(&self.user_id.to_le_bytes());
        payload.extend_from_slice(&self.tcp_port.to_le_bytes());
        payload.extend_from_slice(&5u32.to_le_bytes());

        let tags = [
            Tag::new(TagId::Id(1), TagValue::String(self.user_name.clone())),
            Tag::new(TagId::Id(17), TagValue::Uint32(60)),
            Tag::new(TagId::Id(15), TagValue::Uint32(self.tcp_port as u32)),
            Tag::new(TagId::Id(32), TagValue::Uint32(LOGIN_CAPABILITIES_TAG)),
            Tag::new(TagId::Id(251), TagValue::Uint32(LOGIN_VERSION_TAG)),
        ];
        for tag in &tags {
            tag.write(&mut payload).expect("in-memory write");
        }

        Packet::new(ServerCommand::LoginRequest as u8, payload)
    }
}

/// Server TCP capability flags advertised in `IDChange`/server metadata.
pub const SRV_TCPFLG_COMPRESSION: u32 = 0x0000_0001;
pub const SRV_TCPFLG_TYPETAGINTEGER: u32 = 0x0000_0080;
pub const SRV_TCPFLG_LARGEFILES: u32 = 0x0000_0100;

/// One shared file advertised to an eDonkey server in `OP_OFFERFILES`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedFile {
    pub file_hash: [u8; 16],
    pub name: String,
    pub size: u64,
}

impl OfferedFile {
    pub fn new(file_hash: [u8; 16], name: impl Into<String>, size: u64) -> Self {
        Self {
            file_hash,
            name: name.into(),
            size,
        }
    }
}

/// `OfferFiles` (server command 0x15): advertises locally shared files so
/// the server can index them for searches and source requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferFilesRequest {
    pub files: Vec<OfferedFile>,
    pub client_id: u32,
    pub tcp_port: u16,
    pub server_flags: u32,
}

impl OfferFilesRequest {
    /// Maximum files per offer packet used by long-standing servers and
    /// emulated by aMule's legacy pacing.
    pub const MAX_FILES_PER_PACKET: usize = 200;

    pub fn new(files: Vec<OfferedFile>, client_id: u32, tcp_port: u16, server_flags: u32) -> Self {
        Self {
            files,
            client_id,
            tcp_port,
            server_flags,
        }
    }

    /// Whether a file can be offered on a connection with `server_flags`.
    pub fn file_supported(file: &OfferedFile, server_flags: u32) -> bool {
        file.size <= u32::MAX as u64 || server_flags & SRV_TCPFLG_LARGEFILES != 0
    }

    /// Builds the packet, silently skipping files the server cannot index
    /// (large files without `SRV_TCPFLG_LARGEFILES`) and capping the batch.
    pub fn to_packet(&self) -> Packet {
        let files: Vec<&OfferedFile> = self
            .files
            .iter()
            .filter(|file| Self::file_supported(file, self.server_flags))
            .take(Self::MAX_FILES_PER_PACKET)
            .collect();
        let (client_id, client_port) = if self.server_flags & SRV_TCPFLG_COMPRESSION != 0 {
            // eMule's marker for a complete file when compression is used.
            (0xfbfb_fbfb, 0xfbfb)
        } else if is_high_id(self.client_id) {
            (self.client_id, self.tcp_port)
        } else {
            (0, 0)
        };
        let mut payload = Vec::new();
        payload.extend_from_slice(&(files.len() as u32).to_le_bytes());
        for file in files {
            payload.extend_from_slice(&file.file_hash);
            payload.extend_from_slice(&client_id.to_le_bytes());
            payload.extend_from_slice(&client_port.to_le_bytes());
            let mut tags = vec![
                Tag::new(TagId::Id(1), TagValue::String(file.name.clone())),
                Tag::new(TagId::Id(2), TagValue::Uint32(file.size as u32)),
            ];
            if file.size > u32::MAX as u64 {
                tags.push(Tag::new(
                    TagId::Id(0x3A),
                    TagValue::Uint32((file.size >> 32) as u32),
                ));
            }
            if let Some(file_type) = ed2k_file_type(&file.name) {
                tags.push(Tag::new(
                    TagId::Id(3),
                    TagValue::String(file_type.to_string()),
                ));
            }
            payload.extend_from_slice(&(tags.len() as u32).to_le_bytes());
            for tag in tags {
                tag.write(&mut payload)
                    .expect("in-memory OfferFiles tag write");
            }
        }
        Packet::new(ServerCommand::OfferFiles as u8, payload)
    }
}

fn ed2k_file_type(name: &str) -> Option<&'static str> {
    let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
    let kind = match extension.as_str() {
        "mp3" | "flac" | "ogg" | "oga" | "opus" | "wav" | "m4a" | "aac" | "wma" | "ape" | "mid"
        | "midi" => "Audio",
        "avi" | "mkv" | "mp4" | "m4v" | "mpg" | "mpeg" | "mov" | "wmv" | "webm" | "flv" | "ts"
        | "m2ts" | "ogm" => "Video",
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp" | "svg" => "Image",
        "pdf" | "epub" | "mobi" | "azw" | "azw3" | "chm" | "doc" | "docx" | "odt" | "txt"
        | "rtf" | "djvu" => "Doc",
        "exe" | "msi" | "apk" | "dmg" | "iso" | "img" | "bin" | "zip" | "rar" | "7z" | "tar"
        | "gz" | "bz2" | "xz" | "cbr" | "cbz" => "Pro",
        _ => return None,
    };
    Some(kind)
}

/// `IDChange` (server command 0x40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdChange {
    pub id: u32,
    pub tcp_flags: Option<u32>,
    pub main_port: Option<u16>,
}

impl IdChange {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "IDChange payload shorter than 4 bytes",
            ));
        }
        let id = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let tcp_flags =
            (payload.len() >= 8).then(|| u32::from_le_bytes(payload[4..8].try_into().unwrap()));
        let main_port = (payload.len() >= 12)
            .then(|| u32::from_le_bytes(payload[8..12].try_into().unwrap()) as u16);
        Ok(Self {
            id,
            tcp_flags,
            main_port,
        })
    }

    pub fn is_high_id(&self) -> bool {
        is_high_id(self.id)
    }

    pub fn is_low_id(&self) -> bool {
        is_low_id(self.id)
    }
}

/// `CallBackRequest` (server command 0x1C): ask the server to mediate a
/// callback for a LowID client. The payload is the client's user ID
/// (`u32 LE`), matching Lphant `CServerRequestCallback`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackRequest {
    pub client_id: u32,
}

impl CallbackRequest {
    pub fn new(client_id: u32) -> Self {
        Self { client_id }
    }

    pub fn to_packet(&self) -> Packet {
        Packet::new(
            ServerCommand::CallBackRequest as u8,
            self.client_id.to_le_bytes().to_vec(),
        )
    }

    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() != 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "CallbackRequest payload must be 4 bytes, got {}",
                    payload.len()
                ),
            ));
        }
        Ok(Self {
            client_id: u32::from_le_bytes(payload.try_into().unwrap()),
        })
    }
}

/// `CallBackRequested` (server command 0x35): the server's answer to a
/// [`CallbackRequest`], carrying the routable IPv4 address and TCP port
/// to connect to. Lphant `CServerCallbackResponse` reads exactly 6 bytes
/// (`ip:u32 LE`, `port:u16 LE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackResponse {
    pub ip: u32,
    pub port: u16,
}

impl CallbackResponse {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() != 6 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "CallbackResponse payload must be 6 bytes, got {}",
                    payload.len()
                ),
            ));
        }
        let response = Self {
            ip: u32::from_le_bytes(payload[..4].try_into().unwrap()),
            port: u16::from_le_bytes(payload[4..6].try_into().unwrap()),
        };
        if response.ip == 0 || response.port == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "CallbackResponse carries an invalid address",
            ));
        }
        Ok(response)
    }

    pub fn to_packet(&self) -> Packet {
        let mut payload = self.ip.to_le_bytes().to_vec();
        payload.extend_from_slice(&self.port.to_le_bytes());
        Packet::new(ServerCommand::CallBackRequested as u8, payload)
    }

    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::from(self.ip.to_le_bytes()),
            self.port,
        ))
    }
}

/// `ServerIdent`/description (server command 0x41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerIdent {
    pub name: String,
    pub description: String,
}

impl ServerIdent {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        if payload.len() < 38 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "ServerIdent payload shorter than 38 bytes",
            ));
        }

        let mut cursor = Cursor::new(payload);
        let mut skip = [0u8; 30];
        cursor.read_exact(&mut skip)?;

        let name_len = read_u16(&mut cursor)? as usize;
        if name_len > MAX_TEXT {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "name too long"));
        }
        let mut name = vec![0u8; name_len];
        cursor.read_exact(&mut name)?;

        let mut flags = [0u8; 4];
        cursor.read_exact(&mut flags)?;

        let description_len = read_u16(&mut cursor)? as usize;
        if description_len > MAX_TEXT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "description too long",
            ));
        }
        let mut description = vec![0u8; description_len];
        cursor.read_exact(&mut description)?;

        Ok(Self {
            name: String::from_utf8_lossy(&name).into_owned(),
            description: String::from_utf8_lossy(&description).into_owned(),
        })
    }
}

/// `ServerList` (server command 0x32): `count:u8` + (`ip:u32`, `port:u16`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerListEntry {
    pub ip: u32,
    pub port: u16,
}

pub fn parse_server_list(payload: &[u8]) -> io::Result<Vec<ServerListEntry>> {
    if payload.is_empty() {
        return Ok(Vec::new());
    }

    let count = payload[0] as usize;
    let mut cursor = Cursor::new(&payload[1..]);
    let mut servers = Vec::with_capacity(count);
    for _ in 0..count {
        servers.push(ServerListEntry {
            ip: read_u32(&mut cursor)?,
            port: read_u16(&mut cursor)?,
        });
    }
    Ok(servers)
}

/// `ServerMessage` (server command 0x38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerMessage {
    pub message: String,
}

impl ServerMessage {
    pub fn parse(payload: &[u8]) -> io::Result<Self> {
        let mut cursor = Cursor::new(payload);
        let count = read_u16(&mut cursor)? as usize;
        if count > MAX_TEXT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "server message too long",
            ));
        }
        let mut bytes = vec![0u8; count];
        cursor.read_exact(&mut bytes)?;
        Ok(Self {
            message: String::from_utf8_lossy(&bytes).into_owned(),
        })
    }
}

/// `GetServerList` (server command 0x14): ask the server for its server
/// list. The request has an empty payload; the server answers with a
/// `ServerList` (0x32) packet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GetServerListRequest;

impl GetServerListRequest {
    pub fn new() -> Self {
        Self
    }

    pub fn to_packet(&self) -> Packet {
        Packet::new(ServerCommand::GetServerList as u8, Vec::new())
    }
}

/// `GetSources` (server command 0x19): ask the server for known sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetSourcesRequest {
    pub file_hash: [u8; 16],
    pub obfuscated: bool,
}

impl GetSourcesRequest {
    pub fn new(file_hash: [u8; 16]) -> Self {
        Self {
            file_hash,
            obfuscated: false,
        }
    }

    pub fn obfuscated(file_hash: [u8; 16]) -> Self {
        Self {
            file_hash,
            obfuscated: true,
        }
    }

    pub fn to_packet(&self) -> Packet {
        let command = if self.obfuscated {
            ServerCommand::GetSourcesObfu
        } else {
            ServerCommand::GetSources
        };
        Packet::new(command as u8, self.file_hash.to_vec())
    }
}

/// `SearchRequest` (server command 0x16), simple name search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRequest {
    pub query: String,
}

impl SearchRequest {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
        }
    }

    pub fn to_packet(&self) -> Packet {
        let mut payload = Vec::new();
        payload.push(0x01); // string expression
        let bytes = self.query.as_bytes();
        payload.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        payload.extend_from_slice(bytes);
        Packet::new(ServerCommand::SearchRequest as u8, payload)
    }
}

/// eDonkey UDP server command for a global search request (`0x92`).
pub const GLOBAL_SEARCH_REQUEST: u8 = 0x92;
/// eDonkey UDP server command for a global search result (`0x99`).
pub const GLOBAL_SEARCH_RESULT: u8 = 0x99;

/// UDP global search request sent to every known server (legacy
/// `GlobalSearchRequest2`, Lphant 1.09 `CServerRequestSearch`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalSearchRequest {
    pub query: String,
}

impl GlobalSearchRequest {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
        }
    }

    pub fn to_udp_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![ProtocolType::EDonkey as u8, GLOBAL_SEARCH_REQUEST];
        bytes.push(0x01); // string expression
        let query = self.query.as_bytes();
        let query = &query[..query.len().min(u16::MAX as usize)];
        bytes.extend_from_slice(&(query.len() as u16).to_le_bytes());
        bytes.extend_from_slice(query);
        bytes
    }
}

/// Parses a `GlobalSearchResult` UDP datagram. A datagram starts with
/// `0xE3 0x99` and may contain multiple result entries, each optionally
/// preceded by another `0xE3 0x99` header.
pub fn parse_global_search_results(datagram: &[u8]) -> io::Result<Vec<SearchResultItem>> {
    if datagram.len() < 2
        || datagram[0] != ProtocolType::EDonkey as u8
        || datagram[1] != GLOBAL_SEARCH_RESULT
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a global search result datagram",
        ));
    }
    let mut offset = 2;
    let mut items = Vec::new();
    while offset < datagram.len() {
        if datagram.len() - offset >= 2
            && datagram[offset] == ProtocolType::EDonkey as u8
            && datagram[offset + 1] == GLOBAL_SEARCH_RESULT
        {
            offset += 2;
            continue;
        }
        let mut cursor = Cursor::new(&datagram[offset..]);
        items.push(SearchResultItem::parse_one(&mut cursor)?);
        let consumed = cursor.position() as usize;
        if consumed == 0 {
            break;
        }
        offset += consumed;
    }
    Ok(items)
}

/// Sends a global search request to all `targets` over UDP and collects
/// responses until `timeout` expires. Only datagrams from known targets are
/// accepted; invalid payloads are ignored.
pub fn global_search_udp(
    targets: &[SocketAddr],
    query: &str,
    timeout: Duration,
) -> Vec<SearchResultItem> {
    if targets.is_empty() {
        return Vec::new();
    }
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return Vec::new();
    };
    let request = GlobalSearchRequest::new(query).to_udp_bytes();
    for target in targets {
        let _ = socket.send_to(&request, target);
    }
    let deadline = Instant::now() + timeout;
    let mut idle_deadline = None;
    let mut results = Vec::new();
    loop {
        let now = Instant::now();
        let limit = idle_deadline.map_or(deadline, |idle| deadline.min(idle));
        if now >= limit {
            break;
        }
        if socket.set_read_timeout(Some(limit - now)).is_err() {
            break;
        }
        let mut buffer = vec![0u8; 65_535];
        match socket.recv_from(&mut buffer) {
            Ok((length, sender)) => {
                if targets.contains(&sender) {
                    if let Ok(mut items) = parse_global_search_results(&buffer[..length]) {
                        if !items.is_empty() {
                            results.append(&mut items);
                            idle_deadline = Some(Instant::now() + Duration::from_millis(300));
                        }
                    }
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                if error.kind() != io::ErrorKind::Interrupted {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    results
}

/// eDonkey UDP server command for global source lookup (`0x9A`).
pub const GLOBAL_GET_SOURCES: u8 = 0x9A;
/// eDonkey UDP server command for global source replies (`0x9B`).
pub const GLOBAL_FOUND_SOURCES: u8 = 0x9B;

/// Asks every known server (UDP port = TCP port + 4) for sources of
/// `file_hash` using the legacy `GlobalGetSources` datagram and collects the
/// matching `GlobalFoundSources` replies. This complements the connected
/// server's TCP `GetSources`, which can legitimately return zero sources for
/// hashes still present in its search index.
pub fn global_sources_udp(
    targets: &[SocketAddr],
    file_hash: &[u8; 16],
    timeout: Duration,
) -> Vec<Source> {
    if targets.is_empty() {
        return Vec::new();
    }
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return Vec::new();
    };
    let mut request = Vec::with_capacity(18);
    request.push(ProtocolType::EDonkey as u8);
    request.push(GLOBAL_GET_SOURCES);
    request.extend_from_slice(file_hash);
    for target in targets {
        let _ = socket.send_to(&request, target);
    }
    let deadline = Instant::now() + timeout;
    let mut sources: Vec<Source> = Vec::new();
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if socket.set_read_timeout(Some(deadline - now)).is_err() {
            break;
        }
        let mut buffer = vec![0u8; 65_535];
        match socket.recv_from(&mut buffer) {
            Ok((length, sender)) => {
                if !targets.contains(&sender) {
                    continue;
                }
                if length < 2
                    || buffer[0] != ProtocolType::EDonkey as u8
                    || buffer[1] != GLOBAL_FOUND_SOURCES
                {
                    continue;
                }
                let Ok(files) = parse_found_sources(&buffer[2..length]) else {
                    continue;
                };
                for entry in files {
                    if entry.file_hash != *file_hash {
                        continue;
                    }
                    for source in entry.sources {
                        if !sources
                            .iter()
                            .any(|known| known.ip == source.ip && known.port == source.port)
                        {
                            sources.push(source);
                        }
                    }
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                if error.kind() != io::ErrorKind::Interrupted {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    sources
}

/// Merges `incoming` search results into `results`, deduplicating by file
/// hash and summing the availability/sources tag on duplicates.
pub fn merge_search_results(results: &mut Vec<SearchResultItem>, incoming: Vec<SearchResultItem>) {
    for item in incoming {
        if let Some(existing) = results.iter_mut().find(|known| known.hash == item.hash) {
            let total = existing
                .sources()
                .unwrap_or(0)
                .saturating_add(item.sources().unwrap_or(0));
            let id = TagId::Id(FileTag::Sources as u8);
            if let Some(tag) = existing.tags.iter_mut().find(|tag| tag.id == id) {
                tag.value = TagValue::Uint32(total);
            } else {
                existing.tags.push(Tag::new(id, TagValue::Uint32(total)));
            }
        } else {
            results.push(item);
        }
    }
}

/// One entry of a `SearchResult` (server command 0x33).
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResultItem {
    pub hash: [u8; 16],
    pub ip: u32,
    pub port: u16,
    pub tags: Vec<Tag>,
}

impl SearchResultItem {
    fn parse_fields(cursor: &mut Cursor<&[u8]>, hash: [u8; 16]) -> io::Result<Self> {
        let ip = read_u32(cursor)?;
        let port = read_u16(cursor)?;
        let tag_count = read_u32(cursor)? as usize;
        if tag_count > MAX_ITEMS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "too many tags in search result",
            ));
        }

        let mut tags = Vec::with_capacity(tag_count);
        for _ in 0..tag_count {
            tags.push(Tag::read(cursor)?);
        }

        Ok(Self {
            hash,
            ip,
            port,
            tags,
        })
    }

    /// Parses one result entry (hash, ip, port, tags) from `cursor`.
    pub fn parse_one(cursor: &mut Cursor<&[u8]>) -> io::Result<Self> {
        let mut hash = [0u8; 16];
        cursor.read_exact(&mut hash)?;
        Self::parse_fields(cursor, hash)
    }

    pub fn parse_all(payload: &[u8]) -> io::Result<Vec<Self>> {
        let mut cursor = Cursor::new(payload);
        let count = read_u32(&mut cursor)? as usize;
        let limit = count.min(MAX_SEARCH_RESULT_ITEMS);

        let mut items = Vec::with_capacity(limit);
        for _ in 0..limit {
            let mut hash = [0u8; 16];
            if let Err(error) = cursor.read_exact(&mut hash) {
                // Real servers may announce a very large total count while
                // the packet carries only a bounded batch of entries (or an
                // older cap was reached). Return the safely parsed prefix.
                if !items.is_empty() && error.kind() == io::ErrorKind::UnexpectedEof {
                    break;
                }
                return Err(error);
            }
            items.push(Self::parse_fields(&mut cursor, hash)?);
        }
        Ok(items)
    }

    pub fn tag_value(&self, id: FileTag) -> Option<&TagValue> {
        self.tags
            .iter()
            .find(|tag| tag.id == TagId::Id(id as u8))
            .map(|tag| &tag.value)
    }

    pub fn name(&self) -> Option<&str> {
        match self.tag_value(FileTag::Name)? {
            TagValue::String(name) => Some(name),
            _ => None,
        }
    }

    /// eDonkey server search result rating: low byte is `average * 51`.
    pub fn rating(&self) -> Option<u8> {
        let decode = |byte: u8| {
            if byte <= 5 {
                byte
            } else {
                (byte / 51).min(5)
            }
        };
        match self.tag_value(FileTag::FileRating)? {
            TagValue::Uint32(raw) => Some(decode((*raw & 0xFF) as u8)),
            TagValue::Uint8(raw) => Some(decode(*raw)),
            _ => None,
        }
    }

    pub fn comment(&self) -> Option<&str> {
        match self.tag_value(FileTag::Description)? {
            TagValue::String(comment) if !comment.is_empty() => Some(comment),
            _ => None,
        }
    }

    fn uint_tag(&self, id: FileTag) -> Option<u32> {
        match self.tag_value(id)? {
            TagValue::Uint8(value) => Some(u32::from(*value)),
            TagValue::Uint16(value) => Some(u32::from(*value)),
            TagValue::Uint32(value) => Some(*value),
            TagValue::Uint64(value) => u32::try_from(*value).ok(),
            _ => None,
        }
    }

    pub fn size(&self) -> Option<u32> {
        self.uint_tag(FileTag::Size)
    }

    /// 64-bit file size combining the low `Size` tag and optional
    /// `FileSizeHi` tag used for files larger than 4 GiB.
    pub fn size64(&self) -> Option<u64> {
        let low = self.size()? as u64;
        let high = self.uint_tag(FileTag::FileSizeHi).unwrap_or(0) as u64;
        Some(low | (high << 32))
    }

    pub fn sources(&self) -> Option<u32> {
        self.uint_tag(FileTag::Sources)
    }

    pub fn completed(&self) -> Option<u32> {
        self.uint_tag(FileTag::Completed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ProtocolType;

    #[test]
    fn login_request_layout() {
        let request = LoginRequest::new([0xAA; 16], 0, 4662, "lphant");
        let packet = request.to_packet();
        assert_eq!(packet.command, ServerCommand::LoginRequest as u8);
        assert_eq!(&packet.payload[0..16], &[0xAA; 16]);
        assert_eq!(&packet.payload[16..20], &0u32.to_le_bytes());
        assert_eq!(&packet.payload[20..22], &4662u16.to_le_bytes());
        assert_eq!(&packet.payload[22..26], &5u32.to_le_bytes());
        assert!(packet.payload.len() > 26);
    }

    #[test]
    fn login_tags_match_351_oracle() {
        // Tags captured from the 3.51 kernel (`jx`) against a local mock
        // server (see tests/differential.sh, T23): same ids, types and
        // values except the volatile user hash and user name (tag 1),
        // which the differential comparator normalizes.
        let request = LoginRequest::new([0xAA; 16], 0, 4662, "lphant");
        let packet = request.to_packet();

        let mut cursor = Cursor::new(&packet.payload[26..]);
        let mut tags = Vec::new();
        for _ in 0..5 {
            tags.push(Tag::read(&mut cursor).unwrap());
        }
        assert_eq!(cursor.position() as usize, packet.payload.len() - 26);
        assert_eq!(
            tags,
            vec![
                Tag::new(TagId::Id(1), TagValue::String("lphant".into())),
                Tag::new(TagId::Id(17), TagValue::Uint32(60)),
                Tag::new(TagId::Id(15), TagValue::Uint32(4662)),
                // 0x119 | client obfuscation (0x200) | server (0x400).
                Tag::new(TagId::Id(32), TagValue::Uint32(1817)),
                Tag::new(TagId::Id(251), TagValue::Uint32(336_120_832)),
            ]
        );
    }

    #[test]
    fn search_request_wire_bytes_match_351_oracle() {
        // Captured from the 3.51 kernel for `search testquery`: the
        // payload must match byte for byte (T23).
        let packet = SearchRequest::new("testquery").to_packet();
        assert_eq!(packet.command, ServerCommand::SearchRequest as u8);
        let mut payload = vec![0x01u8, 0x09, 0x00];
        payload.extend_from_slice(b"testquery");
        assert_eq!(packet.payload, payload);
    }

    fn global_result_entry(hash: [u8; 16], name: &str, size: u32, sources: u32) -> Vec<u8> {
        let mut bytes = hash.to_vec();
        bytes.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        bytes.extend_from_slice(&4661u16.to_le_bytes());
        bytes.extend_from_slice(&3u32.to_le_bytes());
        for tag in [
            Tag::new(
                TagId::Id(FileTag::Name as u8),
                TagValue::String(name.to_string()),
            ),
            Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(size)),
            Tag::new(TagId::Id(FileTag::Sources as u8), TagValue::Uint32(sources)),
        ] {
            tag.write(&mut bytes).unwrap();
        }
        bytes
    }

    #[test]
    fn global_search_request_wire_layout() {
        let bytes = GlobalSearchRequest::new("zital").to_udp_bytes();
        assert_eq!(
            bytes,
            vec![0xE3, 0x92, 0x01, 0x05, 0x00, b'z', b'i', b't', b'a', b'l']
        );
    }

    #[test]
    fn parses_multiple_global_search_entries_per_datagram() {
        let mut datagram = vec![0xE3, 0x99];
        datagram.extend_from_slice(&global_result_entry([0x11; 16], "zital-one.bin", 1_000, 4));
        datagram.extend_from_slice(&[0xE3, 0x99]);
        datagram.extend_from_slice(&global_result_entry([0x22; 16], "zital-two.bin", 2_000, 7));
        let items = parse_global_search_results(&datagram).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].hash, [0x11; 16]);
        assert_eq!(items[0].name(), Some("zital-one.bin"));
        assert_eq!(items[0].sources(), Some(4));
        assert_eq!(items[1].hash, [0x22; 16]);
        assert_eq!(items[1].name(), Some("zital-two.bin"));
        assert_eq!(items[1].sources(), Some(7));
        assert!(parse_global_search_results(&[0xE3, 0x92]).is_err());
    }

    #[test]
    fn merge_search_results_deduplicates_and_sums_sources() {
        let item = |hash: [u8; 16], name: &str, sources: u32| SearchResultItem {
            hash,
            ip: 0x0102_0304,
            port: 4661,
            tags: vec![
                Tag::new(
                    TagId::Id(FileTag::Name as u8),
                    TagValue::String(name.to_string()),
                ),
                Tag::new(TagId::Id(FileTag::Sources as u8), TagValue::Uint32(sources)),
            ],
        };
        let mut results = vec![item([0x33; 16], "local.bin", 3)];
        merge_search_results(
            &mut results,
            vec![
                item([0x33; 16], "global.bin", 4),
                item([0x44; 16], "other.bin", 1),
            ],
        );
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].name(), Some("local.bin"));
        assert_eq!(results[0].sources(), Some(7));
        assert_eq!(results[1].hash, [0x44; 16]);
        assert_eq!(results[1].sources(), Some(1));
    }

    #[test]
    fn global_search_udp_sends_request_and_collects_response() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = server.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let mut buffer = [0u8; 2048];
            let (length, sender) = server.recv_from(&mut buffer).unwrap();
            assert_eq!(
                &buffer[..length],
                GlobalSearchRequest::new("zital").to_udp_bytes().as_slice()
            );
            let mut datagram = vec![0xE3, 0x99];
            datagram.extend_from_slice(&global_result_entry(
                [0x44; 16],
                "zital-found.bin",
                3_000,
                5,
            ));
            server.send_to(&datagram, sender).unwrap();
        });
        let items = global_search_udp(&[server_addr], "zital", Duration::from_secs(1));
        handle.join().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name(), Some("zital-found.bin"));
        assert_eq!(items[0].sources(), Some(5));
    }

    #[test]
    fn global_sources_udp_collects_matching_sources() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = server.local_addr().unwrap();
        let hash = [0x5A; 16];
        let handle = std::thread::spawn(move || {
            let mut buffer = [0u8; 2048];
            let (length, sender) = server.recv_from(&mut buffer).unwrap();
            let mut expected = vec![0xE3, 0x9A];
            expected.extend_from_slice(&hash);
            assert_eq!(&buffer[..length], expected.as_slice());
            let mut datagram = vec![0xE3, 0x9B];
            datagram.extend_from_slice(&hash);
            datagram.push(1);
            datagram.extend_from_slice(&u32::from_le_bytes([127, 0, 0, 1]).to_le_bytes());
            datagram.extend_from_slice(&5000u16.to_le_bytes());
            server.send_to(&datagram, sender).unwrap();
        });
        let sources = global_sources_udp(&[server_addr], &hash, Duration::from_millis(300));
        handle.join().unwrap();
        assert_eq!(
            sources,
            vec![Source {
                ip: u32::from_le_bytes([127, 0, 0, 1]),
                port: 5000,
                crypt_options: 0,
                user_hash: None,
            }]
        );
    }

    #[test]
    fn id_change_parse() {
        let mut payload = 0x1234_5678u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&0x40u32.to_le_bytes());
        payload.extend_from_slice(&5000u32.to_le_bytes());
        let change = IdChange::parse(&payload).unwrap();
        assert_eq!(change.id, 0x1234_5678);
        assert_eq!(change.tcp_flags, Some(0x40));
        assert_eq!(change.main_port, Some(5000));
    }

    #[test]
    fn offer_files_packet_encodes_files_limits_and_large_tags() {
        let normal = OfferedFile::new([0x11; 16], "ubuntu.iso", 4096);
        let large = OfferedFile::new([0x22; 16], "movie.mkv", (4u64 << 30) + 1);
        let restricted = OfferFilesRequest::new(
            vec![normal.clone(), large.clone()],
            0x1234_5678,
            4662,
            SRV_TCPFLG_TYPETAGINTEGER,
        )
        .to_packet();
        assert_eq!(restricted.command, ServerCommand::OfferFiles as u8);
        let mut cursor = Cursor::new(restricted.payload.as_slice());
        let count = u32::from_le_bytes(cursor.get_ref()[0..4].try_into().unwrap());
        assert_eq!(count, 1);
        cursor.set_position(4);
        let mut hash = [0u8; 16];
        cursor.read_exact(&mut hash).unwrap();
        assert_eq!(hash, normal.file_hash);
        assert_eq!(read_u32(&mut cursor).unwrap(), 0x1234_5678);
        assert_eq!(read_u16(&mut cursor).unwrap(), 4662);
        let tag_count = read_u32(&mut cursor).unwrap();
        assert_eq!(tag_count, 3);
        let mut tags = Vec::new();
        for _ in 0..tag_count {
            tags.push(Tag::read(&mut cursor).unwrap());
        }
        assert!(tags.iter().any(|tag| {
            matches!((&tag.id, &tag.value), (TagId::Id(1), TagValue::String(name)) if name == "ubuntu.iso")
        }));
        assert!(tags.iter().any(|tag| {
            matches!(tag.id, TagId::Id(3)) && tag.value == TagValue::String("Pro".into())
        }));

        let allowed = OfferFilesRequest::new(
            vec![normal, large],
            0x1234_5678,
            4662,
            SRV_TCPFLG_LARGEFILES,
        )
        .to_packet();
        let mut cursor = Cursor::new(allowed.payload.as_slice());
        let count = read_u32(&mut cursor).unwrap();
        assert_eq!(count, 2);
        let mut second_tags = Vec::new();
        for index in 0..2 {
            let mut hash = [0u8; 16];
            cursor.read_exact(&mut hash).unwrap();
            let _id = read_u32(&mut cursor).unwrap();
            let _port = read_u16(&mut cursor).unwrap();
            let tag_count = read_u32(&mut cursor).unwrap();
            let mut tags = Vec::new();
            for _ in 0..tag_count {
                tags.push(Tag::read(&mut cursor).unwrap());
            }
            if index == 0 {
                assert_eq!(hash, [0x11; 16]);
            } else {
                assert_eq!(hash, [0x22; 16]);
                second_tags = tags;
            }
        }
        assert!(second_tags.iter().any(|tag| {
            matches!(
                (&tag.id, &tag.value),
                (TagId::Id(0x3A), TagValue::Uint32(1))
            )
        }));
        assert!(second_tags
            .iter()
            .any(|tag| { matches!((&tag.id, &tag.value), (TagId::Id(2), TagValue::Uint32(1))) }));

        let compressed = OfferFilesRequest::new(
            vec![OfferedFile::new([0x33; 16], "file.mp3", 10)],
            0x1234_5678,
            4662,
            SRV_TCPFLG_COMPRESSION,
        )
        .to_packet();
        let mut cursor = Cursor::new(compressed.payload.as_slice());
        assert_eq!(read_u32(&mut cursor).unwrap(), 1);
        let mut hash = [0u8; 16];
        cursor.read_exact(&mut hash).unwrap();
        assert_eq!(read_u32(&mut cursor).unwrap(), 0xfbfb_fbfb);
        assert_eq!(read_u16(&mut cursor).unwrap(), 0xfbfb);
    }

    #[test]
    fn server_ident_and_message() {
        let mut ident = vec![0u8; 30];
        ident.extend_from_slice(&4u16.to_le_bytes());
        ident.extend_from_slice(b"srv1");
        ident.extend_from_slice(&[0u8; 4]);
        ident.extend_from_slice(&5u16.to_le_bytes());
        ident.extend_from_slice(b"hello");
        let parsed = ServerIdent::parse(&ident).unwrap();
        assert_eq!(parsed.name, "srv1");
        assert_eq!(parsed.description, "hello");

        let mut message = 6u16.to_le_bytes().to_vec();
        message.extend_from_slice(b"hi all");
        assert_eq!(ServerMessage::parse(&message).unwrap().message, "hi all");
    }

    #[test]
    fn server_list_parse() {
        let mut payload = vec![2u8];
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&4661u16.to_le_bytes());
        payload.extend_from_slice(&0x0506_0708u32.to_le_bytes());
        payload.extend_from_slice(&4662u16.to_le_bytes());

        let servers = parse_server_list(&payload).unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(
            servers[0],
            ServerListEntry {
                ip: 0x0102_0304,
                port: 4661
            }
        );
        assert_eq!(servers[1].port, 4662);
    }

    #[test]
    fn get_server_list_request_is_empty() {
        let packet = GetServerListRequest::new().to_packet();
        assert_eq!(packet.command, ServerCommand::GetServerList as u8);
        assert_eq!(packet.command, 0x14);
        assert!(packet.payload.is_empty());
    }

    #[test]
    fn search_result_parse() {
        let mut payload = 1u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0xBB; 16]);
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&5000u16.to_le_bytes());
        payload.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(
            TagId::Id(FileTag::Name as u8),
            TagValue::String("file.bin".into()),
        )
        .write(&mut payload)
        .unwrap();
        Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(1000))
            .write(&mut payload)
            .unwrap();

        let items = SearchResultItem::parse_all(&payload).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name(), Some("file.bin"));
        assert_eq!(items[0].size(), Some(1000));
        assert_eq!(items[0].port, 5000);
    }

    #[test]
    fn parses_packed_search_result_fixture() {
        let bytes = include_bytes!("../tests/fixtures/packed_search_result.bin");
        let mut input = Cursor::new(bytes.as_slice());
        let packet = Packet::read(&mut input).unwrap();
        assert_eq!(packet.protocol, ProtocolType::EDonkey);
        assert_eq!(packet.command, ServerCommand::SearchResult as u8);

        let items = SearchResultItem::parse_all(&packet.payload).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].hash, [0x11; 16]);
        assert_eq!(items[0].port, 4662);
        assert_eq!(items[0].name(), Some("sample.iso"));
        assert_eq!(items[0].size(), Some(123456));
        assert_eq!(items[0].sources(), Some(5));
        assert_eq!(items[1].hash, [0x22; 16]);
        assert_eq!(items[1].port, 5000);
        assert_eq!(items[1].name(), Some("doc.pdf"));
        assert_eq!(items[1].size(), Some(2048));
        assert_eq!(items[1].sources(), None);
    }

    #[test]
    fn oversized_search_result_returns_safe_prefix() {
        let mut payload = ((MAX_SEARCH_RESULT_ITEMS as u32) + 100)
            .to_le_bytes()
            .to_vec();
        for index in 0..2u8 {
            payload.extend_from_slice(&[index; 16]);
            payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
            payload.extend_from_slice(&5000u16.to_le_bytes());
            payload.extend_from_slice(&0u32.to_le_bytes());
        }
        let items = SearchResultItem::parse_all(&payload).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].hash, [0u8; 16]);
        assert_eq!(items[1].hash, [1u8; 16]);
    }

    #[test]
    fn callback_request_and_response_wire() {
        let request = CallbackRequest::new(0x1234_5678);
        let packet = request.to_packet();
        assert_eq!(packet.command, ServerCommand::CallBackRequest as u8);
        assert_eq!(packet.command, 0x1C);
        assert_eq!(packet.payload, 0x1234_5678u32.to_le_bytes());
        assert_eq!(CallbackRequest::parse(&packet.payload).unwrap(), request);
        assert!(CallbackRequest::parse(&[1, 2, 3]).is_err());

        let response = CallbackResponse {
            ip: u32::from_le_bytes([127, 0, 0, 9]),
            port: 5000,
        };
        let packet = response.to_packet();
        assert_eq!(packet.command, ServerCommand::CallBackRequested as u8);
        assert_eq!(packet.command, 0x35);
        assert_eq!(packet.payload, [127, 0, 0, 9, 0x88, 0x13]);
        assert_eq!(CallbackResponse::parse(&packet.payload).unwrap(), response);
        assert_eq!(response.socket_addr().to_string(), "127.0.0.9:5000");
        assert!(CallbackResponse::parse(&[0; 5]).is_err());
        assert!(CallbackResponse::parse(&[0; 7]).is_err());
        assert!(CallbackResponse::parse(&[0; 6]).is_err());
        let zero_port = [127, 0, 0, 9, 0, 0];
        assert!(CallbackResponse::parse(&zero_port).is_err());
    }

    #[test]
    fn low_id_limit_and_retry_helper() {
        assert!(is_low_id(1));
        assert!(is_low_id(LOW_ID_LIMIT));
        assert!(!is_high_id(LOW_ID_LIMIT));
        assert!(is_high_id(LOW_ID_LIMIT + 1));
        assert!(!is_low_id(0));
        assert!(!is_high_id(0));

        let change = IdChange::parse(&LOW_ID_LIMIT.to_le_bytes()).unwrap();
        assert!(change.is_low_id());
        assert!(!change.is_high_id());
        let high = IdChange::parse(&(LOW_ID_LIMIT + 1).to_le_bytes()).unwrap();
        assert!(high.is_high_id());

        // Fresh session without an advertised TCP port accepts the first LowID.
        let mut helper = LowIdRetryHelper::new(0, 0, 0);
        assert_eq!(helper.remaining(), 0);
        assert!(!helper.should_retry(0, 0));

        let mut helper = LowIdRetryHelper::new(0, 4662, 4672);
        assert_eq!(helper.remaining(), MAX_LOW_ID_RETRIES);
        assert!(helper.should_retry(4662, 4672));

        // After a HighID, decline the next three LowIDs, then accept.
        helper.got_high_id(4662, 4672);
        assert_eq!(helper.remaining(), MAX_LOW_ID_RETRIES);
        assert!(helper.should_retry(4662, 4672));
        assert!(helper.should_retry(4662, 4672));
        assert!(helper.should_retry(4662, 4672));
        assert!(!helper.should_retry(4662, 4672));

        // Changing ports cancels the retry budget.
        let mut initialized = LowIdRetryHelper::new(0x7F00_0001, 4662, 4672);
        assert_eq!(initialized.remaining(), MAX_LOW_ID_RETRIES);
        assert!(!initialized.should_retry(4663, 4672));
        assert_eq!(initialized.remaining(), 0);
    }

    #[test]
    fn random_and_truncated_server_payloads_never_panic() {
        let mut state = 0xFEED_1234u32;
        for length in 0..96u32 {
            for _ in 0..8 {
                let mut bytes = Vec::with_capacity(length as usize);
                for _ in 0..length {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    bytes.push(state as u8);
                }
                let _ = IdChange::parse(&bytes);
                let _ = ServerIdent::parse(&bytes);
                let _ = ServerMessage::parse(&bytes);
                let _ = parse_server_list(&bytes);
                let _ = CallbackResponse::parse(&bytes);
                let _ = SearchResultItem::parse_all(&bytes);
                let _ = crate::client::parse_found_sources(&bytes);
            }
        }
    }
    #[test]
    fn parses_search_result_rating_from_server_tag() {
        let mut payload = 1u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0x33; 16]);
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&0u16.to_le_bytes());
        payload.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(
            TagId::Id(FileTag::Name as u8),
            TagValue::String("rated.bin".into()),
        )
        .write(&mut payload)
        .unwrap();
        // Low byte 204 = 4 * 51, high byte source share.
        Tag::new(
            TagId::Id(FileTag::FileRating as u8),
            TagValue::Uint32(0x0000_80CC),
        )
        .write(&mut payload)
        .unwrap();
        let item = SearchResultItem::parse_all(&payload).unwrap().remove(0);
        assert_eq!(item.rating(), Some(4));
    }
}
