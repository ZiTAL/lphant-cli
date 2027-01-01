//! Small LRU cache of open shared files used by the eDonkey uploader.
//!
//! Opening and closing the shared file for every 184 KiB block adds avoidable
//! syscalls under seeding load. This cache keeps a bounded set of file
//! descriptors open, validates path metadata on every use so replacements or
//! in-place edits are picked up, and serves reads with `pread`/`read_at` so
//! multiple upload threads can share one descriptor without seek races.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

/// Default maximum number of open shared files kept by `Ed2kService`.
pub const DEFAULT_OPEN_SHARED_FILE_LIMIT: usize = 16;

/// A cached, read-only handle to a shared file.
#[derive(Debug)]
pub struct SharedOpenFile {
    file: Arc<File>,
    size: u64,
}

impl SharedOpenFile {
    /// Logical size registered for the shared file.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Reads exactly `buf.len()` bytes at `offset` without changing the file
    /// cursor, so concurrent callers can safely share this handle.
    pub fn read_exact_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let mut read = 0usize;
        while read < buf.len() {
            let position = offset.checked_add(read as u64).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "shared file read offset overflow",
                )
            })?;
            match read_at_once(&self.file, &mut buf[read..], position) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        format!("shared file ended at byte {position}"),
                    ));
                }
                Ok(bytes) => read += bytes,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
fn read_at_once(file: &File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    use std::os::unix::fs::FileExt;
    file.read_at(buf, offset)
}

#[cfg(not(unix))]
fn read_at_once(file: &File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    use std::io::{Read, Seek, SeekFrom};
    // Portable fallback: duplicating the descriptor is cheap and keeps the
    // cached handle immutable; the cursor lives on the temporary clone.
    let mut clone = file.try_clone()?;
    clone.seek(SeekFrom::Start(offset))?;
    clone.read(buf)
}

struct CachedOpenFile {
    path: PathBuf,
    registered_size: u64,
    file_size: u64,
    modified: Option<SystemTime>,
    file: Arc<File>,
    last_used: u64,
}

struct CacheInner {
    generation: u64,
    tick: u64,
    entries: HashMap<[u8; 16], CachedOpenFile>,
}

pub struct SharedOpenFileCache {
    limit: usize,
    inner: Mutex<CacheInner>,
    opens: AtomicU64,
    hits: AtomicU64,
}

impl std::fmt::Debug for SharedOpenFileCache {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SharedOpenFileCache")
            .field("limit", &self.limit)
            .field("len", &self.len())
            .finish()
    }
}

impl Default for SharedOpenFileCache {
    fn default() -> Self {
        Self::new(DEFAULT_OPEN_SHARED_FILE_LIMIT)
    }
}

impl SharedOpenFileCache {
    pub fn new(limit: usize) -> Self {
        Self {
            limit: limit.max(1),
            inner: Mutex::new(CacheInner {
                generation: 0,
                tick: 0,
                entries: HashMap::new(),
            }),
            opens: AtomicU64::new(0),
            hits: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, CacheInner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Number of shared files currently held open.
    pub fn len(&self) -> usize {
        self.lock().entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains(&self, file_hash: &[u8; 16]) -> bool {
        self.lock().entries.contains_key(file_hash)
    }

    /// Number of times a shared file has been opened by this cache.
    pub fn open_count(&self) -> u64 {
        self.opens.load(Ordering::Relaxed)
    }

    /// Number of cache hits served without reopening the file.
    pub fn hit_count(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }

    /// Drops any cached descriptor for `file_hash`.
    pub fn invalidate(&self, file_hash: &[u8; 16]) {
        self.lock().entries.remove(file_hash);
    }

    pub fn clear(&self) {
        self.lock().entries.clear();
    }

    /// Returns an open handle for `file_hash`, reusing the cached descriptor
    /// when the shared registry generation, path metadata and size are still
    /// compatible.
    ///
    /// `lookup` is only called on a cache miss and returns the current
    /// registered `(path, size)` for the shared file, or `None` when it is no
    /// longer shared.
    pub fn acquire(
        &self,
        file_hash: &[u8; 16],
        generation: u64,
        lookup: impl FnOnce() -> Option<(PathBuf, u64)>,
    ) -> io::Result<Option<SharedOpenFile>> {
        {
            let mut inner = self.lock();
            if inner.generation != generation {
                inner.generation = generation;
                inner.entries.clear();
            }
            let tick = inner.tick.wrapping_add(1);
            inner.tick = tick;
            if let Some(entry) = inner.entries.get(file_hash) {
                let unchanged = fs::metadata(&entry.path).ok().is_some_and(|metadata| {
                    metadata.len() == entry.file_size && metadata.modified().ok() == entry.modified
                });
                if unchanged {
                    let entry = inner.entries.get_mut(file_hash).expect("checked above");
                    entry.last_used = tick;
                    let handle = SharedOpenFile {
                        file: Arc::clone(&entry.file),
                        size: entry.registered_size,
                    };
                    self.hits.fetch_add(1, Ordering::Relaxed);
                    return Ok(Some(handle));
                }
                inner.entries.remove(file_hash);
            }
        }

        let Some((path, registered_size)) = lookup() else {
            return Ok(None);
        };
        let file = File::open(&path)?;
        let metadata = file.metadata()?;
        // Stat the path after opening as well: if it changed while we were
        // opening, treat this block as a miss and let the next request retry.
        let current = fs::metadata(&path)?;
        if current.len() != metadata.len() || current.modified().ok() != metadata.modified().ok() {
            return Ok(None);
        }
        let entry = CachedOpenFile {
            path,
            registered_size,
            file_size: metadata.len(),
            modified: metadata.modified().ok(),
            file: Arc::new(file),
            last_used: 0,
        };
        let mut inner = self.lock();
        if inner.generation != generation {
            return Ok(None);
        }
        inner.tick = inner.tick.wrapping_add(1);
        let tick = inner.tick;
        let handle = SharedOpenFile {
            file: Arc::clone(&entry.file),
            size: entry.registered_size,
        };
        if !inner.entries.contains_key(file_hash) && inner.entries.len() >= self.limit {
            if let Some((&oldest_hash, _)) = inner
                .entries
                .iter()
                .min_by_key(|(_, cached)| cached.last_used)
            {
                inner.entries.remove(&oldest_hash);
            }
        }
        let mut entry = entry;
        entry.last_used = tick;
        inner.entries.insert(*file_hash, entry);
        self.opens.fetch_add(1, Ordering::Relaxed);
        Ok(Some(handle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::thread;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn unique_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "lphant-open-files-{label}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn acquires_once_and_reads_concurrently_without_seeks() {
        let path = unique_path("concurrent");
        let data: Vec<u8> = (0..256 * 1024u32).map(|i| (i * 17 + 5) as u8).collect();
        fs::write(&path, &data).unwrap();
        let hash = [0x11; 16];
        let cache = SharedOpenFileCache::new(4);
        let lookups = AtomicUsize::new(0);
        let lookup = || {
            lookups.fetch_add(1, Ordering::Relaxed);
            Some((path.clone(), data.len() as u64))
        };
        let handle = Arc::new(cache.acquire(&hash, 1, lookup).unwrap().unwrap());
        let again = cache.acquire(&hash, 1, || {
            lookups.fetch_add(1, Ordering::Relaxed);
            Some((path.clone(), data.len() as u64))
        });
        assert!(again.unwrap().is_some());
        assert_eq!(lookups.load(Ordering::Relaxed), 1);
        assert_eq!(cache.open_count(), 1);
        assert_eq!(cache.hit_count(), 1);

        let mut readers = Vec::new();
        for index in 0..4u64 {
            let handle = Arc::clone(&handle);
            let expected = data.clone();
            readers.push(thread::spawn(move || {
                for round in 0..8u64 {
                    let offset = (index * 40_000 + round * 1024) % (expected.len() as u64 - 4096);
                    let mut buffer = vec![0u8; 4096];
                    handle
                        .read_exact_at(offset, &mut buffer)
                        .expect("concurrent read_at");
                    assert_eq!(
                        buffer.as_slice(),
                        &expected[offset as usize..offset as usize + buffer.len()]
                    );
                }
            }));
        }
        for reader in readers {
            reader.join().unwrap();
        }
        let _ = fs::remove_file(path);
    }

    #[test]
    fn invalidates_on_generation_change_and_metadata_change() {
        let path = unique_path("invalidate");
        let data = vec![0x31u8; 8192];
        fs::write(&path, &data).unwrap();
        let hash = [0x22; 16];
        let cache = SharedOpenFileCache::new(4);
        let lookup = || Some((path.clone(), fs::metadata(&path).unwrap().len()));
        let handle = cache.acquire(&hash, 1, lookup).unwrap().unwrap();
        let mut buffer = vec![0u8; 32];
        handle.read_exact_at(0, &mut buffer).unwrap();
        assert!(buffer.iter().all(|&byte| byte == 0x31));
        assert_eq!(cache.open_count(), 1);

        // Same-size edit with a new mtime invalidates the descriptor.
        thread::sleep(Duration::from_millis(20));
        let changed = vec![0x52u8; 8192];
        fs::write(&path, &changed).unwrap();
        let handle = cache
            .acquire(&hash, 1, || Some((path.clone(), 8192)))
            .unwrap()
            .unwrap();
        handle.read_exact_at(0, &mut buffer).unwrap();
        assert!(buffer.iter().all(|&byte| byte == 0x52));
        assert_eq!(cache.open_count(), 2);

        // A registry generation change without a matching shared entry drops
        // the old descriptor instead of serving stale bytes.
        assert!(cache.acquire(&hash, 2, || None).unwrap().is_none());
        assert!(!cache.contains(&hash));
        assert!(cache.is_empty());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn evicts_least_recently_used_entry() {
        let cache = SharedOpenFileCache::new(2);
        let paths: Vec<PathBuf> = (0..3).map(|i| unique_path(&format!("lru-{i}"))).collect();
        for (index, path) in paths.iter().enumerate() {
            fs::write(path, vec![index as u8; 128]).unwrap();
        }
        let hashes = [[0xA1; 16], [0xA2; 16], [0xA3; 16]];
        for index in 0..2 {
            let path = paths[index].clone();
            cache
                .acquire(&hashes[index], 1, || Some((path, 128)))
                .unwrap();
        }
        // Touch the first entry so the second is the LRU victim.
        let path = paths[0].clone();
        cache.acquire(&hashes[0], 1, || Some((path, 128))).unwrap();
        let path = paths[2].clone();
        cache.acquire(&hashes[2], 1, || Some((path, 128))).unwrap();
        assert_eq!(cache.len(), 2);
        assert!(cache.contains(&hashes[0]));
        assert!(!cache.contains(&hashes[1]));
        assert!(cache.contains(&hashes[2]));
        cache.clear();
        assert!(cache.is_empty());
        for path in paths {
            let _ = fs::remove_file(path);
        }
    }

    #[test]
    fn read_exact_at_reports_eof_past_file_end() {
        let path = unique_path("eof");
        fs::write(&path, b"short").unwrap();
        let hash = [0x33; 16];
        let cache = SharedOpenFileCache::new(1);
        let handle = cache
            .acquire(&hash, 1, || Some((path.clone(), 5)))
            .unwrap()
            .unwrap();
        let mut buffer = [0u8; 8];
        let error = handle.read_exact_at(2, &mut buffer).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        let _ = fs::remove_file(path);
    }
}
