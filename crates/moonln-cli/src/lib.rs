//! The `moonln` command: run, verify and inspect a MoIR module.
//!
//! The CLI is a consumer of the same public API a Rust host uses, and it exists
//! for two reasons. Phase 2's exit criterion names it explicitly, and a tool a
//! human runs is the cheapest way to discover that an API is awkward to use: the
//! `inspect` command exists because a byte offset in a diagnostic is not enough to
//! debug a module.
//!
//! Nothing here is a second implementation of anything. Every command goes through
//! `moonln_core`, so the CLI cannot disagree with the ABI about what a valid module
//! is.
//!
//! ```
//! use moonln_cli::{execute, parse};
//!
//! let args = vec!["help".to_string()];
//! let command = parse(&args).expect("valid");
//! let mut out = Vec::new();
//! let mut err = Vec::new();
//! assert_eq!(execute(&command, &mut out, &mut err), moonln_cli::EXIT_OK);
//! assert!(String::from_utf8(out).unwrap().contains("usage"));
//! ```

use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use moonln_core::{verify, Context, Instr, Op, Program, DEFAULT_STEP_BUDGET};

/// The command succeeded.
pub const EXIT_OK: u8 = 0;
/// The module was rejected, trapped or ran out of budget.
pub const EXIT_FAILURE: u8 = 1;
/// The command line was wrong.
pub const EXIT_USAGE: u8 = 2;
/// A file could not be read or written.
pub const EXIT_IO: u8 = 3;

/// The help text, printed by `moonln help` and after a usage error.
pub const USAGE: &str = "\
usage: moonln <command> [options]

commands:
  run <file> [--budget <steps>]  verify and execute a module, printing its result
  verify <file>                  decode and verify a module without executing it
  inspect <file>                 print the instruction stream with byte offsets
  help                           print this text (also printed with no command)

exit codes:
  0 success   1 module failed   2 bad usage   3 unreadable file";

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Load, verify and execute a module.
    Run {
        /// Module image.
        file: PathBuf,
        /// Steps the module may execute.
        budget: u64,
    },
    /// Decode and verify a module without executing it.
    Verify {
        /// Module image.
        file: PathBuf,
    },
    /// Print the instruction stream.
    Inspect {
        /// Module image.
        file: PathBuf,
    },
    /// Print the usage text.
    Help,
}

/// A failure that carries the exit code it deserves.
struct Failure {
    code: u8,
    message: String,
}

impl Failure {
    fn guest(path: &Path, error: moonln_core::Error) -> Self {
        Self {
            code: EXIT_FAILURE,
            message: format!(
                "{}: {}: {} (ir offset {})",
                path.display(),
                error.status.name(),
                error.message,
                error.ir_offset
            ),
        }
    }

    fn io(path: &Path, error: &std::io::Error) -> Self {
        Self {
            code: EXIT_IO,
            message: format!("{}: {error}", path.display()),
        }
    }
}

/// Parses the arguments after the program name.
///
/// # Errors
///
/// Returns the message to print when the command line is not understood.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some(command) = args.first().map(String::as_str) else {
        return Ok(Command::Help);
    };

    match command {
        "help" | "--help" | "-h" => Ok(Command::Help),
        "run" => parse_run(&args[1..]),
        "verify" => Ok(Command::Verify {
            file: one_file(&args[1..], "verify")?,
        }),
        "inspect" => Ok(Command::Inspect {
            file: one_file(&args[1..], "inspect")?,
        }),
        other => Err(format!("unknown command `{other}`")),
    }
}

fn parse_run(args: &[String]) -> Result<Command, String> {
    let mut file = None;
    let mut budget = DEFAULT_STEP_BUDGET;
    let mut rest = args.iter();

    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--budget" => {
                let raw = rest.next().ok_or("--budget needs a step count")?;
                budget = raw
                    .parse::<u64>()
                    .map_err(|_| format!("--budget: `{raw}` is not a step count"))?;
                if budget == 0 {
                    return Err("--budget must be at least 1".to_string());
                }
            }
            option if option.starts_with('-') => {
                return Err(format!("unknown option `{option}`"));
            }
            name => {
                if file.is_some() {
                    return Err("run takes exactly one file".to_string());
                }
                file = Some(PathBuf::from(name));
            }
        }
    }

    Ok(Command::Run {
        file: file.ok_or("run needs a file")?,
        budget,
    })
}

fn one_file(args: &[String], command: &str) -> Result<PathBuf, String> {
    match args {
        [file] if !file.starts_with('-') => Ok(PathBuf::from(file)),
        [] => Err(format!("{command} needs a file")),
        [option, ..] if option.starts_with('-') => Err(format!("unknown option `{option}`")),
        _ => Err(format!("{command} takes exactly one file")),
    }
}

/// Runs a command, writing its output to `out` and any failure to `err`.
///
/// Returns the process exit code, so a caller does not have to classify failures
/// twice.
pub fn execute(command: &Command, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let result = match command {
        Command::Help => writeln!(out, "{USAGE}").map_err(|error| Failure {
            code: EXIT_IO,
            message: format!("cannot write to stdout: {error}"),
        }),
        Command::Verify { file } => verify_module(file).and_then(|report| {
            writeln!(out, "{report}").map_err(|error| Failure {
                code: EXIT_IO,
                message: format!("cannot write to stdout: {error}"),
            })
        }),
        Command::Run { file, budget } => run_module(file, *budget).and_then(|value| {
            writeln!(out, "{value}").map_err(|error| Failure {
                code: EXIT_IO,
                message: format!("cannot write to stdout: {error}"),
            })
        }),
        Command::Inspect { file } => inspect_module(file, out),
    };

    match result {
        Ok(()) => EXIT_OK,
        Err(failure) => {
            // A broken pipe on stderr has nowhere left to go; the exit code is the
            // report.
            let _ = writeln!(err, "error: {}", failure.message);
            failure.code
        }
    }
}

fn read_image(path: &Path) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|error| Failure::io(path, &error))
}

fn verify_module(path: &Path) -> Result<String, Failure> {
    let image = read_image(path)?;
    let program = Program::decode(&image).map_err(|error| Failure::guest(path, error))?;
    verify(&program).map_err(|error| Failure::guest(path, error))?;
    Ok(format!("ok: {} instruction(s)", program.instrs.len()))
}

fn run_module(path: &Path, budget: u64) -> Result<i64, Failure> {
    let image = read_image(path)?;
    let mut context = Context::new();
    let module = context
        .load(&image)
        .map_err(|error| Failure::guest(path, error))?;
    context
        .run_with_budget(module, budget)
        .map_err(|error| Failure::guest(path, error))
}

/// Prints the listing first and the diagnostic second, because a tool that shows
/// neither is useless and one that shows only the error hides the cause.
fn inspect_module(path: &Path, out: &mut dyn Write) -> Result<(), Failure> {
    let image = read_image(path)?;
    let program = Program::decode(&image).map_err(|error| Failure::guest(path, error))?;

    let mut listing = String::new();
    for instr in &program.instrs {
        writeln!(listing, "{}", format_instr(instr)).expect("writing to a String cannot fail");
    }
    out.write_all(listing.as_bytes()).map_err(|error| Failure {
        code: EXIT_IO,
        message: format!("cannot write to stdout: {error}"),
    })?;

    verify(&program).map_err(|error| Failure::guest(path, error))
}

fn format_instr(instr: &Instr) -> String {
    match instr.op {
        Op::Const(value) => format!("{:>6}  const {value}", instr.offset),
        op => format!("{:>6}  {}", instr.offset, op.mnemonic()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        execute, format_instr, parse, Command, EXIT_FAILURE, EXIT_IO, EXIT_OK, EXIT_USAGE,
    };
    use moonln_core::{encode, Instr, Op};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn no_arguments_prints_help() {
        assert_eq!(parse(&[]), Ok(Command::Help));
        assert_eq!(parse(&args(&["help"])), Ok(Command::Help));
        assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
    }

    #[test]
    fn run_parses_an_optional_budget() {
        assert_eq!(
            parse(&args(&["run", "m.moir"])),
            Ok(Command::Run {
                file: PathBuf::from("m.moir"),
                budget: moonln_core::DEFAULT_STEP_BUDGET,
            })
        );
        assert_eq!(
            parse(&args(&["run", "m.moir", "--budget", "10"])),
            Ok(Command::Run {
                file: PathBuf::from("m.moir"),
                budget: 10,
            })
        );
    }

    #[test]
    fn bad_command_lines_are_rejected() {
        for bad in [
            vec!["explode"],
            vec!["run"],
            vec!["run", "a", "b"],
            vec!["run", "a", "--budget"],
            vec!["run", "a", "--budget", "0"],
            vec!["run", "a", "--budget", "many"],
            vec!["run", "a", "--loud"],
            vec!["verify"],
            vec!["verify", "a", "b"],
            vec!["inspect", "--fast", "a"],
        ] {
            assert!(parse(&args(&bad)).is_err(), "accepted {bad:?}");
        }
    }

    #[test]
    fn help_exits_zero_and_mentions_usage() {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(&Command::Help, &mut out, &mut err);
        assert_eq!(code, EXIT_OK);
        assert!(String::from_utf8(out).unwrap().contains("usage: moonln"));
        assert!(err.is_empty());
    }

    #[test]
    fn missing_file_is_an_io_failure() {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(
            &Command::Verify {
                file: PathBuf::from("/nonexistent/moonln-module.moir"),
            },
            &mut out,
            &mut err,
        );
        assert_eq!(code, EXIT_IO);
        assert!(String::from_utf8(err).unwrap().contains("error:"));
    }

    #[test]
    fn a_usage_error_is_reported_by_the_caller() {
        let error = parse(&args(&["run"])).unwrap_err();
        assert!(error.contains("needs a file"));
        assert_ne!(EXIT_USAGE, EXIT_OK);
    }

    #[test]
    fn instructions_format_with_offsets_and_operands() {
        assert_eq!(
            format_instr(&Instr {
                op: Op::Const(-7),
                offset: 12,
            }),
            "    12  const -7"
        );
        assert_eq!(
            format_instr(&Instr {
                op: Op::Ret,
                offset: 21,
            }),
            "    21  ret"
        );
    }

    #[test]
    fn encode_round_trips_through_the_listing() {
        let image = encode(&[Op::Const(2), Op::Const(3), Op::Mul, Op::Ret]);
        assert_eq!(image.len(), 12 + 9 + 9 + 1 + 1);
        let program = moonln_core::Program::decode(&image).expect("decodes");
        assert_eq!(program.instrs.len(), 4);
        assert_eq!(format_instr(&program.instrs[2]), "    30  mul");
    }

    #[test]
    fn a_rejected_module_exits_one_and_names_the_status() {
        // `add` on an empty stack: decodes, does not verify.
        let image = encode(&[Op::Add, Op::Ret]);
        let path = write_temp("rejected", &image);
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(&Command::Verify { file: path.clone() }, &mut out, &mut err);
        let message = String::from_utf8(err).unwrap();
        assert_eq!(code, EXIT_FAILURE);
        assert!(message.contains("moonln_e_verify"), "{message}");
        assert!(message.contains("ir offset 12"), "{message}");
        cleanup(&path);
    }

    fn write_temp(name: &str, bytes: &[u8]) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("moonln-cli-{}-{name}.moir", std::process::id()));
        std::fs::write(&path, bytes).expect("temp file");
        path
    }

    fn cleanup(path: &PathBuf) {
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn run_prints_the_result_and_inspect_prints_the_stream() {
        let image = encode(&[
            Op::Const(2),
            Op::Const(3),
            Op::Add,
            Op::Const(4),
            Op::Mul,
            Op::Ret,
        ]);
        let path = write_temp("runs", &image);

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(
            &Command::Run {
                file: path.clone(),
                budget: moonln_core::DEFAULT_STEP_BUDGET,
            },
            &mut out,
            &mut err,
        );
        assert_eq!(code, EXIT_OK, "{}", String::from_utf8_lossy(&err));
        assert_eq!(String::from_utf8(out).unwrap(), "20\n");

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(&Command::Inspect { file: path.clone() }, &mut out, &mut err);
        assert_eq!(code, EXIT_OK);
        let listing = String::from_utf8(out).unwrap();
        assert_eq!(
            listing,
            "    12  const 2\n    21  const 3\n    30  add\n    31  const 4\n    40  mul\n    41  ret\n"
        );
        cleanup(&path);
    }

    #[test]
    fn a_trap_exits_one_and_names_the_status() {
        let image = encode(&[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]);
        let path = write_temp("trap", &image);
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(
            &Command::Run {
                file: path.clone(),
                budget: moonln_core::DEFAULT_STEP_BUDGET,
            },
            &mut out,
            &mut err,
        );
        let message = String::from_utf8(err).unwrap();
        assert_eq!(code, EXIT_FAILURE);
        assert!(message.contains("moonln_e_trap"), "{message}");
        cleanup(&path);
    }

    #[test]
    fn inspect_reports_an_invalid_module_after_listing_it() {
        let image = encode(&[Op::Const(1), Op::Ret, Op::Ret]);
        let path = write_temp("invalid", &image);
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(&Command::Inspect { file: path.clone() }, &mut out, &mut err);
        assert_eq!(code, EXIT_FAILURE);
        assert!(String::from_utf8(out).unwrap().contains("ret"));
        assert!(String::from_utf8(err).unwrap().contains("moonln_e_verify"));
        cleanup(&path);
    }

    #[test]
    fn a_garbage_file_is_reported_as_a_verification_failure() {
        let path = write_temp("garbage", b"not a module at all");
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute(&Command::Verify { file: path.clone() }, &mut out, &mut err);
        assert_eq!(code, EXIT_FAILURE);
        assert!(String::from_utf8(err).unwrap().contains("bad magic"));
        cleanup(&path);
    }
}
