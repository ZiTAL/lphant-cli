//! Minimal parser REPL for the Lphant engine.
//!
//! It only parses commands for now; the engine services (downloads, servers,
//! web) will be wired in next.

use std::io::{self, BufRead, Write};

use lphant_cli_engine::{help_text, parse, Command};

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };

        match parse(&line) {
            Ok(Command::Exit) => break,
            Ok(Command::Empty) => {}
            Ok(Command::Help) => {
                let _ = stdout.write_all(help_text().as_bytes());
            }
            Ok(command) => {
                let _ = writeln!(stdout, "{command:?}");
            }
            Err(error) => {
                let _ = writeln!(stdout, "error: {error}");
            }
        }
        let _ = stdout.flush();
    }
}
