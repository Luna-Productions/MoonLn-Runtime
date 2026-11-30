//! The published conformance vectors must be executable, correct and complete.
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
//! The reader is shared with `moonln-abi`'s conformance test through
//! `tests/support/conformance.rs`, so the core and the boundary cannot disagree
//! about what the table says. It is strict: a row it cannot read is an error, never
//! a skipped line.

#[path = "support/conformance.rs"]
mod conformance;

use conformance::{parse_published, Outcome, Vector};
use moonln_abi_types::Status;
use moonln_core::{encode, Context, Op, Program};

/// What the runtime does with `image`, in the document's vocabulary.
fn observe(image: &[u8]) -> Outcome {
    let mut context = Context::new();
    match context.load(image) {
        Err(error) => {
            assert_eq!(
                error.status,
                Status::VERIFY,
                "a published image must be rejected as VERIFY, not {:?}: {}",
                error.status,
                error.message
            );
            Outcome::Rejected
        }
        Ok(module) => match context.run(module) {
            Ok(value) => Outcome::Value(value),
            Err(error) => {
                assert_eq!(
                    error.status,
                    Status::TRAP,
                    "a published image must trap or return, not {:?}: {}",
                    error.status,
                    error.message
                );
                Outcome::Trap
            }
        },
    }
}

/// Every published vector whose observation disagrees with the document.
///
/// Returned rather than asserted so the negative test can feed a deliberately
/// wrong table through the same code the real suite uses.
fn disagreements(vectors: &[Vector]) -> Vec<String> {
    let mut problems = Vec::new();
    for vector in vectors {
        let observed = observe(&vector.image);
        if observed != vector.outcome {
            problems.push(format!(
                "vector `{}`: the document says {}, the runtime produced {}",
                vector.id,
                vector.outcome.as_published(),
                observed.as_published()
            ));
        }
    }
    problems
}

#[test]
fn every_published_vector_produces_its_documented_outcome() {
    let vectors =
        parse_published().unwrap_or_else(|error| panic!("the suite does not parse: {error}"));
    let problems = disagreements(&vectors);
    assert!(
        problems.is_empty(),
        "the published suite does not hold:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_published_suite_is_complete() {
    // `parse_published` already refuses a table that drops a ledger id or invents
    // one. This test states the floor explicitly, so a ledger that is quietly
    // emptied is still a failure.
    let vectors =
        parse_published().unwrap_or_else(|error| panic!("the suite does not parse: {error}"));
    assert!(
        vectors.len() >= 16,
        "the published suite has {} vectors; the reviewed ledger had 16",
        vectors.len()
    );
}

#[test]
fn every_vector_is_reproducible_from_the_encoder() {
    // Every image that is a valid module must be exactly what `encode` would emit
    // for some program, so a front-end that produces the same instructions gets the
    // same bytes: the format has no second spelling.
    for vector in parse_published().expect("the suite parses") {
        if let Ok(program) = Program::decode(&vector.image) {
            assert_eq!(
                program.encode(),
                vector.image,
                "vector `{}` is not in canonical form",
                vector.id
            );
        }
    }
}

#[test]
fn a_changed_image_is_detected() {
    // The published image is the contract. Swapping one row's bytes for another
    // valid module must be caught by the same comparison the real suite uses.
    let mut vectors = parse_published().expect("the suite parses");
    let donor = vectors
        .iter()
        .find(|vector| vector.id == "mul")
        .expect("the `mul` vector")
        .image
        .clone();
    let victim = vectors
        .iter_mut()
        .find(|vector| vector.id == "add_two_values")
        .expect("the `add_two_values` vector");
    victim.image = donor;

    let problems = disagreements(&vectors);
    assert_eq!(
        problems.len(),
        1,
        "exactly one row was changed: {problems:?}"
    );
    assert!(
        problems[0].contains("add_two_values"),
        "the changed row must be named: {problems:?}"
    );
}

#[test]
fn the_document_is_what_the_generator_produces() {
    // The hex column is generated, never typed. This test closes the other half of
    // the loop: the document must be what the generator prints, so editing the table
    // by hand fails here even when the runtime happens to agree.
    let generated = generated_rows();
    let vectors = parse_published().expect("the suite parses");
    assert_eq!(
        generated.len(),
        vectors.len(),
        "the document and the generator disagree on the number of vectors"
    );
    for ((id, ops, outcome), vector) in generated.iter().zip(vectors.iter()) {
        assert_eq!(
            *id, vector.id,
            "the document's order differs from the generator's"
        );
        assert_eq!(
            encode(ops),
            vector.image,
            "vector `{id}`: the image is not the generated one"
        );
        assert_eq!(
            *outcome,
            vector.outcome.as_published(),
            "vector `{id}`: the outcome differs"
        );
    }
}

/// The rows the generator prints, in the order the document publishes them.
fn generated_rows() -> Vec<(&'static str, Vec<Op>, &'static str)> {
    vec![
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
    ]
}

#[test]
#[ignore = "regenerates the table; run with --ignored --nocapture when the format changes"]
fn print_vectors() {
    // Kept so the table can be regenerated instead of hand-edited: a hand-written
    // hex column is how a published suite becomes a published mistake.
    println!("| Vector | Image (hex) | Outcome |");
    println!("| --- | --- | --- |");
    for (id, ops, outcome) in generated_rows() {
        let image = encode(&ops);
        let hex: String = image.iter().map(|byte| format!("{byte:02x}")).collect();
        println!("| `{id}` | `{hex}` | {outcome} |");
    }
}
