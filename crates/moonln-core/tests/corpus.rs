//! The persistent regression corpus: one module image per recorded outcome.
//!
//! Every file in `tests/corpus` is a module whose behaviour has been observed and
//! is now a contract. The name states the expectation, so the corpus is readable
//! without a manifest and a new file cannot be added without deciding which of the
//! three outcomes it belongs to:
//!
//! * `ok_*`    decodes, verifies, runs and returns a value;
//! * `trap_*`  decodes and verifies, then traps at run time;
//! * `bad_*`   is rejected by decoding or verification and never enters the table.
//!
//! This is the seed corpus a fuzzer needs, and the regression file a defect needs:
//! when fuzzing or review finds a case the runtime mishandles, minimise it, name it
//! after the behaviour it must have, and add it here. The test then runs forever.

use std::fs;
use std::path::{Path, PathBuf};

use moonln_abi_types::Status;
use moonln_core::{Context, Program};

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn images() -> Vec<(String, Vec<u8>)> {
    let mut found: Vec<(String, Vec<u8>)> = fs::read_dir(corpus_dir())
        .expect("the corpus directory is committed")
        .map(|entry| {
            let path = entry.expect("readable directory entry").path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .expect("corpus file names are UTF-8")
                .to_string();
            let bytes = fs::read(&path).expect("corpus files are readable");
            (name, bytes)
        })
        .filter(|(name, _)| name.ends_with(".moir"))
        .collect();
    found.sort();
    found
}

#[test]
fn every_corpus_file_declares_an_expected_outcome() {
    let files = images();
    assert!(files.len() >= 20, "the corpus shrank to {}", files.len());
    for (name, _) in &files {
        let known = ["ok_", "trap_", "bad_"]
            .iter()
            .any(|prefix| name.starts_with(prefix));
        assert!(known, "{name}: name must start with ok_, trap_ or bad_");
    }
}

#[test]
fn accepted_modules_verify_and_run_to_a_value() {
    let mut checked = 0;
    for (name, bytes) in images().into_iter().filter(|(n, _)| n.starts_with("ok_")) {
        let mut context = Context::new();
        let module = context
            .load(&bytes)
            .unwrap_or_else(|error| panic!("{name}: rejected: {}", error.message));
        context
            .run(module)
            .unwrap_or_else(|error| panic!("{name}: did not return: {}", error.message));
        checked += 1;
    }
    assert!(checked >= 5, "expected ok_ cases, found {checked}");
}

#[test]
fn trapping_modules_verify_then_trap() {
    let mut checked = 0;
    for (name, bytes) in images().into_iter().filter(|(n, _)| n.starts_with("trap_")) {
        let mut context = Context::new();
        let module = context
            .load(&bytes)
            .unwrap_or_else(|error| panic!("{name}: rejected at load: {}", error.message));
        let error = context
            .run(module)
            .expect_err(&format!("{name}: expected a trap"));
        assert_eq!(error.status, Status::TRAP, "{name}: {}", error.message);
        assert!(
            !context.is_poisoned(),
            "{name}: a trap must leave the context usable"
        );
        checked += 1;
    }
    assert!(checked >= 3, "expected trap_ cases, found {checked}");
}

#[test]
fn the_encoding_is_canonical() {
    // Every image that decodes must re-encode to the same bytes. If it did not, the
    // format would be ambiguous: two images would decode to one program, a signature
    // or hash of the image would not identify the program, and a host that cached by
    // image bytes would be caching something the runtime does not agree with.
    let mut checked = 0;
    for (name, bytes) in images() {
        if let Ok(program) = Program::decode(&bytes) {
            assert_eq!(
                program.encode(),
                bytes,
                "{name}: decoding and re-encoding changed the image"
            );
            checked += 1;
        }
    }
    assert!(checked >= 15, "only {checked} corpus images decoded");
}

#[test]
fn rejected_modules_never_enter_the_table() {
    let mut checked = 0;
    for (name, bytes) in images().into_iter().filter(|(n, _)| n.starts_with("bad_")) {
        let mut context = Context::new();
        let error = context
            .load(&bytes)
            .expect_err(&format!("{name}: accepted a module it must reject"));
        assert!(
            matches!(error.status, Status::VERIFY | Status::BUDGET_EXCEEDED),
            "{name}: unexpected status {}",
            error.status.name()
        );
        assert_eq!(context.module_count(), 0, "{name}: left a module behind");
        // The same image must fail the same way through the decoder, so a host that
        // verifies before loading sees the same verdict the runtime does.
        assert!(
            Program::decode(&bytes).is_err()
                || moonln_core::verify(
                    &Program::decode(&bytes).expect("decode errors are checked above")
                )
                .is_err()
        );
        checked += 1;
    }
    assert!(checked >= 10, "expected bad_ cases, found {checked}");
}
