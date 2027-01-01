//! Parsed CLI commands.
//!
//! Source of truth: `CTelnetSession.m_ProcessCommand` and `m_DisplayHelp`
//! (Lphant 1.09, GPLv2).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilesFilter {
    pub started_only: bool,
    pub stopped_only: bool,
    /// `/L`
    pub local: bool,
    /// `/D`
    pub downloading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchSort {
    Size,
    Availability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriorityTarget {
    Servers,
    Files,
    Shared,
}

/// Kad actions exposed by the engine CLI (they extend the 1.09 grammar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KadAction {
    Status,
    Bootstrap(String),
    GetPeers(String),
    /// Iterative source lookup (four rounds over the closest nodes).
    Lookup(String),
    /// Iterative keyword lookup (`KADEMLIA2_SEARCH_KEY_REQ`).
    SearchKeyword(String),
    /// Iterative notes/comment lookup (`KADEMLIA2_SEARCH_NOTES_REQ`).
    Notes(String),
    /// Download one of the last keyword results.
    Download(usize),
    /// Expire stale nodes and ping the oldest node of each bucket.
    Refresh,
    /// UDP firewall probe against the closest known contact.
    Firewall,
    Publish {
        key: String,
        ip: String,
        tcp: u16,
        udp: u16,
    },
}

/// BitTorrent actions exposed by the engine CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtAction {
    List,
    Add(String),
    Pause(usize),
    Resume(usize),
    Remove {
        id: usize,
        delete_files: bool,
    },
    /// Show librqbit DHT stats and whether trackers/DHT are enabled.
    Dht,
    /// Show configured trackers and the last cached probe for one torrent.
    Trackers(usize),
    /// Run one explicit diagnostic tracker announce for a torrent.
    Probe(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchEngine {
    Ed2k,
    Kad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchRequest {
    /// `match-torrent <torrent_id> [query]`: find eDonkey/Kad candidates for a
    /// managed torrent.
    Torrent {
        torrent_id: usize,
        query: Option<String>,
    },
    /// `match-torrent ed2k|kad <result_index> [--torrent <path>]`: find
    /// managed or local `.torrent` candidates for an eDonkey/Kad search result.
    Result {
        engine: MatchEngine,
        index: usize,
        torrent_file: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpFilterAction {
    Status,
    Reload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Exit,
    Help,
    Config,
    Status,
    Shared,
    Uploads,
    Threads,
    Memory,
    Servers {
        limit: Option<usize>,
    },
    /// Ask the connected server for its list and persist `server.met`.
    RefreshServers,
    /// Replace the server list from a local `server.met` path (or URL when
    /// invoked from the web front-end). `cleanup` removes a temporary upload
    /// after reading it.
    LoadServers {
        target: String,
        cleanup: bool,
    },
    Connect {
        index: Option<usize>,
    },
    Disconnect,
    /// `callback <client-id>`: ask the connected server for a LowID callback
    /// address (`CallBackRequest` 0x1C / `CallBackRequested` 0x35).
    Callback {
        client_id: u32,
    },
    Files(FilesFilter),
    Sources {
        index: usize,
        only_downloading: bool,
    },
    FileInfo {
        index: usize,
    },
    FileNames {
        index: usize,
    },
    FileComments {
        index: usize,
    },
    SetFileComment {
        index: usize,
        comment: String,
    },
    SetFileRating {
        index: usize,
        rating: u8,
    },
    Cancel {
        index: usize,
    },
    Stop {
        index: Option<usize>,
        all: bool,
    },
    Resume {
        index: Option<usize>,
        all: bool,
    },
    /// `sted` / `stbt`: stop one network side of a hybrid download.
    StopHybrid {
        index: Option<usize>,
        all: bool,
        bt: bool,
    },
    /// `resued` / `resubt`: resume one network side of a hybrid download.
    ResumeHybrid {
        index: Option<usize>,
        all: bool,
        bt: bool,
    },
    Search {
        query: String,
    },
    DisplaySearch {
        limit: Option<usize>,
        sort: Option<SearchSort>,
        descending: bool,
    },
    Download {
        index: usize,
    },
    /// `ed2k://|file|...|/` (sent without an `addlink` prefix).
    AddLink {
        link: String,
    },
    SetPass {
        password: String,
    },
    SetConfig {
        key: String,
        value: String,
    },
    Priority {
        target: PriorityTarget,
        priority: u8,
        index: usize,
    },
    /// `sharedpriority <hash-hex> <priority>`: upload priority by file hash.
    SharedPriority {
        hash: String,
        priority: u8,
    },
    Kad(KadAction),
    BitTorrent(BtAction),
    IpFilter(IpFilterAction),
    /// `attach <n> <elink>`: hybrid torrent ↔ ed2k link attachment.
    Attach {
        index: usize,
        link: String,
    },
    /// `detachelink <n>`.
    DetachLink {
        index: usize,
    },
    /// `match-torrent ...`: cross-network candidate search.
    MatchTorrent(MatchRequest),
    /// `match-attach [torrent_id] <candidate_index>`: attach a matched
    /// candidate through the hybrid download path.
    MatchAttach {
        torrent_id: Option<usize>,
        index: usize,
    },
    Empty,
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    MissingArgument(&'static str),
    InvalidIndex(String),
    InvalidPriority(String),
    InvalidPriorityTarget(String),
    InvalidSort(String),
    InvalidKadAction(String),
    InvalidBtAction(String),
    InvalidIpFilterAction(String),
    InvalidClientId(String),
    InvalidRating(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArgument(what) => write!(f, "missing argument: {what}"),
            Self::InvalidIndex(value) => write!(f, "invalid index: {value}"),
            Self::InvalidPriority(value) => write!(f, "invalid priority: {value}"),
            Self::InvalidPriorityTarget(value) => write!(f, "invalid priority target: {value}"),
            Self::InvalidSort(value) => write!(f, "invalid sort: {value}"),
            Self::InvalidKadAction(value) => write!(f, "invalid kad action: {value}"),
            Self::InvalidBtAction(value) => write!(f, "invalid bt action: {value}"),
            Self::InvalidIpFilterAction(value) => write!(f, "invalid ipfilter action: {value}"),
            Self::InvalidClientId(value) => write!(f, "invalid client id: {value}"),
            Self::InvalidRating(value) => write!(f, "invalid rating: {value}"),
        }
    }
}

impl std::error::Error for ParseError {}

pub fn parse(line: &str) -> Result<Command, ParseError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(Command::Empty);
    }

    let (head, rest) = split_head(trimmed);

    Ok(match head {
        "exit" | "quit" | "bye" | "close" => Command::Exit,
        "help" => Command::Help,
        "config" => Command::Config,
        "status" => Command::Status,
        "shared" => Command::Shared,
        "uploads" => Command::Uploads,
        "threads" => Command::Threads,
        "memory" => Command::Memory,
        "servers" => {
            let trimmed = rest.trim();
            if trimmed.eq_ignore_ascii_case("refresh") {
                Command::RefreshServers
            } else {
                let (verb, tail) = split_head(trimmed);
                if verb.eq_ignore_ascii_case("load") || verb.eq_ignore_ascii_case("import") {
                    let target = tail.trim();
                    if target.is_empty() {
                        return Err(ParseError::MissingArgument("server.met path"));
                    }
                    Command::LoadServers {
                        target: target.to_string(),
                        cleanup: verb.eq_ignore_ascii_case("import"),
                    }
                } else {
                    Command::Servers {
                        limit: parse_optional_usize(rest)?,
                    }
                }
            }
        }
        "connect" => Command::Connect {
            index: parse_optional_usize(rest)?,
        },
        "disconnect" => Command::Disconnect,
        "callback" => Command::Callback {
            client_id: parse_client_id(rest)?,
        },
        "files" => Command::Files(parse_files_filter(rest)),
        "sources" => {
            let (index, tail) = split_head(rest.trim());
            let index = parse_usize(index)?;
            let only_downloading = tail.trim().eq_ignore_ascii_case("/D");
            Command::Sources {
                index,
                only_downloading,
            }
        }
        "fileinfo" => Command::FileInfo {
            index: parse_usize(rest)?,
        },
        "filenames" => Command::FileNames {
            index: parse_usize(rest)?,
        },
        "filecomments" => Command::FileComments {
            index: parse_usize(rest)?,
        },
        "setcomment" => {
            let (index, comment) = split_head(rest.trim_start());
            Command::SetFileComment {
                index: parse_usize(index)?,
                comment: comment.trim().to_string(),
            }
        }
        "setrating" => {
            let (index, rating) = split_head(rest.trim());
            let index = parse_usize(index)?;
            let value = rating.trim();
            let rating: u8 = value
                .parse()
                .map_err(|_| ParseError::InvalidRating(value.to_string()))?;
            if rating > 5 {
                return Err(ParseError::InvalidRating(value.to_string()));
            }
            Command::SetFileRating { index, rating }
        }
        "cancel" => Command::Cancel {
            index: parse_usize(rest)?,
        },
        "stop" => parse_stop_resume(rest, false)?,
        "resume" => parse_stop_resume(rest, true)?,
        "sted" => parse_hybrid_stop_resume(rest, false, false)?,
        "stbt" => parse_hybrid_stop_resume(rest, false, true)?,
        "resued" => parse_hybrid_stop_resume(rest, true, false)?,
        "resubt" => parse_hybrid_stop_resume(rest, true, true)?,
        "search" => {
            let query = rest.trim();
            if query.is_empty() {
                return Err(ParseError::MissingArgument("search query"));
            }
            Command::Search {
                query: query.to_string(),
            }
        }
        "displaysearch" => parse_display_search(rest)?,
        "download" => Command::Download {
            index: parse_usize(rest)?,
        },
        "setpass" => {
            let password = rest.trim();
            if password.is_empty() {
                return Err(ParseError::MissingArgument("password"));
            }
            Command::SetPass {
                password: password.to_string(),
            }
        }
        "setconfig" => {
            let mut parts = rest.trim().splitn(2, char::is_whitespace);
            let key = parts.next().filter(|part| !part.is_empty());
            let value = parts.next().map(str::trim).filter(|part| !part.is_empty());
            match (key, value) {
                (Some(key), Some(value)) => Command::SetConfig {
                    key: key.to_string(),
                    value: value.to_string(),
                },
                _ => return Err(ParseError::MissingArgument("setconfig <key> <value>")),
            }
        }
        "priority" => parse_priority(rest)?,
        "sharedpriority" => {
            let mut parts = rest.split_whitespace();
            let (Some(hash), Some(priority), None) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(ParseError::MissingArgument(
                    "sharedpriority <hash-hex> <priority>",
                ));
            };
            let priority = priority
                .parse::<u8>()
                .map_err(|_| ParseError::InvalidPriority(rest.to_string()))?;
            Command::SharedPriority {
                hash: hash.to_string(),
                priority,
            }
        }
        "kad" => Command::Kad(parse_kad(rest)?),
        "bt" | "bittorrent" => Command::BitTorrent(parse_bt(rest)?),
        "ipfilter" => Command::IpFilter(match rest.trim().to_ascii_lowercase().as_str() {
            "reload" => IpFilterAction::Reload,
            "" | "status" => IpFilterAction::Status,
            _ => return Err(ParseError::InvalidIpFilterAction(rest.trim().to_string())),
        }),
        "torrent" => {
            let target = rest.trim();
            if target.is_empty() {
                return Err(ParseError::MissingArgument("torrent <path|url>"));
            }
            Command::BitTorrent(BtAction::Add(target.to_string()))
        }
        "attach" => {
            let mut parts = rest.split_whitespace();
            let (Some(index), Some(link)) = (parts.next(), parts.next()) else {
                return Err(ParseError::MissingArgument("attach <n> <elink>"));
            };
            Command::Attach {
                index: index
                    .parse()
                    .map_err(|_| ParseError::InvalidIndex(index.to_string()))?,
                link: link.to_string(),
            }
        }
        "detachelink" => Command::DetachLink {
            index: parse_usize(rest)?,
        },
        "match-torrent" => parse_match_torrent(rest)?,
        "match-attach" => parse_match_attach(rest)?,
        other if other.starts_with("ed2k") => Command::AddLink {
            link: trimmed.to_string(),
        },
        _ => Command::Unknown(trimmed.to_string()),
    })
}

fn parse_kad(rest: &str) -> Result<KadAction, ParseError> {
    let (sub, tail) = split_head(rest.trim());
    Ok(match sub {
        "" | "status" => KadAction::Status,
        "bootstrap" => {
            let addr = tail.trim();
            if addr.is_empty() {
                return Err(ParseError::MissingArgument("kad bootstrap <ip:port>"));
            }
            KadAction::Bootstrap(addr.to_string())
        }
        "getpeers" => {
            let key = tail.trim();
            if key.is_empty() {
                return Err(ParseError::MissingArgument("kad getpeers <key-hex>"));
            }
            KadAction::GetPeers(key.to_string())
        }
        "refresh" => KadAction::Refresh,
        "firewall" => KadAction::Firewall,
        "search" | "lookup" => {
            let key = tail.trim();
            if key.is_empty() {
                return Err(ParseError::MissingArgument("kad search <key-hex>"));
            }
            KadAction::Lookup(key.to_string())
        }
        "searchkey" | "keyword" => {
            let key = tail.trim();
            if key.is_empty() {
                return Err(ParseError::MissingArgument("kad searchkey <key-hex>"));
            }
            KadAction::SearchKeyword(key.to_string())
        }
        "notes" => {
            let key = tail.trim();
            if key.is_empty() {
                return Err(ParseError::MissingArgument("kad notes <key-hex>"));
            }
            KadAction::Notes(key.to_string())
        }
        "download" => KadAction::Download(parse_usize(tail)?),
        "publish" => {
            let mut parts = tail.split_whitespace();
            let (Some(key), Some(ip), Some(tcp), Some(udp)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err(ParseError::MissingArgument(
                    "kad publish <key-hex> <ip> <tcp-port> <udp-port>",
                ));
            };
            if parts.next().is_some() {
                return Err(ParseError::MissingArgument(
                    "kad publish <key-hex> <ip> <tcp-port> <udp-port>",
                ));
            }
            KadAction::Publish {
                key: key.to_string(),
                ip: ip.to_string(),
                tcp: tcp
                    .parse()
                    .map_err(|_| ParseError::InvalidIndex(tcp.to_string()))?,
                udp: udp
                    .parse()
                    .map_err(|_| ParseError::InvalidIndex(udp.to_string()))?,
            }
        }
        other => return Err(ParseError::InvalidKadAction(other.to_string())),
    })
}

fn parse_bt(rest: &str) -> Result<BtAction, ParseError> {
    let (sub, tail) = split_head(rest.trim());
    Ok(match sub {
        "" | "list" => BtAction::List,
        "add" => {
            let target = tail.trim();
            if target.is_empty() {
                return Err(ParseError::MissingArgument("bt add <file.torrent|magnet>"));
            }
            BtAction::Add(target.to_string())
        }
        "pause" => BtAction::Pause(parse_usize(tail)?),
        "resume" | "start" => BtAction::Resume(parse_usize(tail)?),
        "dht" => BtAction::Dht,
        "trackers" | "tracker" => BtAction::Trackers(parse_usize(tail)?),
        "probe" | "diagnose" => BtAction::Probe(parse_usize(tail)?),
        "remove" => {
            let mut parts = tail.split_whitespace();
            let id = parts
                .next()
                .ok_or(ParseError::MissingArgument("bt remove <id>"))?;
            let id = id
                .parse()
                .map_err(|_| ParseError::InvalidIndex(id.to_string()))?;
            BtAction::Remove {
                id,
                delete_files: parts.any(|part| part == "/delete"),
            }
        }
        other => return Err(ParseError::InvalidBtAction(other.to_string())),
    })
}

fn split_head(text: &str) -> (&str, &str) {
    match text.find(char::is_whitespace) {
        Some(index) => (&text[..index], &text[index..]),
        None => (text, ""),
    }
}

fn parse_usize(text: &str) -> Result<usize, ParseError> {
    let value = text.trim();
    value
        .parse::<usize>()
        .map_err(|_| ParseError::InvalidIndex(value.to_string()))
}

/// Parses a LowID client id given as decimal (`1234`) or hexadecimal
/// (`0x00abcdef` / `ABCDEF`).
fn parse_client_id(text: &str) -> Result<u32, ParseError> {
    let value = text.trim();
    if value.is_empty() {
        return Err(ParseError::MissingArgument("callback <client-id-u32|hex>"));
    }
    let (digits, radix) = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        (hex, 16)
    } else if value
        .bytes()
        .any(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_digit())
    {
        (value, 16)
    } else {
        (value, 10)
    };
    if digits.is_empty() {
        return Err(ParseError::InvalidClientId(value.to_string()));
    }
    u32::from_str_radix(digits, radix).map_err(|_| ParseError::InvalidClientId(value.to_string()))
}

fn parse_optional_usize(text: &str) -> Result<Option<usize>, ParseError> {
    let value = text.trim();
    if value.is_empty() {
        Ok(None)
    } else {
        parse_usize(value).map(Some)
    }
}

fn parse_files_filter(rest: &str) -> FilesFilter {
    let mut filter = FilesFilter::default();
    for token in rest.split_whitespace() {
        match token.to_ascii_lowercase().as_str() {
            "/started" => filter.started_only = true,
            "/stopped" => filter.stopped_only = true,
            "/l" => filter.local = true,
            "/d" => filter.downloading = true,
            _ => {}
        }
    }
    filter
}

fn parse_stop_resume(rest: &str, resume: bool) -> Result<Command, ParseError> {
    let value = rest.trim();
    if value.is_empty() {
        return Ok(if resume {
            Command::Resume {
                index: None,
                all: false,
            }
        } else {
            Command::Stop {
                index: None,
                all: false,
            }
        });
    }

    if value.eq_ignore_ascii_case("/all") {
        return Ok(if resume {
            Command::Resume {
                index: None,
                all: true,
            }
        } else {
            Command::Stop {
                index: None,
                all: true,
            }
        });
    }

    let index = parse_usize(value)?;
    Ok(if resume {
        Command::Resume {
            index: Some(index),
            all: false,
        }
    } else {
        Command::Stop {
            index: Some(index),
            all: false,
        }
    })
}

fn parse_match_attach(rest: &str) -> Result<Command, ParseError> {
    let trimmed = rest.trim();
    let (first, tail) = split_head(trimmed);
    if first.is_empty() {
        return Err(ParseError::MissingArgument(
            "match-attach [torrent_id] <candidate_index>",
        ));
    }
    let first = first
        .parse::<usize>()
        .map_err(|_| ParseError::InvalidIndex(first.to_string()))?;
    let tail = tail.trim();
    if tail.is_empty() {
        return Ok(Command::MatchAttach {
            torrent_id: None,
            index: first,
        });
    }
    let (second, remainder) = split_head(tail);
    if !remainder.trim().is_empty() {
        return Err(ParseError::InvalidIndex(remainder.trim().to_string()));
    }
    let index = second
        .parse::<usize>()
        .map_err(|_| ParseError::InvalidIndex(second.to_string()))?;
    Ok(Command::MatchAttach {
        torrent_id: Some(first),
        index,
    })
}

fn parse_match_torrent(rest: &str) -> Result<Command, ParseError> {
    let trimmed = rest.trim();
    let (head, tail) = split_head(trimmed);
    if head.is_empty() {
        return Err(ParseError::MissingArgument(
            "match-torrent <torrent_id> [query] | match-torrent <ed2k|kad> <index> [--torrent <path>]",
        ));
    }
    let engine = match head.to_ascii_lowercase().as_str() {
        "ed2k" | "edonkey" => Some(MatchEngine::Ed2k),
        "kad" => Some(MatchEngine::Kad),
        _ => None,
    };
    if let Some(engine) = engine {
        let (index_token, remainder) = split_head(tail.trim());
        if index_token.is_empty() {
            return Err(ParseError::MissingArgument(
                "match-torrent <ed2k|kad> <index> [--torrent <path>]",
            ));
        }
        let index = index_token
            .parse::<usize>()
            .map_err(|_| ParseError::InvalidIndex(index_token.to_string()))?;
        let remainder = remainder.trim();
        let torrent_file = if remainder.is_empty() {
            None
        } else if let Some(path) = remainder
            .strip_prefix("--torrent")
            .or_else(|| remainder.strip_prefix("torrent"))
        {
            let path = path.trim();
            if path.is_empty() {
                return Err(ParseError::MissingArgument("--torrent <path>"));
            }
            Some(path.to_string())
        } else {
            Some(remainder.to_string())
        };
        return Ok(Command::MatchTorrent(MatchRequest::Result {
            engine,
            index,
            torrent_file,
        }));
    }
    let torrent_id = head
        .parse::<usize>()
        .map_err(|_| ParseError::InvalidIndex(head.to_string()))?;
    let query = tail.trim();
    Ok(Command::MatchTorrent(MatchRequest::Torrent {
        torrent_id,
        query: (!query.is_empty()).then(|| query.to_string()),
    }))
}

fn parse_hybrid_stop_resume(rest: &str, resume: bool, bt: bool) -> Result<Command, ParseError> {
    let parsed = parse_stop_resume(rest, resume)?;
    Ok(match parsed {
        Command::Stop { index, all } => Command::StopHybrid { index, all, bt },
        Command::Resume { index, all } => Command::ResumeHybrid { index, all, bt },
        other => other,
    })
}

fn parse_display_search(rest: &str) -> Result<Command, ParseError> {
    let mut limit = None;
    let mut sort = None;
    let mut descending = false;

    for token in rest.split_whitespace() {
        match token.to_ascii_lowercase().as_str() {
            "size" => sort = Some(SearchSort::Size),
            "availability" => sort = Some(SearchSort::Availability),
            "asc" => descending = false,
            "desc" => descending = true,
            other => {
                if limit.is_none() {
                    limit = Some(
                        other
                            .parse::<usize>()
                            .map_err(|_| ParseError::InvalidSort(other.to_string()))?,
                    );
                } else {
                    return Err(ParseError::InvalidSort(other.to_string()));
                }
            }
        }
    }

    Ok(Command::DisplaySearch {
        limit,
        sort,
        descending,
    })
}

fn parse_priority(rest: &str) -> Result<Command, ParseError> {
    let mut parts = rest.split_whitespace();
    let target = parts
        .next()
        .ok_or(ParseError::MissingArgument("priority target"))?;
    let target = match target.to_ascii_lowercase().as_str() {
        "servers" => PriorityTarget::Servers,
        "files" => PriorityTarget::Files,
        "shared" => PriorityTarget::Shared,
        other => return Err(ParseError::InvalidPriorityTarget(other.to_string())),
    };
    let priority = parts
        .next()
        .ok_or(ParseError::MissingArgument("priority value"))?
        .parse::<u8>()
        .map_err(|_| ParseError::InvalidPriority(rest.to_string()))?;
    let index = parts
        .next()
        .ok_or(ParseError::MissingArgument("priority index"))?
        .parse::<usize>()
        .map_err(|_| ParseError::InvalidIndex(rest.to_string()))?;

    Ok(Command::Priority {
        target,
        priority,
        index,
    })
}

pub fn help_text() -> &'static str {
    "\
lphant help

cancel <n> : cancel a specific file, 'n' is the index
config : display the current config
connect [<n>] : connect to a server,'n' is the index
callback <client-id-u32|hex> : request a LowID callback address from the connected server
download <n> : download a file after a search, 'n' is the index
displaysearch [<n>] [size|availability] [asc|desc]: display the search, 'n' results are displayed
ed2k://|file|<name>|<size>|<hash>|/ : download an eLink
torrent <full path file>|<torrent url> : download a torrent
attach <n> <elink>: attach an elink to a torrent file, n is the torrent file index
detachelink <n>: detach an elink from a torrent file, n is the torrent file index
match-torrent <torrent_id> [query] : find eDonkey/Kad candidates for a torrent
match-torrent <ed2k|kad> <index> [--torrent <path>] : find torrent candidates for a search result
match-attach [torrent_id] <candidate_index> : attach a matched candidate as a hybrid download
exit or quit or bye or close : exit lphant
fileinfo <n> : display file information, 'n' is the index
filecomments <n> : display file comments, 'n' is the index
filenames <n> : display file names, 'n' is the index
setcomment <n> <text> : set the comment for file 'n'
setrating <n> <0-5> : set the rating for file 'n' 
files [/started] [/stopped] [/L] [/D]: display downloads
help : this help
memory : display memory usage
priority <servers|files|shared> <0|1|2|3|4|5> <n> : set a new priority at index 'n'
sharedpriority <hash-hex> <0|1|2|3|5> : set upload priority of a shared file by hash
resume [<n>]|[/all] : resume a specific file, 'n' is the index, or resume all files
resued [<n>]|[/all] : resume the edk sources of a hybrid file, 'n' is the index, or resume all files
resubt [<n>]|[/all] : resume the bittorrent sources of a hybrid file, 'n' is the index, or resume all files
servers [<n>|refresh|load <file.met>] : display the servers list, 'n' results are displayed, refresh it from the connected server, or load a server.met file
disconnect : disconnect from the current server
status : display lphant status (id, speed,...)
threads : display thread/count summary
search <file name> : search for a file
setpass <password> : set a new password to remote
setconfig <parameter> <value> : set a new parameter
sources <n> [/D]: display sources for a specific file, 'n' is the index, /D show only downloading sources
stop [<n>]|[/all] : stop a specific file, 'n' is the index, or stop all files
sted [<n>]|[/all] : stop the edk sources of a hybrid file, 'n' is the index, or stop all files
stbt [<n>]|[/all] : stop the bittorrent sources of a hybrid file, 'n' is the index, or stop all files
uploads : display uploads
shared : display your shared files
kad [status|bootstrap <ip:port>|refresh|firewall|getpeers <key-hex>|search <key-hex>|searchkey <key-hex>|notes <key-hex>|download <n>|publish <key-hex> <ip> <tcp> <udp>] : Kad node
ipfilter [status|reload] : show or reload ipfilter.dat / ipfilter_static.dat
bt [list|add <file.torrent|url|magnet>|pause <n>|resume <n>|remove <n> [/delete]] : BitTorrent
bt dht : show librqbit DHT diagnostics and tracker/DHT enabled flags
bt trackers <n> : show configured trackers and last probe for torrent <n>
bt probe <n> : probe trackers for torrent <n> (explicit manual diagnostic)
"
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback_command_parses_decimal_and_hex() {
        assert_eq!(
            parse("callback 12345678"),
            Ok(Command::Callback {
                client_id: 12_345_678
            })
        );
        assert_eq!(
            parse("callback 0x00abcdef"),
            Ok(Command::Callback {
                client_id: 0x00AB_CDEF
            })
        );
        assert_eq!(
            parse("callback ABCDEF"),
            Ok(Command::Callback {
                client_id: 0x00AB_CDEF
            })
        );
        assert_eq!(
            parse("callback 4294967295"),
            Ok(Command::Callback {
                client_id: u32::MAX
            })
        );
        assert!(matches!(
            parse("callback 4294967296"),
            Err(ParseError::InvalidClientId(_))
        ));
        assert!(matches!(
            parse("callback nope"),
            Err(ParseError::InvalidClientId(_))
        ));
        assert_eq!(
            parse("callback"),
            Err(ParseError::MissingArgument("callback <client-id-u32|hex>"))
        );
    }

    #[test]
    fn server_commands_parse() {
        assert_eq!(parse("disconnect"), Ok(Command::Disconnect));
        assert_eq!(parse("servers refresh"), Ok(Command::RefreshServers));
        assert_eq!(
            parse("servers load /tmp/server.met"),
            Ok(Command::LoadServers {
                target: "/tmp/server.met".into(),
                cleanup: false
            })
        );
        assert_eq!(
            parse("servers import /tmp/upload server.met"),
            Ok(Command::LoadServers {
                target: "/tmp/upload server.met".into(),
                cleanup: true
            })
        );
        assert!(parse("servers load").is_err());
        assert_eq!(
            parse("servers 10"),
            Ok(Command::Servers { limit: Some(10) })
        );
        assert_eq!(
            parse("sharedpriority 4152056EB61A3333D54AEB51BC442B8D 2"),
            Ok(Command::SharedPriority {
                hash: "4152056EB61A3333D54AEB51BC442B8D".into(),
                priority: 2
            })
        );
    }

    #[test]
    fn simple_commands() {
        assert_eq!(parse("status"), Ok(Command::Status));
        assert_eq!(parse("exit"), Ok(Command::Exit));
        assert_eq!(parse("quit"), Ok(Command::Exit));
        assert_eq!(parse("help"), Ok(Command::Help));
        assert_eq!(parse(""), Ok(Command::Empty));
        assert_eq!(parse("   "), Ok(Command::Empty));
        let help = help_text();
        for command in [
            "memory",
            "callback <client-id-u32|hex>",
            "threads",
            "searchkey <key-hex>|notes <key-hex>|download <n>",
            "bt [list|add",
        ] {
            assert!(help.contains(command), "help missing {command:?}");
        }
    }

    #[test]
    fn ed2k_link_is_sent_alone() {
        let link = "ed2k://|file|test.txt|100|0123456789ABCDEF0123456789ABCDEF|/";
        assert_eq!(
            parse(link),
            Ok(Command::AddLink {
                link: link.to_string()
            })
        );
    }

    #[test]
    fn kad_and_bittorrent_commands() {
        assert_eq!(parse("kad"), Ok(Command::Kad(KadAction::Status)));
        assert_eq!(
            parse("kad bootstrap 1.2.3.4:4672"),
            Ok(Command::Kad(KadAction::Bootstrap("1.2.3.4:4672".into())))
        );
        assert_eq!(
            parse("kad getpeers 0123456789abcdef0123456789abcdef"),
            Ok(Command::Kad(KadAction::GetPeers(
                "0123456789abcdef0123456789abcdef".into()
            )))
        );
        assert_eq!(parse("kad refresh"), Ok(Command::Kad(KadAction::Refresh)));
        assert_eq!(parse("kad firewall"), Ok(Command::Kad(KadAction::Firewall)));
        assert_eq!(
            parse("kad search 0123456789abcdef0123456789abcdef"),
            Ok(Command::Kad(KadAction::Lookup(
                "0123456789abcdef0123456789abcdef".into()
            )))
        );
        assert_eq!(
            parse("kad searchkey 0123456789abcdef0123456789abcdef"),
            Ok(Command::Kad(KadAction::SearchKeyword(
                "0123456789abcdef0123456789abcdef".into()
            )))
        );
        assert_eq!(
            parse("kad notes 0123456789abcdef0123456789abcdef"),
            Ok(Command::Kad(KadAction::Notes(
                "0123456789abcdef0123456789abcdef".into()
            )))
        );
        assert_eq!(
            parse("kad download 3"),
            Ok(Command::Kad(KadAction::Download(3)))
        );
        assert_eq!(parse("bt"), Ok(Command::BitTorrent(BtAction::List)));
        assert_eq!(
            parse("ipfilter"),
            Ok(Command::IpFilter(IpFilterAction::Status))
        );
        assert_eq!(
            parse("ipfilter reload"),
            Ok(Command::IpFilter(IpFilterAction::Reload))
        );
        assert_eq!(
            parse("bittorrent add magnet:?xt=urn:btih:abc"),
            Ok(Command::BitTorrent(BtAction::Add(
                "magnet:?xt=urn:btih:abc".into()
            )))
        );
        assert_eq!(
            parse("bt remove 3 /delete"),
            Ok(Command::BitTorrent(BtAction::Remove {
                id: 3,
                delete_files: true
            }))
        );
        assert_eq!(parse("bt dht"), Ok(Command::BitTorrent(BtAction::Dht)));
        assert_eq!(
            parse("bt trackers 2"),
            Ok(Command::BitTorrent(BtAction::Trackers(2)))
        );
        assert_eq!(
            parse("bt probe 2"),
            Ok(Command::BitTorrent(BtAction::Probe(2)))
        );
        assert!(parse("kad wat").is_err());
        assert!(parse("bt pause").is_err());
        assert!(parse("bt probe").is_err());
    }

    #[test]
    fn torrent_hybrid_and_attachment_commands() {
        let link = "ed2k://|file|a|1|0123456789ABCDEF0123456789ABCDEF|/";
        assert_eq!(
            parse("torrent /tmp/a.torrent"),
            Ok(Command::BitTorrent(BtAction::Add("/tmp/a.torrent".into())))
        );
        assert_eq!(
            parse(&format!("attach 2 {link}")),
            Ok(Command::Attach {
                index: 2,
                link: link.to_string()
            })
        );
        assert_eq!(parse("detachelink 2"), Ok(Command::DetachLink { index: 2 }));
        assert_eq!(
            parse("sted /all"),
            Ok(Command::StopHybrid {
                index: None,
                all: true,
                bt: false
            })
        );
        assert_eq!(
            parse("resued 3"),
            Ok(Command::ResumeHybrid {
                index: Some(3),
                all: false,
                bt: false
            })
        );
        assert_eq!(
            parse("stbt 1"),
            Ok(Command::StopHybrid {
                index: Some(1),
                all: false,
                bt: true
            })
        );
        assert_eq!(
            parse("resubt /all"),
            Ok(Command::ResumeHybrid {
                index: None,
                all: true,
                bt: true
            })
        );
        assert_eq!(
            parse("match-torrent 4"),
            Ok(Command::MatchTorrent(MatchRequest::Torrent {
                torrent_id: 4,
                query: None,
            }))
        );
        assert_eq!(
            parse("match-torrent 4 alternative query"),
            Ok(Command::MatchTorrent(MatchRequest::Torrent {
                torrent_id: 4,
                query: Some("alternative query".into()),
            }))
        );
        assert_eq!(
            parse("match-torrent ed2k 2 --torrent /tmp/a.torrent"),
            Ok(Command::MatchTorrent(MatchRequest::Result {
                engine: MatchEngine::Ed2k,
                index: 2,
                torrent_file: Some("/tmp/a.torrent".into()),
            }))
        );
        assert_eq!(
            parse("match-torrent kad 1"),
            Ok(Command::MatchTorrent(MatchRequest::Result {
                engine: MatchEngine::Kad,
                index: 1,
                torrent_file: None,
            }))
        );
        assert_eq!(
            parse("match-attach 3"),
            Ok(Command::MatchAttach {
                torrent_id: None,
                index: 3,
            })
        );
        assert_eq!(
            parse("match-attach 4 3"),
            Ok(Command::MatchAttach {
                torrent_id: Some(4),
                index: 3,
            })
        );
    }

    #[test]
    fn credentials_and_config() {
        assert_eq!(
            parse("setpass my password"),
            Ok(Command::SetPass {
                password: "my password".to_string()
            })
        );
        assert_eq!(
            parse("setconfig WebInterfacePort 4711"),
            Ok(Command::SetConfig {
                key: "WebInterfacePort".to_string(),
                value: "4711".to_string()
            })
        );
    }

    #[test]
    fn search_and_download() {
        assert_eq!(
            parse("search ubuntu iso"),
            Ok(Command::Search {
                query: "ubuntu iso".to_string()
            })
        );
        assert_eq!(parse("download 3"), Ok(Command::Download { index: 3 }));
        assert_eq!(
            parse("sources 2 /D"),
            Ok(Command::Sources {
                index: 2,
                only_downloading: true
            })
        );
    }

    #[test]
    fn files_filters() {
        assert_eq!(
            parse("files /started /D"),
            Ok(Command::Files(FilesFilter {
                started_only: true,
                downloading: true,
                ..FilesFilter::default()
            }))
        );
    }

    #[test]
    fn stop_and_resume() {
        assert_eq!(
            parse("stop /all"),
            Ok(Command::Stop {
                index: None,
                all: true
            })
        );
        assert_eq!(
            parse("resume 2"),
            Ok(Command::Resume {
                index: Some(2),
                all: false
            })
        );
    }

    #[test]
    fn display_search() {
        assert_eq!(
            parse("displaysearch 20 size desc"),
            Ok(Command::DisplaySearch {
                limit: Some(20),
                sort: Some(SearchSort::Size),
                descending: true
            })
        );
    }

    #[test]
    fn priority() {
        assert_eq!(
            parse("priority files 3 0"),
            Ok(Command::Priority {
                target: PriorityTarget::Files,
                priority: 3,
                index: 0
            })
        );
    }

    #[test]
    fn unknown_and_errors() {
        assert_eq!(
            parse("nonsense"),
            Ok(Command::Unknown("nonsense".to_string()))
        );
        assert_eq!(
            parse("setpass"),
            Err(ParseError::MissingArgument("password"))
        );
        assert!(matches!(
            parse("download abc"),
            Err(ParseError::InvalidIndex(_))
        ));
    }
}
