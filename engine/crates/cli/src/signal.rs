//! Graceful stop flag for `SIGINT`/`SIGTERM`/`SIGHUP`.
//!
//! The handlers only flip an atomic flag (async-signal-safe); the
//! foreground and daemon loops poll it, exit their command loop and run
//! the normal shutdown path (download-queue persistence and pid/socket
//! cleanup).

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

/// True once a stop signal has been received.
pub fn stop_requested() -> bool {
    STOP.load(Ordering::SeqCst)
}

/// Installs the stop-signal handlers (no-op on non-Unix targets).
#[cfg(unix)]
pub fn install() {
    extern "C" fn handle(_: libc::c_int) {
        STOP.store(true, Ordering::SeqCst);
    }
    let handler = handle as *const () as libc::sighandler_t;
    // SAFETY: `handle` only performs a lock-free atomic store, which is
    // async-signal-safe. Installing process-wide handlers is done once at
    // startup before worker threads/tasks rely on default dispositions.
    unsafe {
        libc::signal(libc::SIGINT, handler);
        libc::signal(libc::SIGTERM, handler);
        libc::signal(libc::SIGHUP, handler);
    }
}

#[cfg(not(unix))]
pub fn install() {}
