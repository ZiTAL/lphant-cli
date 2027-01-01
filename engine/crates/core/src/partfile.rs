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

/// Attempts to reserve blocks for the whole `[0, len)` range. Any failure
/// (filesystem without preallocation support, insufficient space, quota, …)
/// simply returns `false` so callers can fall back to a sparse `set_len`.
#[cfg(unix)]
fn try_preallocate(file: &File, len: u64) -> bool {
    use std::os::fd::AsRawFd;
    if len == 0 || len > i64::MAX as u64 {
        return false;
    }
    // SAFETY: the fd belongs to a live `File` opened read/write and the range
    // was validated to fit `off_t`.
    let result = unsafe { libc::posix_fallocate(file.as_raw_fd(), 0, len as libc::off_t) };
    result == 0
}

#[cfg(not(unix))]
fn try_preallocate(_file: &File, _len: u64) -> bool {
    false
}

/// Gives `file` the logical length `len`. When `preallocate` is enabled it
/// first tries to reserve every block; if the OS/filesystem rejects that
/// (or runs out of space), it falls back to a sparse `set_len` so creation
/// remains safe and existing data is never rewritten. Returns `true` when
/// the full range was preallocated.
pub fn set_len_preallocated(file: &File, len: u64, preallocate: bool) -> io::Result<bool> {
    if preallocate && try_preallocate(file, len) {
        return Ok(true);
    }
    if file.metadata()?.len() != len {
        file.set_len(len)?;
    }
    Ok(false)
}

pub struct PartFileStore {
    file: File,
    len: u64,
    preallocate_new: bool,
    created: bool,
    preallocated: bool,
}

impl PartFileStore {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::open_inner(path.as_ref(), false)
    }

    /// Opens a `.part` store. When `preallocate` is true and the file is
    /// newly created, the next `set_len` reserves its full size instead of
    /// leaving a sparse file. Existing files (resume) are never reallocated.
    pub fn open_with_preallocate(path: impl AsRef<Path>, preallocate: bool) -> io::Result<Self> {
        Self::open_inner(path.as_ref(), preallocate)
    }

    fn open_inner(path: &Path, preallocate: bool) -> io::Result<Self> {
        let (file, created) = match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(file) => (file, true),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let file = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .open(path)?;
                (file, false)
            }
            Err(error) => return Err(error),
        };
        let len = file.metadata()?.len();
        Ok(Self {
            file,
            len,
            preallocate_new: preallocate,
            created,
            preallocated: false,
        })
    }

    pub fn created(&self) -> bool {
        self.created
    }

    /// Always true when the file hit its full requested size via block
    /// preallocation (after `set_len`).
    pub fn preallocated(&self) -> bool {
        self.preallocated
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
        if self.created && self.preallocate_new {
            self.preallocated = set_len_preallocated(&self.file, len, true)?;
        } else if self.file.metadata()?.len() != len {
            self.file.set_len(len)?;
        }
        self.created = false;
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

    fn temp_part(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "lphant-part-{tag}-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn write_read_and_truncate() {
        let path = temp_part("rw");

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

    #[test]
    fn preallocate_reserves_full_size_only_for_new_files() {
        let path = temp_part("prealloc");
        let size = 64 * 1024u64;

        {
            let mut store = PartFileStore::open_with_preallocate(&path, false).unwrap();
            assert!(store.created());
            store.set_len(size).unwrap();
            assert!(!store.preallocated());
            drop(store);
        }
        std::fs::remove_file(&path).unwrap();

        {
            let mut store = PartFileStore::open_with_preallocate(&path, true).unwrap();
            assert!(store.created());
            store.set_len(size).unwrap();
            assert_eq!(store.len(), size);
            assert_eq!(std::fs::metadata(&path).unwrap().len(), size);
            // On filesystems without preallocation support the helper still
            // leaves a valid sparse file; otherwise blocks must exist.
            if store.preallocated() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    let metadata = std::fs::metadata(&path).unwrap();
                    assert!(metadata.blocks() * 512 >= size);
                }
            }
            store.write_at(1024, b"keep").unwrap();
            drop(store);
        }

        // Reopening an existing file must keep its contents and must not
        // report a new preallocation even when the option is enabled.
        {
            let mut store = PartFileStore::open_with_preallocate(&path, true).unwrap();
            assert!(!store.created());
            store.set_len(size).unwrap();
            assert!(!store.preallocated());
            assert_eq!(store.read_at(1024, 4).unwrap(), b"keep");
        }

        std::fs::remove_file(&path).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn preallocation_falls_back_to_sparse_without_corrupting_data() {
        let path = temp_part("fallback");
        {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&path)
                .unwrap();
            // A disabled request always uses the sparse path.
            assert!(!set_len_preallocated(&file, 4096, false).unwrap());
            assert_eq!(file.metadata().unwrap().len(), 4096);
        }
        std::fs::remove_file(&path).ok();
    }
}
