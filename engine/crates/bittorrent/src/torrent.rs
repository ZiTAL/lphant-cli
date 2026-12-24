//! `.torrent` metadata parsing.

use std::fmt;

use crate::bencode::{self, BencodeError, Value};
use crate::sha1::sha1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentFile {
    pub path: String,
    pub length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentInfo {
    pub announce: Option<String>,
    /// All announced trackers (`announce` plus `announce-list`, deduplicated).
    pub trackers: Vec<String>,
    pub info_hash: [u8; 20],
    pub name: String,
    pub piece_length: u64,
    /// 20-byte SHA-1 hash per piece.
    pub pieces: Vec<[u8; 20]>,
    pub total_length: u64,
    pub files: Vec<TorrentFile>,
    pub single_file: bool,
}

#[derive(Debug)]
pub enum TorrentError {
    Bencode(BencodeError),
    Missing(&'static str),
    Invalid(&'static str),
}

impl fmt::Display for TorrentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bencode(error) => write!(f, "{error}"),
            Self::Missing(field) => write!(f, "missing torrent field: {field}"),
            Self::Invalid(field) => write!(f, "invalid torrent field: {field}"),
        }
    }
}

impl std::error::Error for TorrentError {}

impl From<BencodeError> for TorrentError {
    fn from(error: BencodeError) -> Self {
        Self::Bencode(error)
    }
}

impl TorrentInfo {
    pub fn parse(bytes: &[u8]) -> Result<Self, TorrentError> {
        let value = bencode::decode(bytes)?;
        let root = value
            .as_dict()
            .ok_or(TorrentError::Invalid("root is not a dictionary"))?;

        let announce = root
            .get("announce")
            .and_then(Value::as_str)
            .map(str::to_string);
        let mut trackers = Vec::new();
        if let Some(url) = &announce {
            let url = url.trim();
            if !url.is_empty() {
                trackers.push(url.to_string());
            }
        }
        if let Some(tiers) = root.get("announce-list").and_then(Value::as_list) {
            for tier in tiers {
                if let Some(urls) = tier.as_list() {
                    for url in urls {
                        if let Some(url) = url.as_str() {
                            let url = url.trim();
                            if !url.is_empty() && !trackers.iter().any(|known| known == url) {
                                trackers.push(url.to_string());
                            }
                        }
                    }
                }
            }
        }

        let info = root
            .get("info")
            .and_then(Value::as_dict)
            .ok_or(TorrentError::Missing("info"))?;

        let name = info
            .get("name")
            .and_then(Value::as_str)
            .ok_or(TorrentError::Missing("info.name"))?
            .to_string();

        let piece_length = info
            .get("piece length")
            .and_then(Value::as_int)
            .ok_or(TorrentError::Missing("info.piece length"))?;
        if piece_length <= 0 {
            return Err(TorrentError::Invalid("info.piece length"));
        }

        let pieces_bytes = info
            .get("pieces")
            .and_then(Value::as_bytes)
            .ok_or(TorrentError::Missing("info.pieces"))?;
        if pieces_bytes.len() % 20 != 0 {
            return Err(TorrentError::Invalid("info.pieces length"));
        }
        let pieces = pieces_bytes
            .as_chunks::<20>()
            .0
            .iter()
            .map(|chunk| {
                let mut hash = [0u8; 20];
                hash.copy_from_slice(chunk);
                hash
            })
            .collect();

        let mut single_file = false;
        let (total_length, files) = if let Some(length) = info.get("length").and_then(Value::as_int)
        {
            single_file = true;
            if length < 0 {
                return Err(TorrentError::Invalid("info.length"));
            }
            (
                length as u64,
                vec![TorrentFile {
                    path: name.clone(),
                    length: length as u64,
                }],
            )
        } else if let Some(list) = info.get("files").and_then(Value::as_list) {
            let mut files = Vec::new();
            let mut total = 0u64;
            for item in list {
                let file = item
                    .as_dict()
                    .ok_or(TorrentError::Invalid("info.files entry"))?;
                let length = file
                    .get("length")
                    .and_then(Value::as_int)
                    .ok_or(TorrentError::Missing("info.files.length"))?;
                if length < 0 {
                    return Err(TorrentError::Invalid("info.files.length"));
                }
                let path_parts = file
                    .get("path")
                    .and_then(Value::as_list)
                    .ok_or(TorrentError::Missing("info.files.path"))?;
                let path = path_parts
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("/");
                if path.is_empty() {
                    return Err(TorrentError::Invalid("info.files.path"));
                }
                files.push(TorrentFile {
                    path,
                    length: length as u64,
                });
                total = total
                    .checked_add(length as u64)
                    .ok_or(TorrentError::Invalid("info.files.length overflow"))?;
            }
            (total, files)
        } else {
            return Err(TorrentError::Missing("info.length or info.files"));
        };

        let info_bytes = extract_info_bytes(bytes)?;
        Ok(Self {
            announce,
            trackers,
            info_hash: sha1(info_bytes),
            name,
            piece_length: piece_length as u64,
            pieces,
            total_length,
            files,
            single_file,
        })
    }
}

/// Returns the exact bencoded `info` dictionary bytes from a `.torrent`.
fn extract_info_bytes(bytes: &[u8]) -> Result<&[u8], TorrentError> {
    if bytes.first() != Some(&b'd') {
        return Err(TorrentError::Invalid("root is not a dictionary"));
    }
    let mut pos = 1usize;
    loop {
        match bytes.get(pos) {
            Some(b'e') => break,
            Some(_) => {}
            None => return Err(TorrentError::Invalid("unterminated torrent dictionary")),
        }
        let key = read_bencode_bytes(bytes, &mut pos)?;
        if key == b"info" {
            let start = pos;
            skip_bencode_value(bytes, &mut pos)?;
            return Ok(&bytes[start..pos]);
        }
        skip_bencode_value(bytes, &mut pos)?;
    }
    Err(TorrentError::Missing("info"))
}

fn read_bencode_bytes<'a>(bytes: &'a [u8], pos: &mut usize) -> Result<&'a [u8], TorrentError> {
    let start = *pos;
    let mut colon = None;
    let mut cursor = start;
    while let Some(&byte) = bytes.get(cursor) {
        if byte == b':' {
            colon = Some(cursor);
            break;
        }
        if !byte.is_ascii_digit() {
            return Err(TorrentError::Invalid("bencode string length"));
        }
        cursor += 1;
    }
    let colon = colon.ok_or(TorrentError::Invalid("bencode string length"))?;
    let len: usize = std::str::from_utf8(&bytes[start..colon])
        .ok()
        .and_then(|text| text.parse().ok())
        .ok_or(TorrentError::Invalid("bencode string length"))?;
    let data_start = colon + 1;
    let data_end = data_start
        .checked_add(len)
        .ok_or(TorrentError::Invalid("bencode string length"))?;
    if data_end > bytes.len() {
        return Err(TorrentError::Invalid("truncated bencode string"));
    }
    *pos = data_end;
    Ok(&bytes[data_start..data_end])
}

fn skip_bencode_value(bytes: &[u8], pos: &mut usize) -> Result<(), TorrentError> {
    match bytes.get(*pos).copied() {
        Some(b'i') => {
            let end = bytes
                .get(*pos..)
                .and_then(|rest| rest.iter().position(|&byte| byte == b'e'))
                .ok_or(TorrentError::Invalid("unterminated bencode integer"))?;
            *pos += end + 1;
            Ok(())
        }
        Some(b'l') | Some(b'd') => {
            let is_dict = bytes[*pos] == b'd';
            *pos += 1;
            loop {
                match bytes.get(*pos) {
                    Some(b'e') => {
                        *pos += 1;
                        return Ok(());
                    }
                    Some(_) => {
                        if is_dict {
                            read_bencode_bytes(bytes, pos)?;
                        }
                        skip_bencode_value(bytes, pos)?;
                    }
                    None => return Err(TorrentError::Invalid("unterminated bencode container")),
                }
            }
        }
        Some(byte) if byte.is_ascii_digit() => {
            read_bencode_bytes(bytes, pos)?;
            Ok(())
        }
        _ => Err(TorrentError::Invalid("unexpected bencode value")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bencode::Value;
    use std::collections::BTreeMap;

    #[test]
    fn parses_single_file_torrent() {
        let mut info = BTreeMap::new();
        info.insert("name".into(), Value::text("file.bin"));
        info.insert("piece length".into(), Value::int(16_384));
        info.insert("length".into(), Value::int(1000));
        info.insert("pieces".into(), Value::bytes(vec![0xAB; 40]));

        let mut root = BTreeMap::new();
        root.insert("announce".into(), Value::text("http://tracker"));
        root.insert("info".into(), Value::dict(info));

        let torrent = TorrentInfo::parse(&bencode::encode(&Value::dict(root))).unwrap();
        assert_eq!(torrent.announce.as_deref(), Some("http://tracker"));
        assert_eq!(torrent.name, "file.bin");
        assert_eq!(torrent.piece_length, 16_384);
        assert_eq!(torrent.pieces.len(), 2);
        assert_eq!(torrent.pieces[0], [0xAB; 20]);
        assert_eq!(torrent.total_length, 1000);
        assert_eq!(
            torrent.files,
            vec![TorrentFile {
                path: "file.bin".into(),
                length: 1000
            }]
        );
    }

    #[test]
    fn parses_multi_file_torrent() {
        let mut first = BTreeMap::new();
        first.insert("length".into(), Value::int(10));
        first.insert(
            "path".into(),
            Value::list(vec![Value::text("a"), Value::text("b.txt")]),
        );

        let mut second = BTreeMap::new();
        second.insert("length".into(), Value::int(20));
        second.insert("path".into(), Value::list(vec![Value::text("c.txt")]));

        let mut info = BTreeMap::new();
        info.insert("name".into(), Value::text("bundle"));
        info.insert("piece length".into(), Value::int(16_384));
        info.insert("pieces".into(), Value::bytes(vec![0u8; 20]));
        info.insert(
            "files".into(),
            Value::list(vec![Value::dict(first), Value::dict(second)]),
        );

        let mut root = BTreeMap::new();
        root.insert("info".into(), Value::dict(info));

        let torrent = TorrentInfo::parse(&bencode::encode(&Value::dict(root))).unwrap();
        assert_eq!(torrent.total_length, 30);
        assert_eq!(torrent.files.len(), 2);
        assert_eq!(torrent.files[0].path, "a/b.txt");
        assert_eq!(torrent.files[1].path, "c.txt");
    }

    #[test]
    fn rejects_bad_pieces() {
        let mut info = BTreeMap::new();
        info.insert("name".into(), Value::text("x"));
        info.insert("piece length".into(), Value::int(1));
        info.insert("length".into(), Value::int(1));
        info.insert("pieces".into(), Value::bytes(vec![0u8; 19]));

        let mut root = BTreeMap::new();
        root.insert("info".into(), Value::dict(info));

        assert!(matches!(
            TorrentInfo::parse(&bencode::encode(&Value::dict(root))),
            Err(TorrentError::Invalid("info.pieces length"))
        ));
    }

    #[test]
    fn rejects_total_length_overflow() {
        let make_file = |path: &str| {
            let mut f = BTreeMap::new();
            f.insert("length".into(), Value::int(i64::MAX));
            f.insert("path".into(), Value::list(vec![Value::text(path)]));
            Value::dict(f)
        };
        let mut info = BTreeMap::new();
        info.insert("name".into(), Value::text("bundle"));
        info.insert("piece length".into(), Value::int(16_384));
        info.insert("pieces".into(), Value::bytes(vec![0u8; 20]));
        info.insert(
            "files".into(),
            Value::list(vec![make_file("a"), make_file("b"), make_file("c")]),
        );
        let mut root = BTreeMap::new();
        root.insert("info".into(), Value::dict(info));
        assert!(matches!(
            TorrentInfo::parse(&bencode::encode(&Value::dict(root))),
            Err(TorrentError::Invalid("info.files.length overflow"))
        ));
    }
}
