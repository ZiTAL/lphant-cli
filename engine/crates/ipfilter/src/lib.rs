//! IP filter / peer blocklist support.
//!
//! Parses eMule `ipfilter.dat`-style ranges (IPv4 and IPv6), P2P plaintext
//! (`description:start-end`) lines and CIDR lines, optionally gzip-compressed.
//! Overlapping rules are resolved with "later entry wins" semantics so a
//! `ipfilter_static.dat` entry can exempt or override an earlier range.

use std::collections::BTreeSet;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::{Arc, RwLock};

/// eMule's default maximum filter access level: entries with a level lower
/// than this are blocked (range `0..127`).
pub const DEFAULT_FILTER_LEVEL: u8 = 127;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IpFilterStats {
    pub files: usize,
    pub entries: usize,
    pub blocked_ranges_v4: usize,
    pub blocked_ranges_v6: usize,
    pub invalid_lines: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RawRange {
    start: u128,
    end: u128,
    level: u8,
    order: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    V4,
    V6,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedRange {
    family: Family,
    start: u128,
    end: u128,
    level: u8,
}

/// A loaded IP filter snapshot. Membership checks are binary searches over
/// sorted, disjoint ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpFilter {
    ranges_v4: Vec<(u32, u32)>,
    ranges_v6: Vec<(u128, u128)>,
    stats: IpFilterStats,
}

impl Default for IpFilter {
    fn default() -> Self {
        Self::empty()
    }
}

impl IpFilter {
    pub fn empty() -> Self {
        Self {
            ranges_v4: Vec::new(),
            ranges_v6: Vec::new(),
            stats: IpFilterStats::default(),
        }
    }

    pub fn stats(&self) -> &IpFilterStats {
        &self.stats
    }

    pub fn is_empty(&self) -> bool {
        self.ranges_v4.is_empty() && self.ranges_v6.is_empty()
    }

    /// Loads the given paths in order (later paths override earlier ones).
    /// Missing files are ignored; other I/O or decompression errors fail.
    pub fn from_paths<P: AsRef<Path>>(paths: &[P], filter_level: u8) -> Result<Self, String> {
        let mut raw_v4 = Vec::new();
        let mut raw_v6 = Vec::new();
        let mut stats = IpFilterStats::default();
        let mut order = 0usize;
        for path in paths {
            let path = path.as_ref();
            if !path.exists() {
                continue;
            }
            let bytes =
                std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
            let text = decode_file(&bytes)
                .map_err(|error| format!("decode {}: {error}", path.display()))?;
            stats.files += 1;
            parse_text_into(&text, &mut raw_v4, &mut raw_v6, &mut stats, &mut order);
        }
        Ok(Self::from_raw(raw_v4, raw_v6, filter_level, stats))
    }

    /// Parses one text block (used by tests and callers that download a list
    /// into memory before replacing the active filter).
    pub fn from_text(text: &str, filter_level: u8) -> Self {
        let mut raw_v4 = Vec::new();
        let mut raw_v6 = Vec::new();
        let mut stats = IpFilterStats {
            files: 1,
            ..IpFilterStats::default()
        };
        let mut order = 0usize;
        parse_text_into(text, &mut raw_v4, &mut raw_v6, &mut stats, &mut order);
        Self::from_raw(raw_v4, raw_v6, filter_level, stats)
    }

    fn from_raw(
        raw_v4: Vec<RawRange>,
        raw_v6: Vec<RawRange>,
        filter_level: u8,
        mut stats: IpFilterStats,
    ) -> Self {
        stats.entries = raw_v4.len() + raw_v6.len();
        let ranges_v4: Vec<(u32, u32)> = resolve_ranges(raw_v4, filter_level)
            .into_iter()
            .map(|(start, end)| (start as u32, end as u32))
            .collect();
        let ranges_v6 = resolve_ranges(raw_v6, filter_level);
        stats.blocked_ranges_v4 = ranges_v4.len();
        stats.blocked_ranges_v6 = ranges_v6.len();
        Self {
            ranges_v4,
            ranges_v6,
            stats,
        }
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match ip {
            IpAddr::V4(ip) => {
                let value = u32::from(ip);
                in_ranges(&self.ranges_v4, value)
            }
            IpAddr::V6(ip) => in_ranges(&self.ranges_v6, u128::from(ip)),
        }
    }

    pub fn contains_v4(&self, ip: Ipv4Addr) -> bool {
        in_ranges(&self.ranges_v4, u32::from(ip))
    }
}

fn in_ranges<T: Ord + Copy>(ranges: &[(T, T)], value: T) -> bool {
    let index = ranges.partition_point(|(start, _)| *start <= value);
    index > 0 && value <= ranges[index - 1].1
}

fn decode_file(bytes: &[u8]) -> Result<String, String> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = flate2::read::GzDecoder::new(bytes);
        let mut decoded = String::new();
        decoder
            .read_to_string(&mut decoded)
            .map_err(|error| error.to_string())?;
        Ok(decoded)
    } else {
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }
}

fn parse_text_into(
    text: &str,
    raw_v4: &mut Vec<RawRange>,
    raw_v6: &mut Vec<RawRange>,
    stats: &mut IpFilterStats,
    order: &mut usize,
) {
    for line in text.lines() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        match parse_line(trimmed) {
            Some(parsed) => {
                let raw = RawRange {
                    start: parsed.start,
                    end: parsed.end,
                    level: parsed.level,
                    order: *order,
                };
                *order += 1;
                match parsed.family {
                    Family::V4 => raw_v4.push(raw),
                    Family::V6 => raw_v6.push(raw),
                }
            }
            None => stats.invalid_lines += 1,
        }
    }
}

fn parse_line(line: &str) -> Option<ParsedRange> {
    parse_cidr_line(line)
        .or_else(|| parse_range_line(line))
        .or_else(|| parse_p2p_line(line))
}

fn parse_ip(text: &str) -> Option<IpAddr> {
    if let Ok(address) = text.parse::<IpAddr>() {
        return Some(address);
    }
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut octets = [0u8; 4];
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        octets[index] = part.parse::<u16>().ok().filter(|value| *value <= 255)? as u8;
    }
    Some(IpAddr::V4(Ipv4Addr::from(octets)))
}

fn parse_cidr_line(line: &str) -> Option<ParsedRange> {
    // CIDR: `address/prefix` optionally followed by `,level,description`.
    let first_token = line
        .split(|ch: char| ch == ',' || ch.is_whitespace())
        .next()
        .unwrap_or("");
    if !first_token.contains('/') {
        return None;
    }
    let (addr, prefix) = first_token.split_once('/')?;
    let addr = parse_ip(addr)?;
    let prefix: u8 = prefix.parse().ok()?;
    let level = parse_optional_level(line.split(',').nth(1));
    cidr_range(addr, prefix, level)
}

fn parse_range_line(line: &str) -> Option<ParsedRange> {
    // eMule DAT / range line: `start - end , level , description`.
    let (left, rest) = line.split_once(',').unwrap_or((line, ""));
    let (start, end) = left.trim().split_once('-')?;
    let start = parse_ip(start.trim())?;
    let end = parse_ip(end.trim())?;
    let level = if rest.is_empty() {
        100
    } else {
        let level_text = rest.split(',').next().unwrap_or("").trim();
        if level_text.is_empty() {
            100
        } else {
            level_text.parse::<u8>().ok()?
        }
    };
    range_from_addresses(start, end, level)
}

fn parse_p2p_line(line: &str) -> Option<ParsedRange> {
    // P2P plaintext: `description:start-end`.
    let (_, range) = line.split_once(':')?;
    let (start, end) = range.split_once('-')?;
    let start = parse_ip(start.trim())?;
    let end = parse_ip(end.trim())?;
    range_from_addresses(start, end, 0)
}

fn range_from_addresses(start: IpAddr, end: IpAddr, level: u8) -> Option<ParsedRange> {
    let (family, start, end) = match (start, end) {
        (IpAddr::V4(start), IpAddr::V4(end)) => (
            Family::V4,
            u128::from(u32::from(start)),
            u128::from(u32::from(end)),
        ),
        (IpAddr::V6(start), IpAddr::V6(end)) => (Family::V6, u128::from(start), u128::from(end)),
        _ => return None,
    };
    if start > end {
        return None;
    }
    Some(ParsedRange {
        family,
        start,
        end,
        level,
    })
}

fn parse_optional_level(text: Option<&str>) -> u8 {
    text.and_then(|value| value.trim().parse::<u8>().ok())
        .unwrap_or(100)
}

fn cidr_range(addr: IpAddr, prefix: u8, level: u8) -> Option<ParsedRange> {
    match addr {
        IpAddr::V4(addr) => {
            if prefix > 32 {
                return None;
            }
            let bits = u32::from(addr);
            let mask = if prefix == 0 {
                0
            } else {
                u32::MAX << (32 - u32::from(prefix))
            };
            let start = bits & mask;
            let end = start | !mask;
            Some(ParsedRange {
                family: Family::V4,
                start: u128::from(start),
                end: u128::from(end),
                level,
            })
        }
        IpAddr::V6(addr) => {
            if prefix > 128 {
                return None;
            }
            let bits = u128::from(addr);
            let mask = if prefix == 0 {
                0
            } else {
                u128::MAX << (128 - u32::from(prefix))
            };
            let start = bits & mask;
            let end = start | !mask;
            Some(ParsedRange {
                family: Family::V6,
                start,
                end,
                level,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RangeRule {
    Start(usize),
    End(usize),
}

fn resolve_ranges(raw: Vec<RawRange>, filter_level: u8) -> Vec<(u128, u128)> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut events: Vec<(u128, RangeRule)> = Vec::with_capacity(raw.len() * 2);
    for rule in &raw {
        events.push((rule.start, RangeRule::Start(rule.order)));
        if rule.end < u128::MAX {
            events.push((rule.end + 1, RangeRule::End(rule.order)));
        }
    }
    events.sort_by_key(|(position, _)| *position);

    let levels: std::collections::HashMap<usize, u8> =
        raw.iter().map(|rule| (rule.order, rule.level)).collect();
    let mut active: BTreeSet<usize> = BTreeSet::new();
    let mut blocked: Vec<(u128, u128)> = Vec::new();
    let mut index = 0usize;
    while index < events.len() {
        let position = events[index].0;
        while index < events.len() && events[index].0 == position {
            match events[index].1 {
                RangeRule::Start(order) => {
                    active.insert(order);
                }
                RangeRule::End(order) => {
                    active.remove(&order);
                }
            }
            index += 1;
        }
        let next = events
            .get(index)
            .map(|(position, _)| *position)
            .unwrap_or(u128::MAX);
        if let Some(order) = active.iter().next_back() {
            let level = levels.get(order).copied().unwrap_or(u8::MAX);
            if level < filter_level {
                let end = if index < events.len() {
                    next - 1
                } else {
                    u128::MAX
                };
                if let Some((_, last_end)) = blocked.last_mut() {
                    if *last_end < u128::MAX && *last_end + 1 == position {
                        *last_end = end;
                        continue;
                    }
                }
                blocked.push((position, end));
            }
        }
    }
    blocked
}

/// Thread-safe handle shared by the session, eDonkey service and upload
/// listener so reloads take effect without restarting.
#[derive(Clone, Default)]
pub struct IpFilterHandle {
    inner: Arc<RwLock<IpFilter>>,
}

impl std::fmt::Debug for IpFilterHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IpFilterHandle")
            .field("stats", &self.stats())
            .finish()
    }
}

impl IpFilterHandle {
    pub fn new(filter: IpFilter) -> Self {
        Self {
            inner: Arc::new(RwLock::new(filter)),
        }
    }

    pub fn replace(&self, filter: IpFilter) {
        *self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = filter;
    }

    pub fn snapshot(&self) -> IpFilter {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn stats(&self) -> IpFilterStats {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .stats()
            .clone()
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains(ip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    #[test]
    fn parses_emule_dat_with_levels_and_ipv6() {
        let text = "\
# comment
010.000.000.000 - 010.000.000.255 , 100 , PRIVATE
2001:db8:: - 2001:db8::ff , 100 , V6
192.168.0.0 - 192.168.0.10 , 255 , ALLOW
";
        let filter = IpFilter::from_text(text, DEFAULT_FILTER_LEVEL);
        assert_eq!(filter.stats().entries, 3);
        assert_eq!(filter.stats().invalid_lines, 0);
        assert!(filter.contains("10.0.0.1".parse().unwrap()));
        assert!(!filter.contains("11.0.0.1".parse().unwrap()));
        assert!(filter.contains("2001:db8::5".parse().unwrap()));
        assert!(!filter.contains("192.168.0.1".parse().unwrap()));
    }

    #[test]
    fn parses_p2p_and_cidr_lines() {
        let text = "\
Bad Peer:203.0.113.0-203.0.113.255
198.51.100.0/24
2001:db9::/32
";
        let filter = IpFilter::from_text(text, DEFAULT_FILTER_LEVEL);
        assert!(filter.contains("203.0.113.5".parse().unwrap()));
        assert!(filter.contains("198.51.100.7".parse().unwrap()));
        assert!(filter.contains("2001:db9::1".parse().unwrap()));
        assert!(!filter.contains("198.51.101.1".parse().unwrap()));
    }

    #[test]
    fn later_rules_override_earlier_ranges() {
        let text = "\
10.0.0.0 - 10.0.0.255 , 100 , BLOCK
10.0.0.10 - 10.0.0.20 , 255 , ALLOW
";
        let filter = IpFilter::from_text(text, DEFAULT_FILTER_LEVEL);
        assert!(filter.contains("10.0.0.9".parse().unwrap()));
        assert!(!filter.contains("10.0.0.15".parse().unwrap()));
        assert!(filter.contains("10.0.0.21".parse().unwrap()));
    }

    #[test]
    fn filter_level_threshold_hides_high_levels() {
        let text = "\
10.0.0.0 - 10.0.0.255 , 100 , BLOCK
10.1.0.0 - 10.1.0.255 , 255 , AD
";
        let strict = IpFilter::from_text(text, 100);
        assert!(!strict.contains("10.0.0.1".parse().unwrap()));
        let default = IpFilter::from_text(text, DEFAULT_FILTER_LEVEL);
        assert!(default.contains("10.0.0.1".parse().unwrap()));
        assert!(!default.contains("10.1.0.1".parse().unwrap()));
    }

    #[test]
    fn malformed_lines_are_ignored_and_counted() {
        let text =
            "not an ip line\n10.0.0.0 - 10.0.0.1 , 999 , bad\n10.0.0.0 - 10.0.0.1 , 100 , ok\n";
        let filter = IpFilter::from_text(text, DEFAULT_FILTER_LEVEL);
        assert_eq!(filter.stats().entries, 1);
        assert_eq!(filter.stats().invalid_lines, 2);
        assert!(filter.contains("10.0.0.1".parse().unwrap()));
    }

    #[test]
    fn loads_gzip_file_and_reloads_handle() {
        let dir = std::env::temp_dir().join(format!(
            "lphant-ipfilter-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ipfilter.dat.gz");
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(b"10.0.0.0 - 10.0.0.255 , 100 , test\n")
            .unwrap();
        let compressed = encoder.finish().unwrap();
        std::fs::write(&path, compressed).unwrap();

        let loaded = IpFilter::from_paths(&[path], DEFAULT_FILTER_LEVEL).unwrap();
        assert!(loaded.contains("10.0.0.42".parse().unwrap()));

        let handle = IpFilterHandle::new(IpFilter::empty());
        assert!(!handle.contains("10.0.0.42".parse().unwrap()));
        handle.replace(loaded);
        assert!(handle.contains("10.0.0.42".parse().unwrap()));
        assert_eq!(handle.stats().files, 1);
        std::fs::remove_dir_all(dir).ok();
    }
}
