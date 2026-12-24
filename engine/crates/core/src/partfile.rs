//! Raw `.part` data file access (positioned reads/writes).

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Positioned read/write storage used by transfer engines.
///
/// Implemented by the normal `.part` store and by shared/hybrid stores that
/// verify writes from more than one network.
pub trait BlockStore {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()>;
    fn read_at(&mut self, offset: u64, len: usize) -> io::Result<Vec<u8>>;
    fn set_len(&mut self, len: u64) -> io::Result<()>;
    fn len(&self) -> u64;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub struct PartFileStore {
    file: File,
    len: u64,
}

impl PartFileStore {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let len = file.metadata()?.len();
        Ok(Self { file, len })
    }

    pub fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(data)?;
        self.len = self.len.max(offset + data.len() as u64);
        Ok(())
    }

    pub fn read_at(&mut self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let mut buffer = vec![0u8; len];
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(&mut buffer)?;
        Ok(buffer)
    }

    pub fn set_len(&mut self, len: u64) -> io::Result<()> {
        self.file.set_len(len)?;
        self.len = len;
        Ok(())
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl BlockStore for PartFileStore {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        PartFileStore::write_at(self, offset, data)
    }

    fn read_at(&mut self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        PartFileStore::read_at(self, offset, len)
    }

    fn set_len(&mut self, len: u64) -> io::Result<()> {
        PartFileStore::set_len(self, len)
    }

    fn len(&self) -> u64 {
        PartFileStore::len(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_and_truncate() {
        let path = std::env::temp_dir().join(format!(
            "lphant-part-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        {
            let mut store = PartFileStore::open(&path).unwrap();
            assert!(store.is_empty());
            store.write_at(10, b"hello").unwrap();
            assert_eq!(store.len(), 15);
            assert_eq!(store.read_at(10, 5).unwrap(), b"hello");
            store.set_len(5).unwrap();
            assert_eq!(store.len(), 5);
        }

        std::fs::remove_file(&path).ok();
    }
}
