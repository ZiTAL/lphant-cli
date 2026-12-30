//! Minimal engine CLI.
//!
//! Wires the 1.09 command grammar to the local session (`config.xml`,
//! `server.met`, status). Network commands are reported as not implemented
//! until the connection layer is integrated.
//!
//! Foreground (default) reads commands from stdin. `--daemon` detaches a
//! child process that serves the same session over a Unix control socket
//! (pid file + socket under `--daemon-dir`, see `daemon` module);
//! `--stop` asks it to shut down.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use lphant_cli_engine::{
    default_config_path, default_daemon_dir, ensure_config_file, parse, serve,
    spawn_daemon_with_services, stop_daemon, Command, DaemonPaths, ServiceConfig, Session,
};

fn main() {
    let mut config = None;
    let mut server_met = None;
    let mut download_dir = None;
    let mut daemon_dir = None;
    let mut pid_file = None;
    let mut socket = None;
    let mut kad_port = None;
    let mut bt_port = None;
    let mut hybrid_port = None;
    let mut bt_dir = None;
    let mut web_port = None;
    let mut web_password = None;
    let mut ed2k_server = None;
    let mut daemon = false;
    let mut daemon_serve = false;
    let mut stop = false;
    let mut mcp = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => config = args.next().map(PathBuf::from),
            "--server-met" => server_met = args.next().map(PathBuf::from),
            "--download-dir" => download_dir = args.next().map(PathBuf::from),
            "--daemon-dir" => daemon_dir = args.next().map(PathBuf::from),
            "--pid-file" => pid_file = args.next().map(PathBuf::from),
            "--socket" => socket = args.next().map(PathBuf::from),
            "--kad-port" => kad_port = Some(parse_port(&mut args, "--kad-port")),
            "--bt-port" => bt_port = Some(parse_port(&mut args, "--bt-port")),
            "--hybrid-port" => hybrid_port = Some(parse_port(&mut args, "--hybrid-port")),
            "--bt-dir" => bt_dir = args.next().map(PathBuf::from),
            "--web-port" => web_port = Some(parse_port(&mut args, "--web-port")),
            "--web-password" => web_password = args.next(),
            "--ed2k-server" => ed2k_server = Some(parse_socket_addr(&mut args, "--ed2k-server")),
            "--daemon" => daemon = true,
            "--foreground" => {}
            "--daemon-serve" => daemon_serve = true,
            "--stop" => stop = true,
            "--mcp" => mcp = true,
            "--version" => {
                println!("lphant-engine {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                print_usage();
                return;
            }
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                std::process::exit(2);
            }
        }
    }

    let paths = daemon_paths(daemon_dir, pid_file, socket);

    if mcp {
        if let Err(error) = lphant_cli_engine::mcp::run_stdio(paths.socket) {
            eprintln!("mcp: {error}");
            std::process::exit(1);
        }
        return;
    }
    let services = ServiceConfig {
        kad_port,
        bt_port,
        hybrid_port,
        bt_dir,
        web_port,
        web_password,
        ed2k_server,
        enable_port_forwarding: true,
    };

    if stop {
        match stop_daemon(&paths.socket) {
            Ok(_) => println!("daemon stopped"),
            Err(error) => {
                eprintln!("stop daemon: {error}");
                std::process::exit(1);
            }
        }
        return;
    }

    // Always run with a config file: explicit `--config`, otherwise the
    // persistent XDG path. Create it with defaults when missing.
    let config = Some(config.unwrap_or_else(default_config_path));
    if let Some(path) = config.as_deref() {
        if let Err(error) = ensure_config_file(path) {
            eprintln!("config: {error}");
            std::process::exit(1);
        }
    }

    if daemon_serve {
        lphant_cli_engine::signal::install();
        let session = Session::load_with_services(
            config.as_deref(),
            server_met.as_deref(),
            download_dir.as_deref(),
            &services,
        );
        if let Some(error) = &session.config_error {
            eprintln!("config: {error}");
            std::process::exit(1);
        }
        announce_web(&session);
        if let Err(error) = serve(session, &paths) {
            eprintln!("daemon: {error}");
            std::process::exit(1);
        }
        return;
    }

    if daemon {
        match spawn_daemon_with_services(
            &paths,
            config.as_deref(),
            server_met.as_deref(),
            download_dir.as_deref(),
            &services,
        ) {
            Ok(pid) => {
                println!(
                    "daemon started pid={pid} socket={} pid_file={}",
                    paths.socket.display(),
                    paths.pid_file.display()
                );
            }
            Err(error) => {
                eprintln!("start daemon: {error}");
                std::process::exit(1);
            }
        }
        return;
    }

    lphant_cli_engine::signal::install();
    run_foreground(
        config.as_deref(),
        server_met.as_deref(),
        download_dir.as_deref(),
        &services,
    );
}

fn daemon_paths(
    daemon_dir: Option<PathBuf>,
    pid_file: Option<PathBuf>,
    socket: Option<PathBuf>,
) -> DaemonPaths {
    let dir = daemon_dir.unwrap_or_else(default_daemon_dir);
    let mut paths = DaemonPaths::in_dir(&dir);
    if let Some(pid_file) = pid_file {
        paths.pid_file = pid_file;
    }
    if let Some(socket) = socket {
        paths.socket = socket;
    }
    paths
}

fn run_foreground(
    config: Option<&std::path::Path>,
    server_met: Option<&std::path::Path>,
    download_dir: Option<&std::path::Path>,
    services: &ServiceConfig,
) {
    let mut session = Session::load_with_services(config, server_met, download_dir, services);
    if let Some(error) = &session.config_error {
        eprintln!("config: {error}");
        std::process::exit(1);
    }
    announce_web(&session);
    let mut stdout = io::stdout();

    // Read stdin on its own thread so the loop can also drain commands
    // queued by the web UI (`POST /control`) while waiting for input.
    let (lines, input) = mpsc::channel();
    std::thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            if lines.send(line).is_err() {
                break;
            }
        }
    });

    'repl: loop {
        if lphant_cli_engine::signal::stop_requested() {
            break 'repl;
        }
        let mut exit = false;
        match input.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(line)) => {
                let command = match parse(&line) {
                    Ok(command) => command,
                    Err(error) => {
                        let _ = writeln!(stdout, "error: {error}");
                        let _ = stdout.flush();
                        continue;
                    }
                };
                if command == Command::Exit {
                    exit = true;
                } else {
                    let output = session.handle(command);
                    let _ = stdout.write_all(output.as_bytes());
                    let _ = stdout.flush();
                }
            }
            Ok(Err(_)) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        session.tick();

        for command in session.take_web_commands() {
            match parse(&command) {
                Ok(Command::Exit) => {}
                Ok(command) => {
                    let output = session.handle(command);
                    let _ = stdout.write_all(output.as_bytes());
                    let _ = stdout.flush();
                }
                Err(error) => {
                    let _ = writeln!(stdout, "web control: {error}");
                    let _ = stdout.flush();
                }
            }
        }
        session.finish_web_commands();

        if exit {
            break 'repl;
        }
    }

    if let Err(error) = session.persist_downloads() {
        eprintln!("save downloads: {error}");
    }
}

fn parse_socket_addr(args: &mut impl Iterator<Item = String>, flag: &str) -> std::net::SocketAddr {
    let value = args.next().unwrap_or_else(|| {
        eprintln!("{flag} requires an address (ip:port)");
        std::process::exit(2);
    });
    value.parse().unwrap_or_else(|_| {
        eprintln!("{flag}: invalid address: {value}");
        std::process::exit(2);
    })
}

fn announce_web(session: &Session) {
    if let Some(addr) = session.web_addr {
        eprintln!("web: http://{addr}");
    }
    if let Some(error) = &session.web_error {
        eprintln!("web: {error}");
    }
}

fn parse_port(args: &mut impl Iterator<Item = String>, flag: &str) -> u16 {
    let value = args.next().unwrap_or_else(|| {
        eprintln!("{flag} requires a port");
        std::process::exit(2);
    });
    value.parse().unwrap_or_else(|_| {
        eprintln!("{flag}: invalid port: {value}");
        std::process::exit(2);
    })
}

fn print_usage() {
    println!("usage: lphant-engine [--config PATH] [--server-met PATH] [--download-dir PATH] [--kad-port PORT] [--bt-port PORT] [--hybrid-port PORT] [--bt-dir PATH] [--web-port PORT] [--web-password PASS] [--ed2k-server IP:PORT] [--foreground|--daemon|--stop|--mcp] [--daemon-dir PATH]");
    println!();
    println!("  --config PATH      config.xml to load or create (default: $XDG_CONFIG_HOME/lphant/config.xml or ~/.config/lphant/config.xml)");
    println!("  --server-met PATH  server.met to load (optional)");
    println!("  --download-dir PATH  destination for completed eDonkey files; migrates legacy .part pairs here (optional)");
    println!("  --kad-port PORT    start the Kad UDP node on PORT (0 = random)");
    println!(
        "  --bt-port PORT     override BitTorrent listen port (default: config BTListenPort = 51413; 0 = outgoing only)"
    );
    println!(
        "  --hybrid-port PORT override hybrid seeding listener port (default: config HybridListenPort = 0 = ephemeral; keep it different from --bt-port)"
    );
    println!("  --bt-dir PATH      BitTorrent download folder (default: --download-dir or .)");
    println!("  --web-port PORT    serve the web UI on PORT (0 = random)");
    println!("  --web-password PASS  require this password for the web UI");
    println!("  --ed2k-server IP:PORT  keep an eDonkey server connection alive");
    println!("  --foreground       read commands from stdin (default)");
    println!("  --daemon           detach and serve the control socket");
    println!("  --stop             ask the running daemon to shut down");
    println!("  --mcp              serve MCP (stdio JSON-RPC) forwarding to the daemon socket");
    println!("  --daemon-dir PATH  pid file + socket directory (default: $XDG_RUNTIME_DIR/lphant-engine or temp dir)");
    println!();
    println!("Type 'help' for the command list, or send it to the daemon socket.");
}
