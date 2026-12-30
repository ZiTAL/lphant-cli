//! Filesystem free-space probes for download admission.

use std::path::Path;

/// Keep a safety margin above the legacy "some space must remain" rule.
pub const DISK_RESERVE_BYTES: u64 = 16 * 1024 * 1024;

/// Free bytes available to unprivileged users in `path`, when the platform
/// probe succeeds.
#[cfg(unix)]
pub fn available_bytes(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `path` is a valid NUL-terminated string and `stat` is writable.
    if unsafe { libc::statvfs(path.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    let block_size = if stat.f_frsize != 0 {
        stat.f_frsize
    } else {
        stat.f_bsize
    };
    (stat.f_bavail as u64).checked_mul(block_size as u64)
}

#[cfg(not(unix))]
pub fn available_bytes(_path: &Path) -> Option<u64> {
    None
}

/// Checks that `needed` bytes plus the reserve fit in `path`'s filesystem.
/// If the filesystem cannot be queried, admission is allowed (best effort).
pub fn check_space(path: &Path, needed: u64) -> Result<(), String> {
    let Some(free) = available_bytes(path) else {
        return Ok(());
    };
    let required = needed.saturating_add(DISK_RESERVE_BYTES);
    if free < required {
        return Err(format!(
            "insufficient disk space: need {} bytes (+{} reserve), available {} bytes in {}",
            needed,
            DISK_RESERVE_BYTES,
            free,
            path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lphant-disk-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn small_need_fits_and_impossible_need_is_rejected() {
        let dir = unique_dir();
        assert!(check_space(&dir, 1).is_ok());
        if let Some(free) = available_bytes(&dir) {
            let error = check_space(&dir, free.saturating_add(1)).unwrap_err();
            assert!(error.contains("insufficient disk space"), "{error}");
            assert!(error.contains("available"), "{error}");
        }
        std::fs::remove_dir_all(dir).ok();
    }
}
