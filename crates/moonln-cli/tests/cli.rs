//! Process-level tests: the exit codes and the streams, which the library tests
//! cannot observe. Everything here runs the real binary.

use std::path::PathBuf;
use std::process::{Command, Output};

fn moonln(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_moonln"))
        .args(args)
        .output()
        .expect("the binary runs")
}

fn temp_image(name: &str, bytes: &[u8]) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("moonln-cli-it-{}-{name}.moir", std::process::id()));
    std::fs::write(&path, bytes).expect("temp file");
    path
}

#[test]
fn no_arguments_prints_help_and_succeeds() {
    // Asking what the tool does is not an error. A missing file after `run` is.
    let output = moonln(&[]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8(output.stdout)
        .expect("utf-8")
        .contains("usage: moonln"));
}

#[test]
fn an_incomplete_command_is_a_usage_error_on_stderr() {
    let output = moonln(&["run"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    assert!(stderr.contains("error: run needs a file"), "{stderr}");
    assert!(stderr.contains("usage: moonln"), "{stderr}");
}

#[test]
fn help_is_success_on_stdout() {
    let output = moonln(&["help"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8(output.stdout)
        .expect("utf-8")
        .contains("usage: moonln"));
}

#[test]
fn run_prints_the_value_and_exits_zero() {
    // (2 + 3) * 4 = 20
    let image = [
        b'M', b'L', b'I', b'R', 0, 0, 0, 0, 6, 0, 0, 0, // header
        0x01, 2, 0, 0, 0, 0, 0, 0, 0, // const 2
        0x01, 3, 0, 0, 0, 0, 0, 0, 0,    // const 3
        0x02, // add
        0x01, 4, 0, 0, 0, 0, 0, 0, 0,    // const 4
        0x04, // mul
        0x08, // ret
    ];
    let path = temp_image("runs", &image);

    let output = moonln(&["run", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).expect("utf-8"), "20\n");

    let output = moonln(&["verify", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8(output.stdout)
        .expect("utf-8")
        .contains("ok: 6 instruction(s)"));

    let output = moonln(&["inspect", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(0));
    let listing = String::from_utf8(output.stdout).expect("utf-8");
    assert!(listing.starts_with("    12  const 2\n"), "{listing}");
    assert!(listing.ends_with("    41  ret\n"), "{listing}");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn an_exhausted_budget_exits_one() {
    // const 1; ret with a budget of zero is rejected by the parser, so use one step
    // for a program that needs two.
    let image = [
        b'M', b'L', b'I', b'R', 0, 0, 0, 0, 2, 0, 0, 0, // header
        0x01, 1, 0, 0, 0, 0, 0, 0, 0,    // const 1
        0x08, // ret
    ];
    let path = temp_image("budget", &image);

    let output = moonln(&["run", path.to_str().expect("utf-8 path"), "--budget", "1"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(String::from_utf8(output.stderr)
        .expect("utf-8")
        .contains("moonln_e_budget_exceeded"));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_missing_file_exits_three() {
    let output = moonln(&["verify", "/nonexistent/moonln-module.moir"]);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
}

#[cfg(unix)]
#[test]
fn a_non_utf8_argument_is_a_usage_error_not_a_panic() {
    // `std::env::args()` would panic here, and a panic exits 101 — a code the
    // contract does not define. The tool must classify it like any other bad
    // command line.
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let output = Command::new(env!("CARGO_BIN_EXE_moonln"))
        .arg(OsStr::from_bytes(b"run"))
        .arg(OsStr::from_bytes(b"\xff\xfe.moir"))
        .output()
        .expect("the binary runs");

    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("not valid UTF-8"), "{stderr}");
    assert!(stderr.contains("usage: moonln"), "{stderr}");
}

// ------------------------------------------------------------------------------
// The rest of the contract: what each command does with a bad module, and where
// the bytes go. Every exit code in the usage text has a test here, because an
// exit code is an interface a script depends on.
// ------------------------------------------------------------------------------

use moonln_core::{encode, Op};

fn image_of(ops: &[Op]) -> Vec<u8> {
    encode(ops)
}

#[test]
fn a_budget_equal_to_the_instruction_count_succeeds() {
    let image = image_of(&[Op::Const(1), Op::Const(2), Op::Add, Op::Ret]);
    let path = temp_image("budget-exact", &image);
    let output = moonln(&["run", path.to_str().expect("utf-8 path"), "--budget", "4"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
    assert!(output.stderr.is_empty(), "{output:?}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_trap_exits_one_and_names_the_instruction() {
    let image = image_of(&[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]);
    let path = temp_image("trap", &image);
    let output = moonln(&["run", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("moonln_e_trap"), "{stderr}");
    assert!(stderr.contains("division by zero"), "{stderr}");
    assert!(stderr.contains("ir offset 30"), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_malformed_image_exits_one_with_the_offset() {
    let path = temp_image("garbage", b"not a module at all");
    let output = moonln(&["verify", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    assert!(stderr.contains("moonln_e_verify"), "{stderr}");
    assert!(stderr.contains("bad magic"), "{stderr}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn an_empty_file_is_a_verification_failure_not_an_io_failure() {
    // The file was read; it is the module that is wrong. Reporting exit 3 here would
    // tell a build script to retry a read that succeeded.
    let path = temp_image("empty", b"");
    for command in ["verify", "run", "inspect"] {
        let output = moonln(&[command, path.to_str().expect("utf-8 path")]);
        assert_eq!(output.status.code(), Some(1), "{command}: {output:?}");
        let stderr = String::from_utf8(output.stderr).expect("utf-8");
        assert!(stderr.contains("moonln_e_verify"), "{command}: {stderr}");
    }
    let _ = std::fs::remove_file(&path);
}

#[test]
fn an_oversized_module_is_rejected_as_a_quota_failure() {
    let mut bytes = image_of(&[Op::Ret]);
    bytes.resize(moonln_core::MAX_MODULE_BYTES + 1, 0);
    let path = temp_image("oversized", &bytes);
    let output = moonln(&["verify", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(String::from_utf8(output.stderr)
        .expect("utf-8")
        .contains("moonln_e_budget_exceeded"));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_directory_is_an_io_failure() {
    let directory = std::env::temp_dir();
    let output = moonln(&["verify", directory.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
}

#[test]
fn inspect_prints_the_listing_even_when_verification_fails() {
    // Documented behaviour: the listing is the point of `inspect`, and hiding it
    // when the module is also invalid would make the tool useless exactly when it is
    // needed. The exit code still reports the failure.
    let image = image_of(&[Op::Const(1), Op::Const(2), Op::Add]);
    let path = temp_image("inspect-invalid", &image);
    let output = moonln(&["inspect", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let listing = String::from_utf8(output.stdout).expect("utf-8");
    assert!(listing.contains("const 1"), "{listing}");
    assert!(listing.contains("add"), "{listing}");
    assert!(String::from_utf8(output.stderr)
        .expect("utf-8")
        .contains("does not end with ret"));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn an_unknown_option_is_a_usage_error() {
    for args in [
        vec!["run", "m.moir", "--fast"],
        vec!["verify", "--strict", "m.moir"],
        vec!["inspect", "-v", "m.moir"],
    ] {
        let output = moonln(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(String::from_utf8(output.stderr)
            .expect("utf-8")
            .contains("usage: moonln"));
    }
}

#[test]
fn a_successful_run_writes_nothing_to_stderr() {
    let image = image_of(&[Op::Const(-1), Op::Const(2), Op::Mul, Op::Ret]);
    let path = temp_image("quiet", &image);
    let output = moonln(&["run", path.to_str().expect("utf-8 path")]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "-2\n");
    assert!(output.stderr.is_empty(), "{output:?}");
    let _ = std::fs::remove_file(&path);
}
