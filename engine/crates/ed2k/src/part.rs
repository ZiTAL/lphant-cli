//! eMule `.part.met` read/write.
//!
//! Layout (Lphant 1.01 `File.cs`, eMule format):
//!
//! ```text
//! magic: u8 = 0xE0
//! date: u32                      (seconds since the Unix epoch)
//! file_hash: [u8; 16]
//! chunk_count: u16
//! chunk_hashes: [16 bytes] * chunk_count
//! tag_count: u32
//! tags: Tag * tag_count
//! ```

use std::io::{self, Read, Write};

use crate::protocol::FileTag;
use crate::tags::{read_u16, read_u32, read_u8, Tag, TagId, TagValue};

pub const PART_MET_MAGIC_EMULE: u8 = 0xE0;

const MAX_CHUNKS: usize = 1_000_000;
const MAX_TAGS: usize = 100_000;

#[derive(Debug, Clone, PartialEq)]
pub struct PartFile {
    /// Modification time as seconds since the Unix epoch.
    pub date: u32,
    pub file_hash: [u8; 16],
    pub chunk_hashes: Vec<[u8; 16]>,
    pub tags: Vec<Tag>,
}

impl PartFile {
    pub fn read<R: Read>(reader: &mut R) -> io::Result<Self> {
        let magic = read_u8(reader)?;
        if magic != PART_MET_MAGIC_EMULE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unsupported part.met magic 0x{magic:02x}"),
            ));
        }

        let date = read_u32(reader)?;

        let mut file_hash = [0u8; 16];
        reader.read_exact(&mut file_hash)?;

        let chunk_count = read_u16(reader)? as usize;
        if chunk_count > MAX_CHUNKS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unreasonable chunk count {chunk_count}"),
            ));
        }

        let mut chunk_hashes = Vec::with_capacity(chunk_count);
        for _ in 0..chunk_count {
            let mut hash = [0u8; 16];
            reader.read_exact(&mut hash)?;
            chunk_hashes.push(hash);
        }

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

        Ok(Self {
            date,
            file_hash,
            chunk_hashes,
            tags,
        })
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&[PART_MET_MAGIC_EMULE])?;
        writer.write_all(&self.date.to_le_bytes())?;
        writer.write_all(&self.file_hash)?;
        writer.write_all(&(self.chunk_hashes.len() as u16).to_le_bytes())?;
        for hash in &self.chunk_hashes {
            writer.write_all(hash)?;
        }
        writer.write_all(&(self.tags.len() as u32).to_le_bytes())?;
        for tag in &self.tags {
            tag.write(writer)?;
        }
        Ok(())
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

    pub fn transferred(&self) -> Option<u32> {
        match self.tag_value(FileTag::Transfered)? {
            TagValue::Uint32(value) => Some(*value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PartFile {
        PartFile {
            date: 1_700_000_000,
            file_hash: [0xAB; 16],
            chunk_hashes: vec![[0x01; 16], [0x02; 16]],
            tags: vec![
                Tag::new(
                    TagId::Id(FileTag::Name as u8),
                    TagValue::String("test.txt".to_string()),
                ),
                Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(10_000_000)),
                Tag::new(
                    TagId::Id(FileTag::Transfered as u8),
                    TagValue::Uint32(1_234_567),
                ),
                Tag::new(
                    TagId::Name("lphantMaxSources".to_string()),
                    TagValue::Uint32(50),
                ),
            ],
        }
    }

    #[test]
    fn round_trip() {
        let original = sample();
        let mut bytes = Vec::new();
        original.write(&mut bytes).unwrap();

        let parsed = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(parsed, original);
        assert_eq!(parsed.file_name(), Some("test.txt"));
        assert_eq!(parsed.file_size(), Some(10_000_000));
        assert_eq!(parsed.transferred(), Some(1_234_567));
        assert_eq!(parsed.chunk_count(), 2);
    }

    #[test]
    fn header_layout() {
        let part = PartFile {
            date: 0,
            file_hash: [0; 16],
            chunk_hashes: vec![[1; 16]],
            tags: Vec::new(),
        };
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
        let mut bytes = vec![0xE1];
        bytes.resize(64, 0);
        assert!(PartFile::read(&mut std::io::Cursor::new(&bytes)).is_err());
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
        let mut bytes = Vec::new();
        original.write(&mut bytes).unwrap();
        let parsed = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(parsed, original);
    }
}
