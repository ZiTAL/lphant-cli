//! lphant-cli — native console client for the Lphant 3.51 kernel.
//!
//! The kernel is a Dotfuscated .NET 2.0 assembly, so the native CLI supervises
//! the Mono host (`lphantCli.exe`) over pipes:
//!
//!   * raw byte forwarding keeps the kernel prompt (`lphant> `) and ANSI output,
//!   * a stdin thread plus a channel makes SIGINT/SIGTERM interruptible,
//!   * `--exec` runs commands non-interactively and always appends `exit`,
//!   * on shutdown the CLI asks the kernel for a clean exit so `CloseKernel`
//!     saves config.xml/known.met instead of killing the process.
//!
//! Host commands (`version`, `web on/off/status/url/open`) are implemented by
//! the Mono host; the native CLI forwards them, owns the terminal, timeouts and
//! exit codes.

use std::env;
use std::ffi::OsString;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");

static STOP: AtomicBool = AtomicBool::new(false);
static SIGNAL_COUNT: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(_sig: i32) {
    let count = SIGNAL_COUNT.fetch_add(1, Ordering::SeqCst) + 1;
    STOP.store(true, Ordering::SeqCst);
    if count > 1 {
        std::process::exit(130);
    }
}

extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
    fn kill(pid: i32, sig: i32) -> i32;
}

fn install_signal_handlers() {
    // SIGINT=2, SIGHUP=1, SIGTERM=15
    unsafe {
        signal(2, on_signal as *const () as usize);
        signal(1, on_signal as *const () as usize);
        signal(15, on_signal as *const () as usize);
    }
}

struct Options {
    host: Option<PathBuf>,
    mono: Option<PathBuf>,
    kernel: Option<PathBuf>,
    exec: Vec<String>,
    forward: Vec<OsString>,
    quiet: bool,
}

fn usage() {
    println!("lphant-cli {VERSION} — Lphant 3.51 console client");
    println!();
    println!("usage: lphant-cli [--host PATH] [--mono PATH] [--kernel PATH]");
    println!("                   [-e|--exec CMD]... [--quiet] [host args...]");
    println!();
    println!("  --host PATH    lphantCli.exe (default: $LPHANT_HOST, ./bin/, ./build/)");
    println!("  --mono PATH    mono binary (default: $LPHANT_MONO, ./runtime/bin/mono, $PATH)");
    println!("  --kernel PATH  kernel directory with eLePhant.dll");
    println!("  -e, --exec CMD run CMD, then exit (repeatable)");
    println!("  --quiet        hide the startup line");
    println!("  --version      print version and exit");
    println!();
    println!("Anything else is passed to the host (e.g. --api-check, --discover).");
    println!();
    println!("Host commands: version, web [status|on [port]|off|url|open],");
    println!("plus the kernel commands: help, status, files, servers, uploads,");
    println!("setconfig, setpass, search, addlink, exit.");
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        host: None,
        mono: None,
        kernel: None,
        exec: Vec::new(),
        forward: Vec::new(),
        quiet: false,
    };

    let mut args = env::args_os().skip(1).peekable();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().to_string();
        match text.as_str() {
            "--version" | "-V" => {
                println!("lphant-cli {VERSION}");
                std::process::exit(0);
            }
            "--help" | "-h" => {
                usage();
                std::process::exit(0);
            }
            "--host" => {
                opts.host = Some(PathBuf::from(require_value(&mut args, "--host")?));
            }
            "--mono" => {
                opts.mono = Some(PathBuf::from(require_value(&mut args, "--mono")?));
            }
            "--kernel" => {
                opts.kernel = Some(PathBuf::from(require_value(&mut args, "--kernel")?));
            }
            "-e" | "--exec" => {
                opts.exec.push(
                    require_value(&mut args, "--exec")?
                        .to_string_lossy()
                        .to_string(),
                );
            }
            "--quiet" => opts.quiet = true,
            _ => opts.forward.push(arg),
        }
    }

    Ok(opts)
}

fn require_value(
    args: &mut impl Iterator<Item = OsString>,
    name: &str,
) -> Result<OsString, String> {
    args.next()
        .ok_or_else(|| format!("{name} requires a value"))
}

fn exe_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn find_host(opts: &Options) -> Result<PathBuf, String> {
    if let Some(path) = &opts.host {
        return Ok(path.clone());
    }
    if let Some(value) = env::var_os("LPHANT_HOST") {
        return Ok(PathBuf::from(value));
    }

    let dir = exe_dir();
    let candidates = [
        dir.join("bin/lphantCli.exe"),
        dir.join("lphantCli.exe"),
        dir.join("../build/lphantCli.exe"),
        dir.join("../../../build/lphantCli.exe"),
        PathBuf::from("build/lphantCli.exe"),
        PathBuf::from("bin/lphantCli.exe"),
    ];
    for candidate in candidates {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    Err("cannot find lphantCli.exe (use --host or $LPHANT_HOST)".to_string())
}

fn find_mono(opts: &Options, host: &Path) -> Result<PathBuf, String> {
    if let Some(path) = &opts.mono {
        return Ok(path.clone());
    }
    if let Some(value) = env::var_os("LPHANT_MONO") {
        return Ok(PathBuf::from(value));
    }

    // Distribution layout: runtime/ next to the host's parent directory.
    if let Some(root) = host.parent().and_then(Path::parent) {
        let bundled = root.join("runtime/bin/mono");
        if bundled.is_file() {
            return Ok(bundled);
        }
    }
    let dir = exe_dir();
    let bundled = dir.join("runtime/bin/mono");
    if bundled.is_file() {
        return Ok(bundled);
    }
    // Development tree: rust/target/release -> ../../../toolchain/...
    let dev = dir.join("../../../toolchain/monosys/usr/bin/mono");
    if dev.is_file() {
        return Ok(dev);
    }
    let dev = PathBuf::from("toolchain/monosys/usr/bin/mono");
    if dev.is_file() {
        return Ok(dev);
    }

    // PATH lookup without extra crates.
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join("mono");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    Err("cannot find mono (use --mono, $LPHANT_MONO or the bundled runtime)".to_string())
}

fn canonical_kernel(host: &Path) -> Option<PathBuf> {
    let dir = host.parent()?;
    let kernel = dir.join("kernel");
    if kernel.join("eLePhant.dll").is_file() {
        return Some(kernel);
    }
    None
}

fn spawn_host(
    mono: &Path,
    host: &Path,
    kernel: Option<&Path>,
    forward: &[OsString],
) -> Result<Child, String> {
    let mut cmd = Command::new(mono);
    cmd.arg(host);
    if let Some(kernel) = kernel {
        cmd.arg("--kernel").arg(kernel);
    }
    cmd.args(forward);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    cmd.spawn()
        .map_err(|error| format!("cannot start {}: {error}", mono.display()))
}

fn pump<R: Read + Send + 'static>(reader: R, to_stderr: bool) {
    thread::spawn(move || {
        let mut reader = reader;
        let mut buffer = [0u8; 4096];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let result = if to_stderr {
                        let mut out = io::stderr();
                        out.write_all(&buffer[..n]).and_then(|_| out.flush())
                    } else {
                        let mut out = io::stdout();
                        out.write_all(&buffer[..n]).and_then(|_| out.flush())
                    };
                    if result.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
}

fn write_line(child_stdin: &mut Option<std::process::ChildStdin>, line: &str) -> io::Result<()> {
    if let Some(stdin) = child_stdin {
        stdin.write_all(line.as_bytes())?;
        if !line.ends_with('\n') {
            stdin.write_all(b"\n")?;
        }
        stdin.flush()?;
    }
    Ok(())
}

fn terminate(child: &mut Child, stdin: &mut Option<std::process::ChildStdin>, grace: Duration) -> Option<ExitStatus> {
    let _ = write_line(stdin, "exit");
    let _ = stdin.take();

    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(_) => break,
        }
    }

    unsafe {
        kill(child.id() as i32, 15);
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(_) => break,
        }
    }
    unsafe {
        kill(child.id() as i32, 9);
    }
    child.wait().ok()
}

fn interactive(child: &mut Child, stdin: &mut Option<std::process::ChildStdin>) -> i32 {
    let (tx, rx) = mpsc::channel::<Option<String>>();
    thread::spawn(move || {
        let stdin = io::stdin();
        let mut line = String::new();
        loop {
            line.clear();
            match stdin.lock().read_line(&mut line) {
                Ok(0) => {
                    let _ = tx.send(None);
                    break;
                }
                Ok(_) => {
                    if tx.send(Some(line.clone())).is_err() {
                        break;
                    }
                }
                Err(_) => {
                    let _ = tx.send(None);
                    break;
                }
            }
        }
    });

    loop {
        if STOP.load(Ordering::SeqCst) {
            break;
        }
        if let Ok(Some(status)) = child.try_wait() {
            return status.code().unwrap_or(1);
        }
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(Some(line)) => {
                if write_line(stdin, &line).is_err() {
                    break;
                }
            }
            Ok(None) => break,          // stdin EOF
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let status = terminate(child, stdin, Duration::from_secs(10));
    match status {
        Some(status) if status.success() => 0,
        Some(status) => status.code().unwrap_or(1),
        None => 1,
    }
}

fn run_commands(child: &mut Child, stdin: &mut Option<std::process::ChildStdin>, commands: &[String]) -> i32 {
    for command in commands {
        if write_line(stdin, command).is_err() {
            break;
        }
    }
    let _ = write_line(stdin, "exit");

    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return if status.success() {
                0
            } else {
                status.code().unwrap_or(1)
            };
        }
        if STOP.load(Ordering::SeqCst) || Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }

    let status = terminate(child, stdin, Duration::from_secs(10));
    match status {
        Some(status) if status.success() => 0,
        Some(status) => status.code().unwrap_or(1),
        None => 1,
    }
}

fn main() {
    install_signal_handlers();

    let opts = match parse_args() {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("lphant-cli: {error}");
            std::process::exit(2);
        }
    };

    let host = match find_host(&opts) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("lphant-cli: {error}");
            std::process::exit(2);
        }
    };
    let mono = match find_mono(&opts, &host) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("lphant-cli: {error}");
            std::process::exit(2);
        }
    };
    let kernel = opts
        .kernel
        .clone()
        .or_else(|| canonical_kernel(&host));

    if !opts.quiet {
        eprintln!(
            "lphant-cli {VERSION}: {} (mono {})",
            host.display(),
            mono.display()
        );
    }

    let mut child = match spawn_host(&mono, &host, kernel.as_deref(), &opts.forward) {
        Ok(child) => child,
        Err(error) => {
            eprintln!("lphant-cli: {error}");
            std::process::exit(1);
        }
    };

    if let Some(stdout) = child.stdout.take() {
        pump(stdout, false);
    }
    if let Some(stderr) = child.stderr.take() {
        pump(stderr, true);
    }
    let mut stdin = child.stdin.take();

    let code = if opts.exec.is_empty() {
        interactive(&mut child, &mut stdin)
    } else {
        run_commands(&mut child, &mut stdin, &opts.exec)
    };

    if STOP.load(Ordering::SeqCst) {
        std::process::exit(130);
    }
    std::process::exit(code);
}
