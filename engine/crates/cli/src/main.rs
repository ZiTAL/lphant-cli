//! Minimal engine CLI.
//!
//! Wires the 1.09 command grammar to the local session (`config.xml`,
//! `server.met`, status). Network commands are reported as not implemented
//! until the connection layer is integrated.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use lphant_cli_engine::{parse, Command, Session};

fn main() {
    let mut config = None;
    let mut server_met = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => config = args.next().map(PathBuf::from),
            "--server-met" => server_met = args.next().map(PathBuf::from),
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

    let mut session = Session::load(config.as_deref(), server_met.as_deref());
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };

        let command = match parse(&line) {
            Ok(command) => command,
            Err(error) => {
                let _ = writeln!(stdout, "error: {error}");
                let _ = stdout.flush();
                continue;
            }
        };

        if command == Command::Exit {
            break;
        }

        let output = session.handle(command);
        let _ = stdout.write_all(output.as_bytes());
        let _ = stdout.flush();
    }
}

fn print_usage() {
    println!("usage: lphant-engine [--config PATH] [--server-met PATH]");
    println!();
    println!("  --config PATH      config.xml to load (optional)");
    println!("  --server-met PATH  server.met to load (optional)");
    println!();
    println!("Type 'help' for the command list.");
}
