//! Small byte reader and IPv4 wire helpers for the Kad2 protocol.

use std::io;

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub(crate) fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub(crate) fn read_u8(&mut self) -> io::Result<u8> {
        let value = *self
            .data
            .get(self.pos)
            .ok_or_else(|| invalid("unexpected end of kad packet"))?;
        self.pos += 1;
        Ok(value)
    }

    pub(crate) fn read_u16_le(&mut self) -> io::Result<u16> {
        let bytes = self.read_array::<2>()?;
        Ok(u16::from_le_bytes(bytes))
    }

    pub(crate) fn read_u32_le(&mut self) -> io::Result<u32> {
        let bytes = self.read_array::<4>()?;
        Ok(u32::from_le_bytes(bytes))
    }

    pub(crate) fn read_u64_le(&mut self) -> io::Result<u64> {
        let bytes = self.read_array::<8>()?;
        Ok(u64::from_le_bytes(bytes))
    }

    pub(crate) fn read_array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let end = self.pos + N;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| invalid(format!("kad packet truncated at byte {}", self.pos)))?;
        self.pos = end;
        Ok(slice.try_into().unwrap())
    }

    pub(crate) fn read_bytes(&mut self, length: usize) -> io::Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(length)
            .ok_or_else(|| invalid("kad length overflow"))?;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| invalid(format!("kad packet truncated at byte {}", self.pos)))?;
        self.pos = end;
        Ok(slice)
    }

    pub(crate) fn skip(&mut self, length: usize) -> io::Result<()> {
        self.read_bytes(length).map(|_| ())
    }
}

/// Kad wire IPv4 values are stored little-endian; the returned `u32` uses
/// the workspace convention where `ip.to_le_bytes()` is the dotted octets.
pub fn ip_from_wire(bytes: [u8; 4]) -> u32 {
    u32::from_be_bytes(bytes)
}

pub fn ip_to_wire(ip: u32) -> [u8; 4] {
    ip.to_be_bytes()
}

pub(crate) fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
