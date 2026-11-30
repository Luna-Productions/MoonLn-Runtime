//! Adversarial testing of the decode-and-verify path.
//!
//! The verifier is the only component standing between untrusted bytes and
//! execution, so it is tested by mutation as well as by example. This is a
//! deterministic mutation test rather than a coverage-guided fuzzer: it needs no
//! nightly compiler and no dependency, so it runs with every `cargo test`. A real
//! fuzzer belongs in the nightly job once the instruction set grows.
//!
//! The properties asserted here:
//!
//! * no input makes the runtime panic;
//! * the same input always produces the same classification;
//! * a module that loads is one the interpreter can run without panicking;
//! * a rejected module leaves no trace in the context.

use moonln_abi_types::Status;
use moonln_core::{encode, Context, Op};

/// xorshift64: small, deterministic, and good enough to shake a verifier.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next() % bound as u64) as usize
        }
    }
}

fn seeds() -> Vec<Vec<u8>> {
    vec![
        encode(&[Op::Const(2), Op::Const(3), Op::Add, Op::Ret]),
        encode(&[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]),
        encode(&[Op::Const(21), Op::Dup, Op::Add, Op::Ret]),
        encode(&[Op::Const(i64::MIN), Op::Const(-1), Op::Div, Op::Ret]),
        encode(&[]),
        encode(&[Op::Ret]),
        encode(&[Op::Const(1), Op::Drop, Op::Const(2), Op::Add, Op::Ret]),
    ]
}

#[test]
fn mutation_never_panics_and_is_deterministic() {
    let mut rng = Rng(0x5EED_1234_ABCD_9876);
    let seeds = seeds();

    for _ in 0..5_000 {
        let seed = &seeds[rng.below(seeds.len())];
        let mut image = seed.clone();

        match rng.below(6) {
            0 if !image.is_empty() => {
                let index = rng.below(image.len());
                image[index] ^= 1 << rng.below(8);
            }
            1 if !image.is_empty() => {
                let index = rng.below(image.len());
                image[index] = rng.next() as u8;
            }
            2 => {
                let keep = rng.below(image.len() + 1);
                image.truncate(keep);
            }
            3 => image.push(rng.next() as u8),
            4 => {
                let extra = rng.below(16) + 1;
                for _ in 0..extra {
                    image.push(rng.next() as u8);
                }
            }
            _ => {
                let len = rng.below(64);
                image = (0..len).map(|_| rng.next() as u8).collect();
            }
        }

        let mut first = Context::new();
        let mut second = Context::new();
        let a = first.load(&image);
        let b = second.load(&image);
        assert_eq!(
            a.as_ref().map(|_| ()).map_err(|e| (e.status, e.ir_offset)),
            b.as_ref().map(|_| ()).map_err(|e| (e.status, e.ir_offset)),
            "the same image must be classified the same way"
        );

        if let Ok(module) = a {
            // A module the verifier accepted must run or trap. It cannot exhaust the
            // default budget, because the budget is one step per byte of the largest
            // legal image and every instruction occupies at least one byte - the
            // property that makes the quota unreachable for a legal module.
            match first.run(module) {
                Ok(_) => {}
                Err(error) => assert_eq!(
                    error.status,
                    Status::TRAP,
                    "a verified module must run or trap, not fail with {:?}",
                    error.status
                ),
            }
        }
    }
}

#[test]
fn a_rejected_module_never_enters_the_table() {
    let mut rng = Rng(0x1234_5678_9ABC_DEF0);
    let mut rejected = 0;

    for _ in 0..2_000 {
        let len = rng.below(48);
        let image: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        let mut context = Context::new();
        if context.load(&image).is_ok() {
            assert_eq!(context.module_count(), 1);
        } else {
            rejected += 1;
            assert_eq!(
                context.module_count(),
                0,
                "a rejected module must leave no trace"
            );
        }
    }

    assert_eq!(
        rejected, 2_000,
        "random bytes should never decode as a module"
    );
}

/// Every value of a header field, against a body that decodes.
///
/// Random mutation reaches the header occasionally; this reaches every value that
/// matters systematically. The claim being tested is strong and simple: exactly one
/// header is legal, every other one is rejected with a documented status, and a
/// rejection never leaves a module behind.
#[test]
fn only_the_canonical_header_loads() {
    let body = encode(&[Op::Const(7), Op::Ret]);
    let u16_values = [0_u16, 1, 2, 0x00ff, 0x7fff, 0xffff];
    let u32_values = [0_u32, 1, 2, 3, 4, 0x00ff_ffff, 0x7fff_ffff, 0xffff_ffff];

    let mut loaded = 0;
    let mut rejected = 0;
    for &version in &u16_values {
        for &flags in &u16_values {
            for &count in &u32_values {
                let mut image = body.clone();
                image[4..6].copy_from_slice(&version.to_le_bytes());
                image[6..8].copy_from_slice(&flags.to_le_bytes());
                image[8..12].copy_from_slice(&count.to_le_bytes());

                let mut context = Context::new();
                match context.load(&image) {
                    Ok(module) => {
                        loaded += 1;
                        assert_eq!(
                            (version, flags, count),
                            (0, 0, 2),
                            "only the canonical header may load"
                        );
                        assert_eq!(context.run(module), Ok(7));
                    }
                    Err(error) => {
                        rejected += 1;
                        assert_eq!(
                            context.module_count(),
                            0,
                            "a rejected header must leave no module behind"
                        );
                        assert!(
                            matches!(error.status, Status::VERIFY | Status::BUDGET_EXCEEDED),
                            "a header rejection must be VERIFY or BUDGET_EXCEEDED, got {:?}",
                            error.status
                        );
                    }
                }
            }
        }
    }

    assert_eq!(loaded, 1, "exactly one header combination is legal");
    assert_eq!(
        rejected,
        u16_values.len() * u16_values.len() * u32_values.len() - 1
    );
}
