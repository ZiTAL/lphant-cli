//! End-to-end signal handling: `SIGTERM` stops the foreground/daemon loops
//! through the normal shutdown path (queue persistence, pid/socket cleanup).

#![cfg(unix)]

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn unique_temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "lphant-signal-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn wait_for<F: Fn() -> bool>(what: &str, timeout: Duration, condition: F) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    eprintln!("timed out waiting for {what}");
    false
}

fn wait_child(child: &mut Child, timeout: Duration) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn send_signal(signal: &str, pid: u32) {
    let status = Command::new("kill")
        .args([signal, &pid.to_string()])
        .status()
        .unwrap();
    assert!(status.success(), "kill {signal} {pid} failed");
}

fn process_alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[test]
fn sigterm_persists_foreground_queue_and_exits_cleanly() {
    let dir = unique_temp_dir("foreground");
    std::fs::create_dir_all(&dir).unwrap();
    let config_path = dir.join("config.xml");
    lphant_core::config::Config::new("0.02")
        .write_file(&config_path)
        .unwrap();
    let temp_dir = dir.join(".tmp");
    let bin = env!("CARGO_BIN_EXE_lphant-engine");

    let mut child = Command::new(bin)
        .arg("--config")
        .arg(&config_path)
        .arg("--download-dir")
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(
        stdin,
        "ed2k://|file|sig.bin|5|CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC|/"
    )
    .unwrap();
    stdin.flush().unwrap();

    let met = temp_dir.join("001.part.met");
    assert!(
        wait_for("queued part.met", Duration::from_secs(5), || met.exists()),
        "queue was not persisted after addlink"
    );
    assert!(child.try_wait().unwrap().is_none(), "child exited early");

    send_signal("-TERM", child.id());
    let status = wait_child(&mut child, Duration::from_secs(5))
        .expect("foreground process did not exit after SIGTERM");
    assert!(status.success(), "expected clean exit, got {status:?}");
    drop(stdin);
    assert!(met.exists(), "part.met missing after shutdown");
    assert!(
        temp_dir.join("001.part").exists(),
        "part missing after shutdown"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sigterm_stops_daemon_and_removes_socket_and_pid() {
    let dir = unique_temp_dir("daemon");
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
    assert!(pid_file.exists(), "pid file missing");
    let pid: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    send_signal("-TERM", pid);
    let cleaned = wait_for("daemon cleanup", Duration::from_secs(5), || {
        !socket.exists() && !pid_file.exists()
    });
    let stopped = wait_for("daemon process exit", Duration::from_secs(5), || {
        !process_alive(pid)
    });
    if !cleaned || !stopped {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    assert!(cleaned, "socket/pid files were not cleaned up");
    assert!(stopped, "daemon process still alive after SIGTERM");

    let _ = std::fs::remove_dir_all(&dir);
}
