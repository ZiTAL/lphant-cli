//! End-to-end daemon test: the binary detaches, answers on the control
//! socket, and `--stop` shuts it down (pid/socket files removed).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

fn unique_temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!(
        "lphant-daemon-e2e-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn wait_for<F: Fn() -> bool>(what: &str, condition: F) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    eprintln!("timed out waiting for {what}");
    false
}

fn socket_request(socket: &PathBuf, line: &str) -> String {
    let mut stream = UnixStream::connect(socket).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(line.as_bytes()).unwrap();
    stream.write_all(b"\n").unwrap();
    stream.flush().unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

#[test]
fn daemon_starts_answers_and_stops() {
    let dir = unique_temp_dir();
    let socket = dir.join("lphant-engine.sock");
    let pid_file = dir.join("lphant-engine.pid");
    let bin = env!("CARGO_BIN_EXE_lphant-engine");

    let started = Command::new(bin)
        .args(["--daemon", "--daemon-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        started.status.success(),
        "daemon spawn failed: {}",
        String::from_utf8_lossy(&started.stderr)
    );
    let stdout = String::from_utf8_lossy(&started.stdout).into_owned();
    assert!(stdout.contains("daemon started pid="), "{stdout}");
    assert!(pid_file.exists(), "pid file missing after start");
    assert!(socket.exists(), "socket missing after start");
    let pid: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(pid > 0);
    assert!(stdout.contains(&format!("pid={pid}")), "{stdout}");

    // Control socket answers CLI commands (status + uploads).
    let status = socket_request(&socket, "status");
    let uploads = socket_request(&socket, "uploads");

    // Always ask the daemon to stop, even if the queries above look wrong.
    let stopped = Command::new(bin)
        .args(["--stop", "--daemon-dir"])
        .arg(&dir)
        .output()
        .unwrap();
    let gone = wait_for("daemon files removed", || {
        !socket.exists() && !pid_file.exists()
    });

    assert!(status.contains("Connected to: Not Connected"), "{status}");
    assert_eq!(uploads.trim(), "No uploads right now.");
    assert!(
        stopped.status.success(),
        "daemon stop failed: {}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    assert!(gone, "pid/socket files should be removed on stop");

    let _ = std::fs::remove_dir_all(&dir);
}
