//! Entry point for the `moonln` command. All logic lives in the library so it can
//! be tested without spawning a process; this file only owns the process boundary.

use std::io;
use std::process::ExitCode;

use moonln_cli::{execute, parse, EXIT_USAGE, USAGE};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let command = match parse(&args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            return ExitCode::from(EXIT_USAGE);
        }
    };

    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();

    ExitCode::from(execute(&command, &mut out, &mut err))
}
