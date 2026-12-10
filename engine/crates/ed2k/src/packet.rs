//! eDonkey packet framing.
//!
//! Wire layout: `protocol:u8`, `length:u32`, `command:u8`, payload.
//! `length` counts the command byte plus the payload (total frame size is
//! `5 + length`), matching Lphant `DonkeyHeader`.

use std::io::{self, Read, Write};

use crate::protocol::ProtocolType;
use crate::tags::DonkeyHeader;

pub const MAX_PACKET_LENGTH: u32 = 200_000;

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

        Ok(Self {
            protocol: header.protocol,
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
}
