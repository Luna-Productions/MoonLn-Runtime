//! The published conformance vectors must be executable and correct.
//!
//! `docs/02-interop/moir-v0-conformance.md` is the acceptance suite a front-end
//! implements against: a table of images and the outcome the runtime must produce
//! for each. It is the document a Luna Script compiler, a derivative, or any other
//! producer of MoIR can copy into its own tests.
//!
//! A published suite that the runtime does not actually satisfy is worse than no
//! suite, so this test parses the table out of the document and runs every row. The
//! document is the input, the runtime is the authority, and the commit that makes
//! them disagree fails.
//!
//! `include_str!` is used so the test does not depend on the working directory.

use moonln_abi_types::Status;
use moonln_core::{Context, Op};

const CONFORMANCE: &str = include_str!("../../../docs/02-interop/moir-v0-conformance.md");

/// One `| name | hex | outcome |` row.
struct Vector {
    name: String,
    image: Vec<u8>,
    expected: String,
}

fn vectors() -> Vec<Vector> {
    let mut vectors = Vec::new();
    for line in CONFORMANCE.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("| `") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once("` | `") else {
            continue;
        };
        let Some((hex, rest)) = rest.split_once("` | ") else {
            continue;
        };
        let expected = rest.trim_end_matches('|').trim();
        let digits: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        assert_eq!(
            digits.len() % 2,
            0,
            "vector {name} has an odd number of hex digits"
        );
        let image = (0..digits.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&digits[index..index + 2], 16).expect("hex"))
            .collect();
        vectors.push(Vector {
            name: name.to_string(),
            image,
            expected: expected.to_string(),
        });
    }
    vectors
}

/// The outcome a host observes, in the document's vocabulary.
fn outcome(image: &[u8]) -> String {
    let mut context = Context::new();
    match context.load(image) {
        Err(error) => match error.status {
            Status::VERIFY | Status::BUDGET_EXCEEDED => "rejected".to_string(),
            other => panic!("unexpected rejection status {other:?}"),
        },
        Ok(module) => match context.run(module) {
            Ok(value) => format!("`{value}`"),
            Err(error) => match error.status {
                Status::TRAP => "trap".to_string(),
                other => panic!("unexpected run status {other:?}"),
            },
        },
    }
}

#[test]
fn the_document_publishes_a_suite_worth_running() {
    let vectors = vectors();
    assert!(
        vectors.len() >= 15,
        "the conformance table must cover the instruction set, the verifier and the \
         decoder; it has {} rows",
        vectors.len()
    );

    let mut names: Vec<&str> = vectors.iter().map(|v| v.name.as_str()).collect();
    names.sort_unstable();
    let count = names.len();
    names.dedup();
    assert_eq!(names.len(), count, "vector names must be unique");
}

#[test]
fn every_published_vector_produces_its_documented_outcome() {
    for vector in vectors() {
        assert_eq!(
            outcome(&vector.image),
            vector.expected,
            "vector `{}` does not do what the document says",
            vector.name
        );
    }
}

#[test]
fn every_vector_is_reproducible_from_the_encoder() {
    // Every image that is a valid module must be exactly what `encode` would emit
    // for some program, so a front-end that produces the same instructions gets the
    // same bytes: the format has no second spelling.
    for vector in vectors() {
        if let Ok(program) = moonln_core::Program::decode(&vector.image) {
            assert_eq!(
                program.encode(),
                vector.image,
                "vector `{}` is not in canonical form",
                vector.name
            );
        }
    }
}

#[test]
#[ignore = "regenerates the table; run with --ignored --nocapture when the format changes"]
fn print_vectors() {
    // Kept so the table can be regenerated instead of hand-edited: a hand-written
    // hex column is how a published suite becomes a published mistake.
    let rows: &[(&str, Vec<Op>, &str)] = &[
        (
            "add_two_values",
            vec![Op::Const(2), Op::Const(3), Op::Add, Op::Ret],
            "`5`",
        ),
        (
            "sub_uses_the_first_operand_first",
            vec![Op::Const(10), Op::Const(4), Op::Sub, Op::Ret],
            "`6`",
        ),
        (
            "mul",
            vec![Op::Const(6), Op::Const(7), Op::Mul, Op::Ret],
            "`42`",
        ),
        (
            "div_truncates_toward_zero",
            vec![Op::Const(-7), Op::Const(2), Op::Div, Op::Ret],
            "`-3`",
        ),
        (
            "dup_doubles_the_top",
            vec![Op::Const(21), Op::Dup, Op::Add, Op::Ret],
            "`42`",
        ),
        (
            "drop_discards_the_top",
            vec![Op::Const(1), Op::Const(2), Op::Drop, Op::Ret],
            "`1`",
        ),
        (
            "min_i64_round_trips",
            vec![Op::Const(i64::MIN), Op::Ret],
            "`-9223372036854775808`",
        ),
        (
            "add_overflow_traps",
            vec![Op::Const(i64::MAX), Op::Const(1), Op::Add, Op::Ret],
            "trap",
        ),
        (
            "mul_overflow_traps",
            vec![Op::Const(i64::MAX), Op::Const(2), Op::Mul, Op::Ret],
            "trap",
        ),
        (
            "division_by_zero_traps",
            vec![Op::Const(1), Op::Const(0), Op::Div, Op::Ret],
            "trap",
        ),
        (
            "min_div_minus_one_traps",
            vec![Op::Const(i64::MIN), Op::Const(-1), Op::Div, Op::Ret],
            "trap",
        ),
        ("underflow_is_rejected", vec![Op::Add, Op::Ret], "rejected"),
        ("missing_ret_is_rejected", vec![Op::Const(1)], "rejected"),
        (
            "ret_must_be_last",
            vec![Op::Const(1), Op::Ret, Op::Const(2)],
            "rejected",
        ),
        (
            "ret_needs_one_value",
            vec![Op::Const(1), Op::Const(2), Op::Ret],
            "rejected",
        ),
        ("empty_program_is_rejected", vec![], "rejected"),
    ];

    println!("| Vector | Image (hex) | Outcome |");
    println!("| --- | --- | --- |");
    for (name, ops, expected) in rows {
        let image = moonln_core::encode(ops);
        let hex: String = image.iter().map(|byte| format!("{byte:02x}")).collect();
        println!("| `{name}` | `{hex}` | {expected} |");
    }
}
