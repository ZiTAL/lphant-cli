//! eDonkey packet framing.
//!
//! Wire layout: `protocol:u8`, `length:u32`, `command:u8`, payload.
//! `length` counts the command byte plus the payload (total frame size is
//! `5 + length`), matching Lphant `DonkeyHeader`.

use std::io::{self, Read, Write};

use flate2::read::ZlibDecoder;

use crate::protocol::ProtocolType;
use crate::tags::DonkeyHeader;

pub const MAX_PACKET_LENGTH: u32 = 200_000;
const MAX_UNPACKED_PAYLOAD: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub protocol: ProtocolType,
    pub command: u8,
    pub payload: Vec<u8>,
}

impl Packet {
    pub fn new(command: u8, payload: Vec<u8>) -> Self {
        Self {
            protocol: ProtocolType::EDonkey,
            command,
            payload,
        }
    }

    pub fn with_protocol(command: u8, protocol: ProtocolType, payload: Vec<u8>) -> Self {
        Self {
            protocol,
            command,
            payload,
        }
    }

    pub fn read<R: Read>(reader: &mut R) -> io::Result<Self> {
        let header = DonkeyHeader::read(reader)?;
        if header.length == 0 || header.length > MAX_PACKET_LENGTH {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unreasonable packet length {}", header.length),
            ));
        }

        let mut payload = vec![0u8; (header.length - 1) as usize];
        reader.read_exact(&mut payload)?;

        let protocol = if header.protocol == ProtocolType::Packet {
            // OP_PACKEDPROT: zlib-compressed payload, e.g. large server
            // search result packets. Decompress transparently and treat it
            // as a normal eDonkey packet. Read one byte past the cap so an
            // oversized stream is rejected instead of silently truncated.
            let mut decoder = ZlibDecoder::new(payload.as_slice()).take(MAX_UNPACKED_PAYLOAD + 1);
            let mut unpacked = Vec::new();
            decoder.read_to_end(&mut unpacked)?;
            if unpacked.len() as u64 > MAX_UNPACKED_PAYLOAD {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "packed packet exceeds maximum decompressed size",
                ));
            }
            payload = unpacked;
            ProtocolType::EDonkey
        } else {
            header.protocol
        };

        Ok(Self {
            protocol,
            command: header.command,
            payload,
        })
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        let header = DonkeyHeader {
            protocol: self.protocol,
            length: 1 + self.payload.len() as u32,
            command: self.command,
        };
        header.write(writer)?;
        writer.write_all(&self.payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let packet = Packet::new(0x01, vec![1, 2, 3]);
        let mut bytes = Vec::new();
        packet.write(&mut bytes).unwrap();

        // E3 | length = 1 + 3 = 4 | command 01 | payload
        assert_eq!(bytes, vec![0xE3, 0x04, 0x00, 0x00, 0x00, 0x01, 1, 2, 3]);

        let parsed = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(parsed, packet);
    }

    #[test]
    fn empty_payload() {
        let packet = Packet::with_protocol(0x40, ProtocolType::EMule, Vec::new());
        let mut bytes = Vec::new();
        packet.write(&mut bytes).unwrap();
        assert_eq!(bytes, vec![0xC5, 0x01, 0x00, 0x00, 0x00, 0x40]);
        assert_eq!(
            Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap(),
            packet
        );
    }

    #[test]
    fn rejects_bad_length() {
        let bytes = [0xE3, 0x00, 0x00, 0x00, 0x00, 0x01];
        assert!(Packet::read(&mut std::io::Cursor::new(&bytes)).is_err());
    }

    #[test]
    fn reads_packed_zlib_packet() {
        use flate2::write::ZlibEncoder;
        use flate2::Compression;

        let payload = b"search result payload".repeat(100);
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&payload).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut bytes = vec![ProtocolType::Packet as u8];
        bytes.extend_from_slice(&((1 + compressed.len()) as u32).to_le_bytes());
        bytes.push(0x33);
        bytes.extend_from_slice(&compressed);

        let packet = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(packet.protocol, ProtocolType::EDonkey);
        assert_eq!(packet.command, 0x33);
        assert_eq!(packet.payload, payload);
    }

    #[test]
    fn rejects_truncated_packed_packet() {
        let mut bytes = vec![ProtocolType::Packet as u8];
        bytes.extend_from_slice(&5u32.to_le_bytes());
        bytes.push(0x33);
        bytes.extend_from_slice(&[0x78, 0xDA, 0x00, 0x01]);
        assert!(Packet::read(&mut std::io::Cursor::new(&bytes)).is_err());
    }

    #[test]
    fn rejects_oversized_decompressed_payload() {
        use flate2::write::ZlibEncoder;
        use flate2::Compression;

        let huge = vec![0u8; (MAX_UNPACKED_PAYLOAD as usize) + 1024];
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&huge).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut bytes = vec![ProtocolType::Packet as u8];
        bytes.extend_from_slice(&((1 + compressed.len()) as u32).to_le_bytes());
        bytes.push(0x33);
        bytes.extend_from_slice(&compressed);
        let error = Packet::read(&mut std::io::Cursor::new(&bytes)).unwrap_err();
        assert!(error.to_string().contains("maximum decompressed"));
    }
}
