//! Advisory page-cache hints for large sequential reads.
//!
//! Hashing a huge shared file reads it once from start to end. Asking the
//! kernel for sequential read-ahead and dropping those clean pages afterwards
//! keeps the file's memory footprint bounded (important on small ARM boards)
//! without changing file contents or open handles, so seeding/downloads are
//! not affected.

use std::fs::File;
use std::io;

/// Files at least this large get sequential and `DONTNEED` advisories when
/// hashed from disk.
pub const CACHE_ADVISE_MIN_BYTES: u64 = 16 * 1024 * 1024;

/// Whether a file of `len` bytes should receive page-cache advisories.
pub fn should_advise(len: u64) -> bool {
    len >= CACHE_ADVISE_MIN_BYTES
}

/// Advise the kernel that the file will be read sequentially.
pub fn advise_sequential(file: &File) -> io::Result<()> {
    advise(file, Advice::Sequential)
}

/// Advise the kernel that cached pages of the file are no longer needed.
///
/// The hint only drops clean page-cache pages; dirty data and open file
/// handles are untouched, so active uploads/seeding continue normally.
pub fn advise_dontneed(file: &File) -> io::Result<()> {
    advise(file, Advice::DontNeed)
}

enum Advice {
    Sequential,
    DontNeed,
}

#[cfg(unix)]
fn advise(file: &File, advice: Advice) -> io::Result<()> {
    use std::os::unix::io::AsRawFd;

    let advice = match advice {
        Advice::Sequential => libc::POSIX_FADV_SEQUENTIAL,
        Advice::DontNeed => libc::POSIX_FADV_DONTNEED,
    };
    // SAFETY: `file` owns a valid descriptor for the duration of the call and
    // `posix_fadvise` only passes an advisory hint to the kernel.
    let result = unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, advice) };
    check_result(result)
}

#[cfg(unix)]
fn check_result(result: i32) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(result))
    }
}

#[cfg(not(unix))]
fn advise(_file: &File, _advice: Advice) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_file(tag: &str) -> std::path::PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "lphant-fadvise-{tag}-{}-{id}.bin",
            std::process::id()
        ))
    }

    #[test]
    fn advises_only_large_files() {
        assert!(!should_advise(0));
        assert!(!should_advise(CACHE_ADVISE_MIN_BYTES - 1));
        assert!(should_advise(CACHE_ADVISE_MIN_BYTES));
        assert!(should_advise(CACHE_ADVISE_MIN_BYTES * 4));
    }

    #[test]
    fn advisories_keep_file_readable() {
        let path = temp_file("advise");
        let data = b"lphant page cache advisory test";
        let mut file = File::create(&path).unwrap();
        file.write_all(data).unwrap();
        drop(file);

        let file = File::open(&path).unwrap();
        advise_sequential(&file).unwrap();
        advise_dontneed(&file).unwrap();
        drop(file);

        assert_eq!(std::fs::read(&path).unwrap(), data);
        std::fs::remove_file(&path).ok();
    }

    #[cfg(unix)]
    #[test]
    fn maps_posix_errors() {
        assert!(check_result(0).is_ok());
        let error = check_result(libc::EBADF).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::EBADF));
    }
}
