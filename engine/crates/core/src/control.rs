//! Unix control-socket client helpers shared by the CLI daemon, MCP and web.
//!
//! The daemon serves control commands on a single main loop. When it is busy
//! (long command, startup restore or tick), a client read can observe
//! `EAGAIN`/`EWOULDBLOCK` (`Resource temporarily unavailable (os error 11)`).
//! These helpers retry short I/O slices until the caller's deadline, report a
//! clean `TimedOut` error at the deadline, and retry transient connection
//! errors instead of surfacing raw `WouldBlock` errors.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// Interval between retry sleeps while connecting/reading/writing.
pub const RETRY_INTERVAL: Duration = Duration::from_millis(25);
/// Per-read/write socket timeout; completed reads loop until the deadline.
pub const IO_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// True for errors that are safe to retry while waiting for a busy daemon.
pub fn is_retryable(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted | io::ErrorKind::TimedOut
    )
}

/// Connects to a Unix socket, retrying brief `WouldBlock`/`Interrupted`
/// failures until `timeout` elapses.
pub fn connect_with_retry(path: &Path, timeout: Duration) -> io::Result<UnixStream> {
    let deadline = Instant::now() + timeout;
    loop {
        match UnixStream::connect(path) {
            Ok(stream) => return Ok(stream),
            Err(error) if is_retryable(&error) => {
                if !sleep_before_retry(deadline) {
                    return Err(timeout_error(&format!(
                        "control socket connect timed out after {} ms",
                        timeout.as_millis()
                    )));
                }
            }
            Err(error) => return Err(error),
        }
    }
}

/// Sends one command line to a Unix control socket and reads the complete
/// reply, retrying transient `WouldBlock`/`Interrupted`/`TimedOut` I/O
/// slices until `timeout` elapses.
pub fn request(path: &Path, line: &str, timeout: Duration) -> io::Result<String> {
    let deadline = Instant::now() + timeout;
    let mut stream = connect_with_retry(path, timeout)?;
    stream.set_write_timeout(Some(IO_POLL_INTERVAL))?;
    stream.set_read_timeout(Some(IO_POLL_INTERVAL))?;

    write_until(&mut stream, line.as_bytes(), deadline, timeout)?;
    if !line.ends_with('\n') {
        write_until(&mut stream, b"\n", deadline, timeout)?;
    }
    stream.flush()?;

    let mut bytes = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => bytes.extend_from_slice(&buffer[..read]),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::Interrupted
                        | io::ErrorKind::TimedOut
                ) =>
            {
                if !sleep_before_retry(deadline) {
                    return Err(timeout_error(&format!(
                        "control socket timed out after {} ms",
                        timeout.as_millis()
                    )));
                }
            }
            Err(error) => return Err(error),
        }
    }
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn write_until(
    stream: &mut UnixStream,
    data: &[u8],
    deadline: Instant,
    timeout: Duration,
) -> io::Result<()> {
    let mut written = 0;
    while written < data.len() {
        match stream.write(&data[written..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "failed to write control command",
                ));
            }
            Ok(count) => written += count,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::Interrupted
                        | io::ErrorKind::TimedOut
                ) =>
            {
                if !sleep_before_retry(deadline) {
                    return Err(timeout_error(&format!(
                        "control socket write timed out after {} ms",
                        timeout.as_millis()
                    )));
                }
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn sleep_before_retry(deadline: Instant) -> bool {
    let now = Instant::now();
    if now >= deadline {
        return false;
    }
    let remaining = deadline.saturating_duration_since(now);
    thread::sleep(RETRY_INTERVAL.min(remaining));
    Instant::now() < deadline
}

fn timeout_error(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_socket(tag: &str) -> std::path::PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "lphant-control-{tag}-{}-{n}.sock",
            std::process::id()
        ))
    }

    #[test]
    fn retryable_error_classification() {
        for kind in [
            io::ErrorKind::WouldBlock,
            io::ErrorKind::Interrupted,
            io::ErrorKind::TimedOut,
        ] {
            assert!(is_retryable(&io::Error::new(kind, "transient")));
        }
        for kind in [
            io::ErrorKind::NotFound,
            io::ErrorKind::ConnectionRefused,
            io::ErrorKind::PermissionDenied,
        ] {
            assert!(!is_retryable(&io::Error::new(kind, "fatal")));
        }
    }

    #[test]
    fn request_retries_short_io_slices_until_reply_arrives() {
        let socket = temp_socket("slow");
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            let _ = BufReader::new(stream.try_clone().unwrap()).read_line(&mut line);
            assert_eq!(line.trim(), "status");
            // Longer than one IO_POLL_INTERVAL slice, well within the deadline.
            thread::sleep(Duration::from_millis(175));
            let _ = stream.write_all(b"ok\n");
            let _ = stream.flush();
        });
        let reply = request(&socket, "status", Duration::from_secs(1)).unwrap();
        assert_eq!(reply, "ok\n");
        server.join().unwrap();
        let _ = std::fs::remove_file(&socket);
    }

    #[test]
    fn request_reports_timed_out_instead_of_raw_would_block() {
        let socket = temp_socket("timeout");
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            let _ = BufReader::new(stream.try_clone().unwrap()).read_line(&mut line);
            thread::sleep(Duration::from_millis(400));
            let _ = stream.write_all(b"late\n");
        });
        let error = request(&socket, "status", Duration::from_millis(150)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut, "{error}");
        assert!(
            !error.to_string().contains("os error 11"),
            "raw WouldBlock leaked: {error}"
        );
        let _ = server.join();
        let _ = std::fs::remove_file(&socket);
    }
}
