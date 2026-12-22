//! `.part.met` read/write (eMule and legacy eDonkey formats).
//!
//! Layouts, from Lphant 1.01 `File.cs` (`m_LoadMet`/`m_LoadMetEdonkeyOld`,
//! `m_SaveMet`/`m_SaveMetEdonkeyOld` in `reference/lphant-1.01/.../File.cs`):
//!
//! ```text
//! eMule (0xE0):
//!   magic: u8 = 0xE0
//!   date: u32                      (seconds since the Unix epoch)
//!   file_hash: [u8; 16]
//!   chunk_count: u16
//!   chunk_hashes: [16 bytes] * chunk_count
//!   tag_count: u32
//!   tags: Tag * tag_count
//!
//! eDonkeyOld (0xE0 0x02, "really it is E002", Protocol.cs):
//!   magic: [0xE0, 0x02]
//!   date: u32
//!   file_hash: [u8; 16]
//!   tag_count: u32
//!   tags: Tag * tag_count
//!   hashset: 0x01 + chunk_hashes   (only when there is more than one chunk)
//!   crumbs:  0x01 + crumb_hashes ([u8; 8] each) or a single 0x00
//!
//! eDonkeyNew (0xE1):
//!   magic: u8 = 0xE1
//!   date: u32
//!   file_hash: [u8; 16]
//!   tag_count: u32
//!   tags: Tag * tag_count
//!   hashset: flag:u8 + chunk_hashes (flag is 0x01 when hashes follow, else 0x00)
//! ```
//!
//! The legacy formats carry no chunk count on disk: the number of chunk and
//! crumb hashes is derived from the `Size` tag (`CHash.GetChunksCount` /
//! `GetCrumbsCount` in the C# code), so a legacy file without a usable `Size`
//! tag recovers no trailing hashset. The single-byte `0xE2` magic (the
//! [`PartMet::EDonkeyOld`] enum value) is also accepted on read as an alias of
//! the `0xE0 0x02` header; writing always emits `0xE0 0x02`, like the C#
//! writer.
//!
//! Note: `0xE0 0x02` is always read as eDonkeyOld. An eMule file whose date
//! happens to start with byte `0x02` would therefore be misread; the C#
//! loader has the symmetrical ambiguity and only falls back to the legacy
//! loader on error.

use std::io::{self, Cursor, Read, Write};

use lphant_core::ed2k::{chunk_count, crumb_count};

use crate::protocol::{FileTag, PartMet};
use crate::tags::{read_u16, read_u32, Tag, TagId, TagValue};

pub const PART_MET_MAGIC_EMULE: u8 = 0xE0;
/// On-disk magic of the eDonkeyNew format ([`PartMet::EDonkeyNew`]).
pub const PART_MET_MAGIC_EDONKEY_NEW: u8 = 0xE1;
/// On-disk magic of the eMule large-file format ([`PartMet::EMuleLarge`]).
pub const PART_MET_MAGIC_EMULE_LARGE: u8 = 0xE2;
/// On-disk magic of the eDonkeyOld format: really `E0 02` (see `Protocol.cs`).
pub const PART_MET_MAGIC_EDONKEY_OLD: [u8; 2] = [0xE0, 0x02];

const MAX_CHUNKS: usize = 1_000_000;
const MAX_TAGS: usize = 100_000;

#[derive(Debug, Clone, PartialEq)]
pub struct PartFile {
    /// Modification time as seconds since the Unix epoch.
    pub date: u32,
    pub file_hash: [u8; 16],
    pub chunk_hashes: Vec<[u8; 16]>,
    pub tags: Vec<Tag>,
    /// On-disk format this file was read from / will be written to.
    pub format: PartMet,
    /// Crumb hashes (first 8 bytes of each crumb MD4); only eDonkeyOld
    /// carries them, every other format keeps this empty.
    pub crumb_hashes: Vec<[u8; 8]>,
}

impl PartFile {
    /// Builds an eMule-format `.part.met` (the format written by the 3.51
    /// kernel and by [`crate::Download::to_part_file`]).
    pub fn new(
        date: u32,
        file_hash: [u8; 16],
        chunk_hashes: Vec<[u8; 16]>,
        tags: Vec<Tag>,
    ) -> Self {
        Self {
            date,
            file_hash,
            chunk_hashes,
            tags,
            format: PartMet::EMule,
            crumb_hashes: Vec::new(),
        }
    }

    pub fn read<R: Read>(reader: &mut R) -> io::Result<Self> {
        // The legacy formats need lookahead (magic dispatch and trailing
        // hashset/crumb sections whose lengths depend on the `Size` tag),
        // and a `.part.met` is a whole small file, so buffer it up front.
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        Self::parse(&bytes)
    }

    fn parse(bytes: &[u8]) -> io::Result<Self> {
        let (&first, _) = bytes
            .split_first()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "empty .part.met"))?;

        let (format, header_len) = match first {
            PART_MET_MAGIC_EDONKEY_NEW => (PartMet::EDonkeyNew, 1),
            PART_MET_MAGIC_EMULE_LARGE => (PartMet::EMuleLarge, 1),
            PART_MET_MAGIC_EMULE if bytes.get(1) == Some(&PART_MET_MAGIC_EDONKEY_OLD[1]) => {
                (PartMet::EDonkeyOld, 2)
            }
            PART_MET_MAGIC_EMULE => (PartMet::EMule, 1),
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unsupported part.met magic 0x{other:02x}"),
                ))
            }
        };

        let mut cursor = Cursor::new(&bytes[header_len..]);
        let date = read_u32(&mut cursor)?;
        let mut file_hash = [0u8; 16];
        cursor.read_exact(&mut file_hash)?;

        match format {
            PartMet::EMule | PartMet::EMuleLarge => {
                let count = read_u16(&mut cursor)? as usize;
                if count > MAX_CHUNKS {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("unreasonable chunk count {count}"),
                    ));
                }
                let chunk_hashes = read_hashes(&mut cursor, count)?;
                let tags = read_tags(&mut cursor)?;
                Ok(Self {
                    date,
                    file_hash,
                    chunk_hashes,
                    tags,
                    format,
                    crumb_hashes: Vec::new(),
                })
            }
            PartMet::EDonkeyOld | PartMet::EDonkeyNew => {
                let tags = read_tags(&mut cursor)?;
                let size = tags.iter().find_map(|tag| {
                    if tag.id == TagId::Id(FileTag::Size as u8) {
                        match tag.value {
                            TagValue::Uint32(size) => Some(size),
                            _ => None,
                        }
                    } else {
                        None
                    }
                });
                let rest = &cursor.get_ref()[cursor.position() as usize..];
                let (chunk_hashes, crumb_hashes) = match format {
                    PartMet::EDonkeyOld => parse_old_trailing(rest, size)?,
                    _ => parse_new_trailing(rest, size)?,
                };
                Ok(Self {
                    date,
                    file_hash,
                    chunk_hashes,
                    tags,
                    format,
                    crumb_hashes,
                })
            }
        }
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        self.validate_for_format()?;
        match self.format {
            PartMet::EMule | PartMet::EMuleLarge => {
                let magic = if self.format == PartMet::EMuleLarge {
                    PART_MET_MAGIC_EMULE_LARGE
                } else {
                    PART_MET_MAGIC_EMULE
                };
                writer.write_all(&[magic])?;
                writer.write_all(&self.date.to_le_bytes())?;
                writer.write_all(&self.file_hash)?;
                writer.write_all(&(self.chunk_hashes.len() as u16).to_le_bytes())?;
                for hash in &self.chunk_hashes {
                    writer.write_all(hash)?;
                }
                write_tags(writer, &self.tags)
            }
            PartMet::EDonkeyOld => {
                writer.write_all(&PART_MET_MAGIC_EDONKEY_OLD)?;
                writer.write_all(&self.date.to_le_bytes())?;
                writer.write_all(&self.file_hash)?;
                write_tags(writer, &self.tags)?;
                // Mirror `m_SaveMetEdonkeyOld`: the hashset section is only
                // written when there is more than one chunk (a single chunk
                // hashes to the file hash itself).
                if self.chunk_hashes.len() > 1 {
                    writer.write_all(&[0x01])?;
                    for hash in &self.chunk_hashes {
                        writer.write_all(hash)?;
                    }
                }
                if self.crumb_hashes.is_empty() {
                    writer.write_all(&[0x00])?;
                } else {
                    writer.write_all(&[0x01])?;
                    for crumb in &self.crumb_hashes {
                        writer.write_all(crumb)?;
                    }
                }
                Ok(())
            }
            PartMet::EDonkeyNew => {
                writer.write_all(&[PART_MET_MAGIC_EDONKEY_NEW])?;
                writer.write_all(&self.date.to_le_bytes())?;
                writer.write_all(&self.file_hash)?;
                write_tags(writer, &self.tags)?;
                if self.chunk_hashes.is_empty() {
                    writer.write_all(&[0x00])?;
                } else {
                    writer.write_all(&[0x01])?;
                    for hash in &self.chunk_hashes {
                        writer.write_all(hash)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// Rejects files whose trailing sections could not be recovered by a
    /// reader deriving their lengths from the `Size` tag, instead of
    /// silently writing a `.part.met` that loses data on the next read.
    fn validate_for_format(&self) -> io::Result<()> {
        let expected_chunks = self.file_size_u64().map(|size| chunk_count(size) as usize);
        let expected_crumbs = self.file_size_u64().map(|size| crumb_count(size) as usize);

        let check_count = |name: &str, expected: Option<usize>, got: usize| -> io::Result<()> {
            match expected {
                Some(expected) if expected != got => Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{name}: {got} hashes for a file with {expected}"),
                )),
                _ => Ok(()),
            }
        };
        let rejects_crumbs = || {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "crumb hashes are only supported by the eDonkeyOld format",
            ))
        };

        match self.format {
            PartMet::EMule | PartMet::EMuleLarge => {
                if !self.crumb_hashes.is_empty() {
                    return rejects_crumbs();
                }
                if self.chunk_hashes.len() > u16::MAX as usize {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "chunk count {} does not fit in the eMule u16 field",
                            self.chunk_hashes.len()
                        ),
                    ));
                }
                Ok(())
            }
            PartMet::EDonkeyOld => {
                if self.chunk_hashes.len() > 1 {
                    check_count("chunk hashset", expected_chunks, self.chunk_hashes.len())?;
                } else if self.chunk_hashes.len() == 1 {
                    // A lone hash is omitted on disk; only correct when the
                    // file really has a single chunk.
                    check_count("chunk hashset", expected_chunks, 1)?;
                }
                if !self.crumb_hashes.is_empty() {
                    check_count("crumb hashset", expected_crumbs, self.crumb_hashes.len())?;
                }
                Ok(())
            }
            PartMet::EDonkeyNew => {
                if !self.crumb_hashes.is_empty() {
                    return rejects_crumbs();
                }
                if !self.chunk_hashes.is_empty() {
                    check_count("chunk hashset", expected_chunks, self.chunk_hashes.len())?;
                }
                Ok(())
            }
        }
    }

    pub fn chunk_count(&self) -> usize {
        self.chunk_hashes.len()
    }

    pub fn tag(&self, id: FileTag) -> Option<&Tag> {
        self.tags.iter().find(|tag| tag.id == TagId::Id(id as u8))
    }

    pub fn tag_value(&self, id: FileTag) -> Option<&TagValue> {
        self.tag(id).map(|tag| &tag.value)
    }

    pub fn file_name(&self) -> Option<&str> {
        match self.tag_value(FileTag::Name)? {
            TagValue::String(name) => Some(name),
            _ => None,
        }
    }

    pub fn file_size(&self) -> Option<u32> {
        match self.tag_value(FileTag::Size)? {
            TagValue::Uint32(size) => Some(*size),
            _ => None,
        }
    }

    /// Full file size, accepting both legacy 32-bit and LFS 64-bit Size tags.
    pub fn file_size_u64(&self) -> Option<u64> {
        match self.tag_value(FileTag::Size)? {
            TagValue::Uint32(size) => Some(u64::from(*size)),
            TagValue::Uint64(size) => Some(*size),
            _ => None,
        }
    }

    pub fn transferred(&self) -> Option<u32> {
        match self.tag_value(FileTag::Transfered)? {
            TagValue::Uint32(value) => Some(*value),
            TagValue::Uint64(value) => Some(*value as u32),
            _ => None,
        }
    }
}

fn read_hashes<R: Read>(reader: &mut R, count: usize) -> io::Result<Vec<[u8; 16]>> {
    let mut hashes = Vec::with_capacity(count);
    for _ in 0..count {
        let mut hash = [0u8; 16];
        reader.read_exact(&mut hash)?;
        hashes.push(hash);
    }
    Ok(hashes)
}

fn read_tags<R: Read>(reader: &mut R) -> io::Result<Vec<Tag>> {
    let tag_count = read_u32(reader)? as usize;
    if tag_count > MAX_TAGS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unreasonable tag count {tag_count}"),
        ));
    }
    let mut tags = Vec::with_capacity(tag_count);
    for _ in 0..tag_count {
        tags.push(Tag::read(reader)?);
    }
    Ok(tags)
}

fn write_tags<W: Write>(writer: &mut W, tags: &[Tag]) -> io::Result<()> {
    writer.write_all(&(tags.len() as u32).to_le_bytes())?;
    for tag in tags {
        tag.write(writer)?;
    }
    Ok(())
}

fn hashes_from(bytes: &[u8]) -> Vec<[u8; 16]> {
    bytes.as_chunks::<16>().0.to_vec()
}

fn crumbs_from(bytes: &[u8]) -> Vec<[u8; 8]> {
    bytes.as_chunks::<8>().0.to_vec()
}

fn truncated(section: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::UnexpectedEof,
        format!("truncated {section} in legacy .part.met"),
    )
}

/// Parses the crumb section of an eDonkeyOld trailing area: a flag byte
/// (`0x01` = crumbs follow, anything else = none) plus 8 bytes per crumb.
fn parse_crumb_section(section: &[u8], expected_crumbs: Option<usize>) -> io::Result<Vec<[u8; 8]>> {
    if section.first() != Some(&0x01) {
        return Ok(Vec::new());
    }
    let body = &section[1..];
    let count = expected_crumbs.unwrap_or(body.len() / 8);
    if body.len() < count * 8 {
        return Err(truncated("crumb hashset"));
    }
    Ok(crumbs_from(&body[..count * 8]))
}

/// Parses the trailing area of an eDonkeyOld file (see the module docs).
type TrailingHashes = (Vec<[u8; 16]>, Vec<[u8; 8]>);

fn parse_old_trailing(rest: &[u8], size: Option<u32>) -> io::Result<TrailingHashes> {
    if rest.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let expected_chunks = size.map(|size| chunk_count(u64::from(size)) as usize);
    let expected_crumbs = size.map(|size| crumb_count(u64::from(size)) as usize);

    match expected_chunks {
        Some(count) if count > 1 => {
            if rest[0] != 0x01 {
                // No hashset section (unknown hashset): the byte is the
                // crumb flag, and != 0x01 means no crumbs either.
                return Ok((Vec::new(), Vec::new()));
            }
            let after = &rest[1..];
            // A writer with an unknown hashset emits only the crumb flag;
            // when the remaining bytes are exactly the crumbs, prefer that
            // reading over a hashset of the same total length.
            if let Some(crumbs) = expected_crumbs {
                let hashes_len = count * 16;
                let crumbs_len = crumbs * 8;
                if after.len() == crumbs_len
                    && after.len() != hashes_len
                    && after.len() != hashes_len + 1
                    && after.len() != hashes_len + 1 + crumbs_len
                {
                    return Ok((Vec::new(), crumbs_from(after)));
                }
            }
            if after.len() < count * 16 {
                return Err(truncated("chunk hashset"));
            }
            let hashes = hashes_from(&after[..count * 16]);
            let crumbs = parse_crumb_section(&after[count * 16..], expected_crumbs)?;
            Ok((hashes, crumbs))
        }
        Some(1) => {
            // Tolerate the C# "new edonkey" trailing area (one discarded
            // flag byte plus the single chunk hash) when it cannot be a
            // crumb section of exactly two crumbs.
            if rest.len() == 17 && rest[0] == 0x01 && expected_crumbs != Some(2) {
                return Ok((hashes_from(&rest[1..]), Vec::new()));
            }
            Ok((Vec::new(), parse_crumb_section(rest, expected_crumbs)?))
        }
        _ => {
            if rest.len() == 17 && rest[0] == 0x01 && expected_crumbs.is_none() {
                return Ok((hashes_from(&rest[1..]), Vec::new()));
            }
            Ok((Vec::new(), parse_crumb_section(rest, expected_crumbs)?))
        }
    }
}

/// Parses the trailing area of an eDonkeyNew file: one flag byte (discarded,
/// as in the C# "new edonkey format" branch) followed by the chunk hashes.
fn parse_new_trailing(rest: &[u8], size: Option<u32>) -> io::Result<TrailingHashes> {
    if rest.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let body = &rest[1..];
    let expected = size.map(|size| chunk_count(u64::from(size)) as usize);
    let count = expected.unwrap_or(body.len() / 16);
    let count = count.min(body.len() / 16);
    Ok((hashes_from(&body[..count * 16]), Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lphant_core::ed2k::PART_SIZE;

    fn sample_tags(name: &str, size: u32) -> Vec<Tag> {
        vec![
            Tag::new(
                TagId::Id(FileTag::Name as u8),
                TagValue::String(name.to_string()),
            ),
            Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(size)),
        ]
    }

    fn sample() -> PartFile {
        let mut tags = sample_tags("test.txt", 10_000_000);
        tags.push(Tag::new(
            TagId::Id(FileTag::Transfered as u8),
            TagValue::Uint32(1_234_567),
        ));
        tags.push(Tag::new(
            TagId::Name("lphantMaxSources".to_string()),
            TagValue::Uint32(50),
        ));
        PartFile::new(
            1_700_000_000,
            [0xAB; 16],
            vec![[0x01; 16], [0x02; 16]],
            tags,
        )
    }

    fn write_and_read(part: &PartFile) -> PartFile {
        let mut bytes = Vec::new();
        part.write(&mut bytes).unwrap();
        PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap()
    }

    /// Builds a legacy `.part.met` body (date + file hash + tags) by hand so
    /// the parsers are exercised against bytes not produced by our writer.
    fn legacy_head(magic: &[u8], size: u32) -> Vec<u8> {
        let mut bytes = magic.to_vec();
        bytes.extend_from_slice(&1_700_000_000u32.to_le_bytes());
        bytes.extend_from_slice(&[0xCD; 16]);
        let tags = sample_tags("old.bin", size);
        bytes.extend_from_slice(&(tags.len() as u32).to_le_bytes());
        for tag in &tags {
            tag.write(&mut bytes).unwrap();
        }
        bytes
    }

    #[test]
    fn round_trip() {
        let original = sample();
        let parsed = write_and_read(&original);
        assert_eq!(parsed, original);
        assert_eq!(parsed.file_name(), Some("test.txt"));
        assert_eq!(parsed.file_size(), Some(10_000_000));
        assert_eq!(parsed.transferred(), Some(1_234_567));
        assert_eq!(parsed.chunk_count(), 2);
        assert_eq!(parsed.format, PartMet::EMule);
    }

    #[test]
    fn header_layout() {
        let part = PartFile::new(0, [0; 16], vec![[1; 16]], Vec::new());
        let mut bytes = Vec::new();
        part.write(&mut bytes).unwrap();

        assert_eq!(bytes[0], 0xE0);
        assert_eq!(&bytes[1..5], &[0, 0, 0, 0]);
        assert_eq!(&bytes[5..21], &[0u8; 16]);
        assert_eq!(&bytes[21..23], &[1, 0]);
        assert_eq!(&bytes[23..39], &[1u8; 16]);
        assert_eq!(&bytes[39..43], &[0, 0, 0, 0]);
        assert_eq!(bytes.len(), 43);
    }

    #[test]
    fn rejects_unknown_magic() {
        let mut bytes = vec![0xFF];
        bytes.resize(64, 0);
        assert!(PartFile::read(&mut std::io::Cursor::new(&bytes)).is_err());
        assert!(PartFile::read(&mut std::io::Cursor::new(&[])).is_err());
    }

    /// `001.part.met` produced by the verified 3.51 kernel after adding
    /// `ed2k://|file|test.txt|100|0123456789ABCDEF0123456789ABCDEF|/`.
    const LPHANT_351_SAMPLE: &[u8] = &[
        0xe0, 0x6e, 0xb3, 0x1a, 0x6b, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23,
        0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x00, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd,
        0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x09, 0x00, 0x00, 0x00, 0x02, 0x01,
        0x00, 0x01, 0x08, 0x00, 0x74, 0x65, 0x73, 0x74, 0x2e, 0x74, 0x78, 0x74, 0x03, 0x01, 0x00,
        0x02, 0x64, 0x00, 0x00, 0x00, 0x03, 0x01, 0x00, 0x13, 0x01, 0x00, 0x00, 0x00, 0x03, 0x01,
        0x00, 0x17, 0x01, 0x00, 0x00, 0x00, 0x03, 0x01, 0x00, 0x14, 0x00, 0x00, 0x00, 0x00, 0x03,
        0x01, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x03, 0x01, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00,
        0x03, 0x02, 0x00, 0x09, 0x30, 0x00, 0x00, 0x00, 0x00, 0x03, 0x02, 0x00, 0x0a, 0x30, 0x64,
        0x00, 0x00, 0x00,
    ];

    #[test]
    fn download_writer_matches_real_lphant_351_bytes() {
        let original = PartFile::read(&mut std::io::Cursor::new(LPHANT_351_SAMPLE)).unwrap();
        let download = crate::download::Download::from_part_file(&original);
        let part = download.to_part_file(original.date, Vec::new());
        let mut bytes = Vec::new();
        part.write(&mut bytes).unwrap();
        assert_eq!(bytes, LPHANT_351_SAMPLE);
    }

    #[test]
    fn parses_real_lphant_351_part_met() {
        let part = PartFile::read(&mut std::io::Cursor::new(LPHANT_351_SAMPLE)).unwrap();
        assert_eq!(part.date, 1_796_911_982);
        assert_eq!(
            part.file_hash,
            [
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
                0xcd, 0xef,
            ]
        );
        assert_eq!(part.file_name(), Some("test.txt"));
        assert_eq!(part.file_size(), Some(100));
        assert_eq!(part.transferred(), Some(0));
        assert_eq!(part.chunk_count(), 1);
        assert_eq!(part.tags.len(), 9);
        assert!(part
            .tags
            .iter()
            .any(|tag| tag.id == TagId::Name("\t0".into()) && tag.value == TagValue::Uint32(0)));
        assert!(part
            .tags
            .iter()
            .any(|tag| tag.id == TagId::Name("\n0".into()) && tag.value == TagValue::Uint32(100)));
    }

    #[test]
    fn real_sample_round_trip() {
        let original = PartFile::read(&mut std::io::Cursor::new(LPHANT_351_SAMPLE)).unwrap();
        let parsed = write_and_read(&original);
        assert_eq!(parsed, original);
    }

    #[test]
    fn edonkey_old_round_trip_with_crumbs() {
        // Two chunks => 40 crumbs; hashset section present, crumbs present.
        let size = (2 * PART_SIZE) as u32;
        let crumbs: Vec<[u8; 8]> = (0..40u8).map(|value| [value; 8]).collect();
        let original = PartFile {
            format: PartMet::EDonkeyOld,
            chunk_hashes: vec![[0x11; 16], [0x22; 16]],
            crumb_hashes: crumbs,
            ..PartFile::new(
                1_700_000_000,
                [0xCD; 16],
                Vec::new(),
                sample_tags("old.bin", size),
            )
        };

        let mut bytes = Vec::new();
        original.write(&mut bytes).unwrap();
        assert_eq!(&bytes[..2], &PART_MET_MAGIC_EDONKEY_OLD);

        let parsed = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(parsed, original);
        assert_eq!(parsed.format, PartMet::EDonkeyOld);
        assert_eq!(parsed.file_size(), Some(size));
    }

    #[test]
    fn edonkey_old_parses_synthetic_bytes() {
        // Hand-built like `m_SaveMetEdonkeyOld` writes: 0xE0 0x02, tags,
        // 0x01 + hashset (2 chunks), 0x01 + crumbs (21 for PART_SIZE + 1).
        let size = (PART_SIZE + 1) as u32;
        let mut bytes = legacy_head(&PART_MET_MAGIC_EDONKEY_OLD, size);
        bytes.push(0x01);
        bytes.extend_from_slice(&[0x11; 16]);
        bytes.extend_from_slice(&[0x22; 16]);
        bytes.push(0x01);
        for value in 0..21u8 {
            bytes.extend_from_slice(&[value; 8]);
        }

        let part = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(part.format, PartMet::EDonkeyOld);
        assert_eq!(part.date, 1_700_000_000);
        assert_eq!(part.file_hash, [0xCD; 16]);
        assert_eq!(part.file_name(), Some("old.bin"));
        assert_eq!(part.file_size(), Some(size));
        assert_eq!(part.chunk_hashes, vec![[0x11; 16], [0x22; 16]]);
        assert_eq!(part.crumb_hashes.len(), 21);
        assert_eq!(part.crumb_hashes[20], [20; 8]);
    }

    #[test]
    fn edonkey_old_without_crumbs_and_single_chunk() {
        // No crumbs: writer emits a lone 0x00 crumb flag after the hashset.
        let size = (2 * PART_SIZE) as u32;
        let mut bytes = legacy_head(&PART_MET_MAGIC_EDONKEY_OLD, size);
        bytes.push(0x01);
        bytes.extend_from_slice(&[0x11; 16]);
        bytes.extend_from_slice(&[0x22; 16]);
        bytes.push(0x00);
        let part = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(part.chunk_hashes, vec![[0x11; 16], [0x22; 16]]);
        assert!(part.crumb_hashes.is_empty());

        // Single chunk: no hashset section at all, crumbs directly.
        let size = 100;
        let mut bytes = legacy_head(&PART_MET_MAGIC_EDONKEY_OLD, size);
        bytes.push(0x01);
        bytes.extend_from_slice(&[0xAB; 8]);
        let part = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert!(part.chunk_hashes.is_empty());
        assert_eq!(part.crumb_hashes, vec![[0xAB; 8]]);

        // Round-trip of that single-chunk shape through our writer.
        let original = PartFile {
            format: PartMet::EDonkeyOld,
            chunk_hashes: Vec::new(),
            crumb_hashes: vec![[0xAB; 8]],
            ..PartFile::new(
                1_700_000_000,
                [0xCD; 16],
                Vec::new(),
                sample_tags("old.bin", size),
            )
        };
        assert_eq!(write_and_read(&original), original);
    }

    #[test]
    fn edonkey_old_rejects_truncated_hashset() {
        let size = (2 * PART_SIZE) as u32;
        // Hashset flag promises two hashes but only one is present.
        let mut truncated = legacy_head(&PART_MET_MAGIC_EDONKEY_OLD, size);
        truncated.push(0x01);
        truncated.extend_from_slice(&[0x11; 16]);
        assert!(PartFile::read(&mut std::io::Cursor::new(&truncated)).is_err());
    }

    #[test]
    fn edonkey_new_round_trip_and_synthetic_bytes() {
        // Three chunks => writer emits 0x01 + hashset, no crumb section.
        let size = (2 * PART_SIZE + 123) as u32;
        let original = PartFile {
            format: PartMet::EDonkeyNew,
            chunk_hashes: vec![[0x11; 16], [0x22; 16], [0x33; 16]],
            crumb_hashes: Vec::new(),
            ..PartFile::new(
                1_700_000_000,
                [0xCD; 16],
                Vec::new(),
                sample_tags("old.bin", size),
            )
        };
        let mut bytes = Vec::new();
        original.write(&mut bytes).unwrap();
        assert_eq!(bytes[0], PART_MET_MAGIC_EDONKEY_NEW);
        assert_eq!(write_and_read(&original), original);

        // Hand-built bytes, with the flag byte carrying no meaning (the C#
        // "new edonkey" reader discards it whatever its value).
        let mut bytes = legacy_head(&[PART_MET_MAGIC_EDONKEY_NEW], size);
        bytes.push(0x2A);
        for value in [0x11u8, 0x22, 0x33] {
            bytes.extend_from_slice(&[value; 16]);
        }
        let part = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(part.format, PartMet::EDonkeyNew);
        assert_eq!(part.chunk_hashes, vec![[0x11; 16], [0x22; 16], [0x33; 16]]);
        assert!(part.crumb_hashes.is_empty());
    }

    #[test]
    fn edonkey_new_without_hashset() {
        let original = PartFile {
            format: PartMet::EDonkeyNew,
            chunk_hashes: Vec::new(),
            crumb_hashes: Vec::new(),
            ..PartFile::new(
                1_700_000_000,
                [0xCD; 16],
                Vec::new(),
                sample_tags("old.bin", 100),
            )
        };
        let mut bytes = Vec::new();
        original.write(&mut bytes).unwrap();
        assert_eq!(bytes[0], PART_MET_MAGIC_EDONKEY_NEW);
        assert_eq!(*bytes.last().unwrap(), 0x00);
        assert_eq!(write_and_read(&original), original);
    }

    #[test]
    fn legacy_writers_reject_unrecoverable_sections() {
        // Three hashes for a two-chunk file would be misread from the Size
        // tag, so writing must fail instead of losing data silently.
        let mismatch = PartFile {
            format: PartMet::EDonkeyOld,
            chunk_hashes: vec![[0x11; 16]; 3],
            crumb_hashes: Vec::new(),
            ..PartFile::new(
                0,
                [0; 16],
                Vec::new(),
                sample_tags("old.bin", (2 * PART_SIZE) as u32),
            )
        };
        assert!(mismatch.write(&mut Vec::new()).is_err());

        // Crumbs do not exist in the eDonkeyNew or eMule layouts.
        for format in [PartMet::EDonkeyNew, PartMet::EMule] {
            let with_crumbs = PartFile {
                format,
                chunk_hashes: Vec::new(),
                crumb_hashes: vec![[0xAB; 8]],
                ..PartFile::new(0, [0; 16], Vec::new(), sample_tags("old.bin", 100))
            };
            assert!(with_crumbs.write(&mut Vec::new()).is_err());
        }
    }

    #[test]
    fn random_and_truncated_part_met_never_panics() {
        let mut state = 0x0BAD_F00Du32;
        for first in [
            0u8,
            PART_MET_MAGIC_EMULE,
            PART_MET_MAGIC_EDONKEY_NEW,
            PART_MET_MAGIC_EMULE_LARGE,
        ] {
            for length in 0..128u32 {
                for _ in 0..4 {
                    let mut bytes = Vec::with_capacity(length as usize);
                    if length > 0 {
                        bytes.push(first);
                    }
                    for _ in 1..length {
                        state ^= state << 13;
                        state ^= state >> 17;
                        state ^= state << 5;
                        bytes.push(state as u8);
                    }
                    let _ = PartFile::parse(&bytes);
                }
            }
        }
        // A tag blob claiming >1 MiB must fail without trying to allocate it.
        let mut oversized = vec![PART_MET_MAGIC_EMULE];
        oversized.extend_from_slice(&0u32.to_le_bytes());
        oversized.extend_from_slice(&[0u8; 16]);
        oversized.extend_from_slice(&0u16.to_le_bytes());
        oversized.extend_from_slice(&1u32.to_le_bytes());
        oversized.push(0x07);
        oversized.extend_from_slice(&1u16.to_le_bytes());
        oversized.push(0x01);
        oversized.extend_from_slice(&u32::MAX.to_le_bytes());
        let error = PartFile::parse(&oversized).unwrap_err();
        assert!(error.to_string().contains("exceeds maximum"), "{error}");
    }
}
