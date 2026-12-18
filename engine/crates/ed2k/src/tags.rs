//! eDonkey tag/parameter encoding and the 6-byte packet header.
//!
//! Ported from `DonkeyHeader` and `CParameterReader`/`ParameterWriter` in
//! `Source/Kernel/eDonkey/Commands.cs` (Lphant 1.01, GPLv2).
//!
//! A tag is `type:u8`, `id_len:u16`, then either `id:u8` (when `id_len == 1`)
//! or `id_len` UTF-8 characters (named tag), followed by the typed value.

use std::io::{self, Read, Write};

use crate::protocol::ProtocolType;

pub const TAG_HASH: u8 = 0x01;
pub const TAG_STRING: u8 = 0x02;
pub const TAG_UINT32: u8 = 0x03;
pub const TAG_FLOAT32: u8 = 0x04;
pub const TAG_BOOL: u8 = 0x05;
pub const TAG_BOOLARRAY: u8 = 0x06;
pub const TAG_BLOB: u8 = 0x07;
pub const TAG_UINT16: u8 = 0x08;
pub const TAG_UINT8: u8 = 0x09;
pub const TAG_BSOB: u8 = 0x0A;
pub const TAG_UINT64: u8 = 0x0B;
const TAG_STR1: u8 = 0x11;
const TAG_STR16: u8 = 0x20;
const MAX_TAG_BLOB: usize = 1_000_000;

/// The 6-byte eDonkey packet header.
///
/// `length` is the 32-bit field written on the wire: the command byte plus the
/// payload. The total frame size is `5 + length`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DonkeyHeader {
    pub protocol: ProtocolType,
    /// Command byte + payload length (the on-wire `length` field).
    pub length: u32,
    pub command: u8,
}

impl DonkeyHeader {
    pub fn new(command: u8) -> Self {
        Self {
            protocol: ProtocolType::EDonkey,
            length: 1,
            command,
        }
    }

    pub fn with_protocol(command: u8, protocol: ProtocolType) -> Self {
        Self {
            protocol,
            length: 1,
            command,
        }
    }

    pub fn read<R: Read>(reader: &mut R) -> io::Result<Self> {
        let protocol_byte = read_u8(reader)?;
        let protocol = ProtocolType::from_u8(protocol_byte).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unknown protocol byte 0x{protocol_byte:02x}"),
            )
        })?;

        Ok(Self {
            protocol,
            length: read_u32(reader)?,
            command: read_u8(reader)?,
        })
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&[self.protocol as u8])?;
        writer.write_all(&self.length.to_le_bytes())?;
        writer.write_all(&[self.command])?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TagId {
    None,
    Id(u8),
    Name(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TagValue {
    Hash([u8; 16]),
    String(String),
    Uint32(u32),
    Float32(f32),
    Bool(bool),
    BoolArray(Vec<bool>),
    Blob(Vec<u8>),
    Uint16(u16),
    Uint8(u8),
    Uint64(u64),
}

impl TagValue {
    pub fn type_code(&self) -> u8 {
        match self {
            Self::Hash(_) => TAG_HASH,
            Self::String(_) => TAG_STRING,
            Self::Uint32(_) => TAG_UINT32,
            Self::Float32(_) => TAG_FLOAT32,
            Self::Bool(_) => TAG_BOOL,
            Self::BoolArray(_) => TAG_BOOLARRAY,
            Self::Blob(_) => TAG_BLOB,
            Self::Uint16(_) => TAG_UINT16,
            Self::Uint8(_) => TAG_UINT8,
            Self::Uint64(_) => TAG_UINT64,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub id: TagId,
    pub value: TagValue,
}

impl Tag {
    pub fn new(id: TagId, value: TagValue) -> Self {
        Self { id, value }
    }

    pub fn read<R: Read>(reader: &mut R) -> io::Result<Self> {
        let raw_type = read_u8(reader)?;
        let (type_code, id) = if raw_type & 0x80 != 0 {
            // eMule compact form: type high bit set, name id directly follows.
            (raw_type & 0x7F, TagId::Id(read_u8(reader)?))
        } else {
            let id_len = read_u16(reader)?;
            let id = match id_len {
                0 => TagId::None,
                1 => TagId::Id(read_u8(reader)?),
                count => TagId::Name(read_chars(reader, count as usize)?),
            };
            (raw_type, id)
        };

        let value = match type_code {
            TAG_HASH => {
                let mut hash = [0u8; 16];
                reader.read_exact(&mut hash)?;
                TagValue::Hash(hash)
            }
            TAG_STRING => {
                let len = read_u16(reader)? as usize;
                let mut bytes = vec![0u8; len];
                reader.read_exact(&mut bytes)?;
                TagValue::String(String::from_utf8_lossy(&bytes).into_owned())
            }
            TAG_UINT32 => TagValue::Uint32(read_u32(reader)?),
            TAG_FLOAT32 => {
                let mut buffer = [0u8; 4];
                reader.read_exact(&mut buffer)?;
                TagValue::Float32(f32::from_le_bytes(buffer))
            }
            TAG_BOOL => TagValue::Bool(read_u8(reader)? != 0),
            TAG_BOOLARRAY => {
                let len = read_u16(reader)? as usize;
                let mut bytes = vec![0u8; len];
                reader.read_exact(&mut bytes)?;
                TagValue::BoolArray(bytes.into_iter().map(|b| b != 0).collect())
            }
            TAG_BLOB => {
                let len = read_u32(reader)? as usize;
                if len > MAX_TAG_BLOB {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("tag blob length {len} exceeds maximum {MAX_TAG_BLOB}"),
                    ));
                }
                let mut bytes = vec![0u8; len];
                reader.read_exact(&mut bytes)?;
                TagValue::Blob(bytes)
            }
            TAG_UINT16 => TagValue::Uint16(read_u16(reader)?),
            TAG_UINT8 => TagValue::Uint8(read_u8(reader)?),
            TAG_BSOB => {
                let len = read_u8(reader)? as usize;
                let mut bytes = vec![0u8; len];
                reader.read_exact(&mut bytes)?;
                TagValue::Blob(bytes)
            }
            TAG_UINT64 => {
                let mut buffer = [0u8; 8];
                reader.read_exact(&mut buffer)?;
                TagValue::Uint64(u64::from_le_bytes(buffer))
            }
            code if (TAG_STR1..=TAG_STR16).contains(&code) => {
                let len = (code - TAG_STR1 + 1) as usize;
                let mut bytes = vec![0u8; len];
                reader.read_exact(&mut bytes)?;
                TagValue::String(String::from_utf8_lossy(&bytes).into_owned())
            }
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unknown tag type 0x{other:02x}"),
                ))
            }
        };

        Ok(Self { id, value })
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&[self.value.type_code()])?;

        match &self.id {
            TagId::None => writer.write_all(&0u16.to_le_bytes())?,
            TagId::Id(id) => {
                writer.write_all(&1u16.to_le_bytes())?;
                writer.write_all(&[*id])?;
            }
            TagId::Name(name) => {
                let chars = name.chars().count() as u16;
                writer.write_all(&chars.to_le_bytes())?;
                writer.write_all(name.as_bytes())?;
            }
        }

        match &self.value {
            TagValue::Hash(hash) => writer.write_all(hash)?,
            TagValue::String(value) => {
                let bytes = value.as_bytes();
                writer.write_all(&(bytes.len() as u16).to_le_bytes())?;
                writer.write_all(bytes)?;
            }
            TagValue::Uint32(value) => writer.write_all(&value.to_le_bytes())?,
            TagValue::Float32(value) => writer.write_all(&value.to_le_bytes())?,
            TagValue::Bool(value) => writer.write_all(&[u8::from(*value)])?,
            TagValue::BoolArray(values) => {
                writer.write_all(&(values.len() as u16).to_le_bytes())?;
                for value in values {
                    writer.write_all(&[u8::from(*value)])?;
                }
            }
            TagValue::Blob(bytes) => {
                writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
                writer.write_all(bytes)?;
            }
            TagValue::Uint16(value) => writer.write_all(&value.to_le_bytes())?,
            TagValue::Uint8(value) => writer.write_all(&[*value])?,
            TagValue::Uint64(value) => writer.write_all(&value.to_le_bytes())?,
        }

        Ok(())
    }
}

pub(crate) fn read_u8<R: Read>(reader: &mut R) -> io::Result<u8> {
    let mut byte = [0u8; 1];
    reader.read_exact(&mut byte)?;
    Ok(byte[0])
}

pub(crate) fn read_u16<R: Read>(reader: &mut R) -> io::Result<u16> {
    let mut buffer = [0u8; 2];
    reader.read_exact(&mut buffer)?;
    Ok(u16::from_le_bytes(buffer))
}

pub(crate) fn read_u32<R: Read>(reader: &mut R) -> io::Result<u32> {
    let mut buffer = [0u8; 4];
    reader.read_exact(&mut buffer)?;
    Ok(u32::from_le_bytes(buffer))
}

/// Read `count` UTF-8 characters without a byte-length prefix (BinaryWriter
/// writes `char[]`, and `ReadChars(count)` stops after `count` characters).
fn read_chars<R: Read>(reader: &mut R, count: usize) -> io::Result<String> {
    let mut bytes = Vec::with_capacity(count);
    let max_bytes = count.saturating_mul(4);
    while bytes.len() < max_bytes {
        let mut byte = [0u8; 1];
        reader.read_exact(&mut byte)?;
        bytes.push(byte[0]);

        if let Ok(text) = std::str::from_utf8(&bytes) {
            match text.chars().count() {
                n if n == count => return Ok(text.to_string()),
                n if n > count => break,
                _ => {}
            }
        }
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        format!("invalid UTF-8 tag name ({count} chars)"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(tag: &Tag) -> Vec<u8> {
        let mut bytes = Vec::new();
        tag.write(&mut bytes).unwrap();
        let mut cursor = std::io::Cursor::new(&bytes);
        let read = Tag::read(&mut cursor).unwrap();
        assert_eq!(read, *tag);
        bytes
    }

    #[test]
    fn numeric_uint32_tag_layout() {
        let bytes = round_trip(&Tag::new(TagId::Id(0x01), TagValue::Uint32(1234)));
        assert_eq!(bytes, vec![0x03, 0x01, 0x00, 0x01, 0xd2, 0x04, 0x00, 0x00]);
    }

    #[test]
    fn numeric_string_tag() {
        round_trip(&Tag::new(
            TagId::Id(0x02),
            TagValue::String("hello".to_string()),
        ));
    }

    #[test]
    fn named_tag() {
        round_trip(&Tag::new(
            TagId::Name("lphantMaxSources".to_string()),
            TagValue::Uint32(50),
        ));
    }

    #[test]
    fn all_value_types_round_trip() {
        let values = [
            TagValue::Hash([7u8; 16]),
            TagValue::String("ñandú".to_string()),
            TagValue::Uint32(u32::MAX),
            TagValue::Float32(1.5),
            TagValue::Bool(true),
            TagValue::BoolArray(vec![true, false, true]),
            TagValue::Blob(vec![1, 2, 3, 4]),
            TagValue::Uint16(0xBEEF),
            TagValue::Uint8(0x7F),
            TagValue::Uint64(u64::MAX - 1),
        ];
        for value in values {
            round_trip(&Tag::new(TagId::Id(0x10), value));
        }
    }

    #[test]
    fn reads_compact_high_bit_tag_and_compressed_strings() {
        // Compact string tag: type 0x82, id 0x01, then old string value.
        let bytes = [0x82, 0x01, 0x05, 0x00, b'h', b'e', b'l', b'l', b'o'];
        let tag = Tag::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(tag.id, TagId::Id(1));
        assert_eq!(tag.value, TagValue::String("hello".into()));

        // Compact uint32 tag: type 0x83, id 0x02, value LE.
        let bytes = [0x83, 0x02, 0xD2, 0x04, 0x00, 0x00];
        let tag = Tag::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(tag.id, TagId::Id(2));
        assert_eq!(tag.value, TagValue::Uint32(1234));

        // Compressed string type 0x93 -> STR3 with compact id 0x02.
        let bytes = [0x93, 0x02, b'a', b'b', b'c'];
        let tag = Tag::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(tag.value, TagValue::String("abc".into()));

        // Truncated compact string / unknown tag type.
        assert!(Tag::read(&mut std::io::Cursor::new(&[0x82, 0x01, 0x05, 0x00, b'a'])).is_err());
        assert!(Tag::read(&mut std::io::Cursor::new(&[0x9F, 0x01])).is_err());
    }

    #[test]
    fn header_round_trip() {
        let header = DonkeyHeader::with_protocol(0xE3, ProtocolType::EMule);
        let mut bytes = Vec::new();
        header.write(&mut bytes).unwrap();
        assert_eq!(bytes, vec![0xC5, 0x01, 0x00, 0x00, 0x00, 0xE3]);
        let read = DonkeyHeader::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(read, header);
    }

    #[test]
    fn oversized_blob_tag_is_rejected_before_allocation() {
        let mut bytes = vec![TAG_BLOB];
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.push(0x01);
        bytes.extend_from_slice(&(MAX_TAG_BLOB as u32 + 1).to_le_bytes());
        let error = Tag::read(&mut std::io::Cursor::new(bytes)).unwrap_err();
        assert!(error.to_string().contains("exceeds maximum"), "{error}");
    }

    #[test]
    fn random_and_truncated_tag_bytes_never_panic() {
        let mut state = 0x1234_5678u32;
        for length in 0..64u32 {
            for _ in 0..8 {
                let mut bytes = Vec::with_capacity(length as usize);
                for _ in 0..length {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    bytes.push(state as u8);
                }
                let _ = Tag::read(&mut std::io::Cursor::new(bytes));
            }
        }
    }
}
