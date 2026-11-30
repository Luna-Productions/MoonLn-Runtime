//! Entry point for the `moonln` command. All logic lives in the library so it can
//! be tested without spawning a process; this file only owns the process boundary.

use std::io;
use std::process::ExitCode;

use moonln_cli::{execute, parse, EXIT_USAGE, USAGE};

fn main() -> ExitCode {
    // `env::args()` panics on an argument that is not valid UTF-8, and a panic is
    // exit code 101, which the contract in USAGE does not allow. A path that
    // cannot be represented is a usage error, reported like any other.
    let mut args = Vec::new();
    for (position, argument) in std::env::args_os().skip(1).enumerate() {
        match argument.into_string() {
            Ok(text) => args.push(text),
            Err(argument) => {
                eprintln!(
                    "error: argument {} is not valid UTF-8: {}\n\n{USAGE}",
                    position + 1,
                    argument.to_string_lossy()
                );
                return ExitCode::from(EXIT_USAGE);
            }
        }
    }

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
