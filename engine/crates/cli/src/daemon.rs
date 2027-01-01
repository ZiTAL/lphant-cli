//! Foreground/stdin vs daemon mode with a control socket.
//!
//! The default mode is foreground: commands are read from stdin (see
//! `main`). With `--daemon` the binary detaches a child copy of itself
//! (`--daemon-serve`) that serves the same [`Session`] over a Unix control
//! socket, one line-based request per connection, and records its pid in a
//! pid file next to the socket. Sending `shutdown` (or the CLI `exit`)
//! over the socket stops the daemon and removes both files.
//!
//! This is deliberately std-only: no `fork(2)`, the detached child is a
//! fresh spawn of the current executable with stdio redirected to a log
//! file in the daemon directory.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::command::{parse, Command};
use crate::session::Session;

/// Files the daemon owns: the pid file and the control socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonPaths {
    pub pid_file: PathBuf,
    pub socket: PathBuf,
}

impl DaemonPaths {
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            pid_file: dir.join("lphant-engine.pid"),
            socket: dir.join("lphant-engine.sock"),
        }
    }

    pub fn dir(&self) -> Option<&Path> {
        self.socket.parent()
    }
}

/// Default daemon directory: `$XDG_RUNTIME_DIR/lphant-engine`, falling back
/// to a directory under the system temp dir.
pub fn default_daemon_dir() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir).join("lphant-engine"),
        _ => std::env::temp_dir().join("lphant-engine"),
    }
}

/// Reads the pid recorded in the pid file.
pub fn read_pid(paths: &DaemonPaths) -> io::Result<u32> {
    let text = fs::read_to_string(&paths.pid_file)?;
    text.trim()
        .parse::<u32>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid pid file"))
}

/// Fails with `AddrInUse` if a daemon already answers on the socket, and
/// clears stale pid/socket files left by a dead daemon.
fn ensure_not_running(paths: &DaemonPaths) -> io::Result<()> {
    if paths.socket.exists() {
        match lphant_core::control::connect_with_retry(&paths.socket, Duration::from_secs(2)) {
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "daemon already running",
                ));
            }
            Err(error) if lphant_core::control::is_retryable(&error) => {
                // Never remove a socket just because a busy daemon could not
                // accept our probe connection in time.
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("daemon appears busy: {error}"),
                ));
            }
            Err(_) => {
                let _ = fs::remove_file(&paths.socket);
                let _ = fs::remove_file(&paths.pid_file);
            }
        }
    }
    Ok(())
}

/// Runs the control server in-process until `shutdown`/`exit` arrives.
///
/// Writes the pid file once the socket is bound, answers one CLI command
/// per connection with the output of [`Session::handle`], and removes the
/// pid and socket files before returning.
pub fn serve(mut session: Session, paths: &DaemonPaths) -> io::Result<()> {
    if let Some(dir) = paths.dir() {
        fs::create_dir_all(dir)?;
    }
    // Enable the web controls (`POST /control`) for this run: the web
    // front-end forwards to this socket and shows its buttons instead of
    // the foreground CLI notice. Done before binding so the socket file
    // existing implies the forwarding target is already configured.
    if let Some(web_state) = &session.web_state {
        let mut guard = web_state
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.control_socket = Some(paths.socket.clone());
    }
    ensure_not_running(paths)?;

    let listener = UnixListener::bind(&paths.socket)?;
    if let Err(error) = fs::write(&paths.pid_file, format!("{}\n", std::process::id())) {
        let _ = fs::remove_file(&paths.socket);
        return Err(error);
    }

    let result = run_loop(&listener, &mut session);

    // Persist the download queue while stopping, before dropping the
    // pid/socket files; a no-op when the session has no download dir.
    let persist_result = session.persist_downloads().map_err(io::Error::other);

    let _ = fs::remove_file(&paths.socket);
    let _ = fs::remove_file(&paths.pid_file);
    result.and(persist_result)
}

/// Request handed from a connection reader thread to the daemon main loop.
struct ControlRequest {
    line: String,
    reply: Sender<String>,
    written: mpsc::Receiver<()>,
}

/// Dedicated acceptor thread: drains pending connections immediately even
/// while the main loop is busy executing a command, and hands each connection
/// to a short-lived reader thread so a slow/idle client never blocks the main
/// loop or the accept queue.
fn spawn_acceptor(
    listener: &UnixListener,
    requests: Sender<ControlRequest>,
    stop: Arc<AtomicBool>,
) -> io::Result<thread::JoinHandle<()>> {
    let listener = listener.try_clone()?;
    listener.set_nonblocking(true)?;
    thread::Builder::new()
        .name("lphant-control-accept".to_string())
        .spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let requests = requests.clone();
                        let _ = thread::Builder::new()
                            .name("lphant-control-conn".to_string())
                            .spawn(move || handle_connection(stream, requests));
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        })
}

/// Reads one command line and writes the main loop's reply on its own thread.
fn handle_connection(mut stream: UnixStream, requests: Sender<ControlRequest>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(cloned) => cloned,
        Err(_) => return,
    });
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(0) | Err(_) => return,
        Ok(_) => {}
    }
    let trimmed = line.trim().to_string();
    let (reply_tx, reply_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    if requests
        .send(ControlRequest {
            line: trimmed,
            reply: reply_tx,
            written: done_rx,
        })
        .is_err()
    {
        return;
    }
    if let Ok(reply) = reply_rx.recv_timeout(Duration::from_secs(30)) {
        let _ = stream.write_all(reply.as_bytes());
        let _ = stream.flush();
    }
    let _ = done_tx.send(());
}

fn run_loop(listener: &UnixListener, session: &mut Session) -> io::Result<()> {
    let (request_tx, request_rx) = mpsc::channel::<ControlRequest>();
    let stop = Arc::new(AtomicBool::new(false));
    let acceptor = spawn_acceptor(listener, request_tx, Arc::clone(&stop))?;
    let result = run_events(&request_rx, session);
    stop.store(true, Ordering::SeqCst);
    let _ = acceptor.join();
    result
}

fn run_events(requests: &mpsc::Receiver<ControlRequest>, session: &mut Session) -> io::Result<()> {
    let mut last_tick = Instant::now();
    loop {
        if crate::signal::stop_requested() {
            break;
        }
        let mut should_exit = false;
        match requests.recv_timeout(Duration::from_millis(20)) {
            Ok(request) => {
                let trimmed = request.line.trim();
                let (reply, exit) = if trimmed == "shutdown" {
                    ("bye\n".to_string(), true)
                } else {
                    match parse(trimmed) {
                        Ok(Command::Exit) => ("bye\n".to_string(), true),
                        Ok(command) => (session.handle(command), false),
                        Err(error) => (format!("error: {error}\n"), false),
                    }
                };
                let _ = request.reply.send(reply);
                if exit {
                    // Wait for the connection thread to flush `bye` before
                    // shutting down so `--stop` always observes the reply.
                    let _ = request.written.recv_timeout(Duration::from_secs(2));
                    should_exit = true;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if last_tick.elapsed() >= Duration::from_millis(200) {
            session.tick();
            last_tick = Instant::now();
        }
        if should_exit {
            break;
        }
    }
    Ok(())
}

/// Sends one command line to the daemon at `socket` and reads its reply.
pub fn request(socket: &Path, line: &str) -> io::Result<String> {
    request_with_timeout(socket, line, Duration::from_secs(5))
}

/// Like [`request`] but with a caller-chosen reply timeout (MCP searches and
/// source lookups can legitimately exceed the normal 5 s control timeout).
pub fn request_with_timeout(socket: &Path, line: &str, timeout: Duration) -> io::Result<String> {
    lphant_core::control::request(socket, line, timeout)
}

/// Asks the daemon at `socket` to shut down.
pub fn stop_daemon(socket: &Path) -> io::Result<String> {
    request(socket, "shutdown")
}

/// Spawns the detached daemon child and waits until it is ready.
///
/// Returns the daemon pid once both the pid file and the socket exist.
/// Fails if another daemon already owns the socket, if the child exits
/// early, or if it is not ready within five seconds.
pub fn spawn_daemon(
    paths: &DaemonPaths,
    config: Option<&Path>,
    server_met: Option<&Path>,
) -> io::Result<u32> {
    spawn_daemon_with_download_dir(paths, config, server_met, None)
}

/// Like [`spawn_daemon`], forwarding `--download-dir` to the child so it
/// restores and persists the download queue there.
pub fn spawn_daemon_with_download_dir(
    paths: &DaemonPaths,
    config: Option<&Path>,
    server_met: Option<&Path>,
    download_dir: Option<&Path>,
) -> io::Result<u32> {
    spawn_daemon_with_services(
        paths,
        config,
        server_met,
        download_dir,
        &crate::session::ServiceConfig::default(),
    )
}

/// Like [`spawn_daemon_with_download_dir`], forwarding Kad/BitTorrent
/// service options to the child as well.
pub fn spawn_daemon_with_services(
    paths: &DaemonPaths,
    config: Option<&Path>,
    server_met: Option<&Path>,
    download_dir: Option<&Path>,
    services: &crate::session::ServiceConfig,
) -> io::Result<u32> {
    let dir = paths
        .dir()
        .map(Path::to_path_buf)
        .unwrap_or_else(default_daemon_dir);
    fs::create_dir_all(&dir)?;
    ensure_not_running(paths)?;

    let log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("daemon.log"))?;
    let log_err = log.try_clone()?;

    let exe = std::env::current_exe()?;
    let mut command = ProcessCommand::new(exe);
    command
        .arg("--daemon-serve")
        .arg("--daemon-dir")
        .arg(&dir)
        .arg("--pid-file")
        .arg(&paths.pid_file)
        .arg("--socket")
        .arg(&paths.socket)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err));
    if let Some(config) = config {
        command.arg("--config").arg(config);
    }
    if let Some(server_met) = server_met {
        command.arg("--server-met").arg(server_met);
    }
    if let Some(download_dir) = download_dir {
        command.arg("--download-dir").arg(download_dir);
    }
    if let Some(port) = services.kad_port {
        command.arg("--kad-port").arg(port.to_string());
    }
    if let Some(port) = services.bt_port {
        command.arg("--bt-port").arg(port.to_string());
    }
    if let Some(port) = services.hybrid_port {
        command.arg("--hybrid-port").arg(port.to_string());
    }
    if let Some(dir) = &services.bt_dir {
        command.arg("--bt-dir").arg(dir);
    }
    if let Some(port) = services.web_port {
        command.arg("--web-port").arg(port.to_string());
    }
    if let Some(password) = &services.web_password {
        command.arg("--web-password").arg(password);
    }
    if let Some(server) = services.ed2k_server {
        command.arg("--ed2k-server").arg(server.to_string());
    }

    let mut child = command.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait()? {
            return Err(io::Error::other(format!(
                "daemon child exited early: {status}"
            )));
        }
        if paths.socket.exists() && paths.pid_file.exists() {
            if let Ok(pid) = read_pid(paths) {
                return Ok(pid);
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "daemon did not become ready",
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use lphant_core::config::Config;
    use lphant_ed2k::{Download, UploadPeer};
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_temp_dir(tag: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("lphant-daemon-{tag}-{}-{n}", std::process::id()))
    }

    fn wait_for<F: Fn() -> bool>(what: &str, condition: F) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if condition() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out waiting for {what}");
    }

    fn session_with_upload() -> Session {
        let mut session = Session::new(Config::new("0.02"), Vec::new());
        session
            .uploads
            .enqueue(UploadPeer::new([1; 16], "peer-1", 1_000));
        session.uploads.grant_next();
        session.uploads.record_granted(&[1; 16], 250);
        session.credits.record_upload(250);
        session
    }

    #[test]
    fn serve_answers_commands_and_stops_on_shutdown() {
        let dir = unique_temp_dir("serve");
        let paths = DaemonPaths::in_dir(&dir);
        let socket = paths.socket.clone();
        let pid_file = paths.pid_file.clone();

        let server_paths = paths.clone();
        let server = std::thread::spawn(move || serve(session_with_upload(), &server_paths));

        wait_for("pid file and socket", || {
            pid_file.exists() && socket.exists()
        });
        assert_eq!(read_pid(&paths).unwrap(), std::process::id());

        // A second instance on the same paths is rejected while running.
        let second = serve(Session::new(Config::new("0.02"), Vec::new()), &paths);
        assert!(second.is_err());

        let uploads = request(&socket, "uploads").unwrap();
        assert!(
            uploads.contains(
                "|peer-1            |                                 |      250 B |      0KB/s|"
            ),
            "{uploads}"
        );

        let status = request(&socket, "status").unwrap();
        assert!(status.contains("Connected to: Not Connected"));
        assert!(status.contains("Uploaded:250"));

        let unknown = request(&socket, "download abc").unwrap();
        assert!(unknown.contains("error:"));

        let reply = stop_daemon(&socket).unwrap();
        assert_eq!(reply.trim(), "bye");

        server.join().unwrap().unwrap();
        assert!(!socket.exists());
        assert!(!pid_file.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serve_clears_stale_socket_from_dead_daemon() {
        let dir = unique_temp_dir("stale");
        let paths = DaemonPaths::in_dir(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(&paths.socket, b"stale").unwrap();
        fs::write(&paths.pid_file, "999999\n").unwrap();

        let server_paths = paths.clone();
        let server = std::thread::spawn(move || serve(session_with_upload(), &server_paths));
        wait_for("daemon ready after stale files", || {
            paths.socket.exists()
                && read_pid(&paths)
                    .map(|pid| pid == std::process::id())
                    .unwrap_or(false)
        });
        assert_eq!(read_pid(&paths).unwrap(), std::process::id());

        stop_daemon(&paths.socket).unwrap();
        server.join().unwrap().unwrap();
        assert!(!paths.socket.exists());
        assert!(!paths.pid_file.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    fn http_request(address: std::net::SocketAddr, method: &str, path: &str, body: &str) -> String {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(address).unwrap();
        let mut request =
            format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
        if !body.is_empty() {
            request.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
            request.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        request.push_str("\r\n");
        request.push_str(body);
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn serve_enables_web_control_forwarding() {
        let dir = unique_temp_dir("webcontrol");
        let paths = DaemonPaths::in_dir(&dir);

        let mut session = session_with_upload();
        session
            .downloads
            .add(Download::new([0xAB; 16], 100, vec![]));
        session.start_web(0, None).unwrap();
        let web_addr = session.web_addr.unwrap();

        let server_paths = paths.clone();
        let socket = paths.socket.clone();
        let server = std::thread::spawn(move || serve(session, &server_paths));
        wait_for("daemon socket", || socket.exists());

        // Serving over the daemon socket switches the web UI from the
        // foreground CLI notice to the `/control` buttons.
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut page = String::new();
        while Instant::now() < deadline {
            page = http_request(web_addr, "GET", "/downloads", "");
            if page.contains("action=\"/control\"") {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            page.contains("<form method=\"post\" action=\"/control\""),
            "{page}"
        );
        assert!(!page.contains("only available in daemon mode"), "{page}");

        // A web POST is forwarded to the daemon (a 302 back to Downloads);
        // without the socket wiring it would be a 503 foreground notice.
        let response = http_request(
            web_addr,
            "POST",
            "/control",
            "action=cancel&index=0&return_to=%2Fdownloads",
        );
        assert!(response.starts_with("HTTP/1.1 302 Found"), "{response}");
        assert!(response.contains("Location: /downloads"), "{response}");

        stop_daemon(&paths.socket).unwrap();
        server.join().unwrap().unwrap();
        assert!(!paths.socket.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serve_handles_concurrent_clients() {
        let dir = unique_temp_dir("concurrent");
        let paths = DaemonPaths::in_dir(&dir);
        let socket = paths.socket.clone();
        let pid_file = paths.pid_file.clone();
        let server_paths = paths.clone();
        let server = std::thread::spawn(move || serve(session_with_upload(), &server_paths));
        wait_for("daemon socket", || socket.exists() && pid_file.exists());

        let mut clients = Vec::new();
        for _ in 0..16 {
            let socket = socket.clone();
            clients.push(std::thread::spawn(move || {
                request_with_timeout(&socket, "status", Duration::from_secs(5))
            }));
        }
        for client in clients {
            let reply = client.join().unwrap().expect("concurrent client reply");
            assert!(reply.contains("Connected to: Not Connected"), "{reply}");
        }

        stop_daemon(&paths.socket).unwrap();
        server.join().unwrap().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serve_does_not_block_on_idle_client() {
        let dir = unique_temp_dir("idle");
        let paths = DaemonPaths::in_dir(&dir);
        let socket = paths.socket.clone();
        let server_paths = paths.clone();
        let server = std::thread::spawn(move || serve(session_with_upload(), &server_paths));
        wait_for("daemon socket", || socket.exists());

        // A client that connects but never sends a command must not stall
        // the daemon main loop or other control/MCP clients.
        let idle = UnixStream::connect(&socket).unwrap();
        std::thread::sleep(Duration::from_millis(80));

        let reply = request_with_timeout(&socket, "status", Duration::from_millis(1500))
            .expect("status should not be blocked by idle client");
        assert!(reply.contains("Connected to: Not Connected"), "{reply}");
        drop(idle);

        stop_daemon(&paths.socket).unwrap();
        server.join().unwrap().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
