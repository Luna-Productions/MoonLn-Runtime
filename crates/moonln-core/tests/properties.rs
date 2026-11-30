//! Properties that must hold for every program, not just the ones we thought of.
//!
//! The corpus and the mutation test check *specific* inputs. These check the
//! invariants the decoder and the interpreter claim in their documentation:
//!
//! 1. decoding is the inverse of encoding, byte for byte;
//! 2. a program that verifies either returns a value or fails, and never panics;
//! 3. execution is deterministic, so two runs of the same module agree.
//!
//! A property test without a shrinker is still worth having: when one of these
//! fails, the seed printed in the message regenerates the exact program.

use moonln_core::{encode, verify, Error, Op, Program};

/// xorshift64*: deterministic, seedable and dependency-free, which is the whole
/// requirement. A statistical generator would add a crate for no extra coverage.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

fn random_program(rng: &mut Rng) -> Vec<Op> {
    let len = 1 + rng.below(24) as usize;
    let mut ops = Vec::with_capacity(len);
    for _ in 0..len {
        let op = match rng.below(8) {
            0 => Op::Const(rng.next() as i64),
            1 => Op::Add,
            2 => Op::Sub,
            3 => Op::Mul,
            4 => Op::Div,
            5 => Op::Dup,
            6 => Op::Drop,
            _ => Op::Ret,
        };
        ops.push(op);
    }
    ops
}

/// A program that satisfies the verifier's five rules, so the run property has
/// something to run. Random operation soup almost never verifies: the stack has to
/// hold exactly one value at the final `ret`.
fn well_formed_program(rng: &mut Rng) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut depth: usize = 0;
    let target = 1 + rng.below(24) as usize;

    while ops.len() < target {
        // Stay clear of MAX_STACK so the generated program is legal by
        // construction and the property tests the interpreter, not the limit.
        let choices: &[u8] = match depth {
            0 => &[0],
            1 => &[1, 2, 3, 4, 5, 6],
            _ => &[1, 2, 3, 4, 5, 6, 7],
        };
        let choice = choices[rng.below(choices.len() as u64) as usize];
        let op = match choice {
            0 => Op::Const(rng.next() as i64),
            1 => Op::Const(rng.next() as i64),
            2 if depth >= 2 => Op::Add,
            3 if depth >= 2 => Op::Sub,
            4 if depth >= 2 => Op::Mul,
            5 if depth >= 2 => Op::Div,
            6 if depth < 200 => Op::Dup,
            7 if depth < 200 => Op::Drop,
            _ => Op::Const(rng.next() as i64),
        };
        match op {
            Op::Const(_) | Op::Dup => depth += 1,
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Drop => depth -= 1,
            Op::Ret => unreachable!("ret is only appended below"),
        }
        ops.push(op);
    }

    while depth > 1 {
        ops.push(Op::Drop);
        depth -= 1;
    }
    while depth < 1 {
        ops.push(Op::Const(1));
        depth += 1;
    }
    ops.push(Op::Ret);
    ops
}

#[test]
fn decoding_is_the_inverse_of_encoding() {
    let mut rng = Rng(0x5EED_1234_ABCD_0001);
    for round in 0..2_000 {
        let ops = random_program(&mut rng);
        let image = encode(&ops);
        let decoded = Program::decode(&image)
            .unwrap_or_else(|error| panic!("round {round}: {}", error.message));
        assert_eq!(decoded.instrs.len(), ops.len(), "round {round}");
        for (instr, op) in decoded.instrs.iter().zip(&ops) {
            assert_eq!(&instr.op, op, "round {round}");
        }
        // Re-encoding a decoded program must reproduce the same bytes, or the two
        // directions disagree about what a canonical image is.
        assert_eq!(decoded.encode(), image, "round {round}");
    }
}

#[test]
fn verified_programs_return_a_value_or_fail_but_never_panic() {
    let mut rng = Rng(0x5EED_1234_ABCD_0002);
    let mut accepted = 0;
    for round in 0..2_000 {
        let ops = well_formed_program(&mut rng);
        let image = encode(&ops);
        let Ok(program) = Program::decode(&image) else {
            continue;
        };
        verify(&program).unwrap_or_else(|error| {
            panic!(
                "round {round}: generated program rejected: {}",
                error.message
            )
        });
        accepted += 1;

        let first = moonln_core::run(&program, 10_000);
        let second = moonln_core::run(&program, 10_000);
        match (&first, &second) {
            (Ok(a), Ok(b)) => assert_eq!(a, b, "round {round}: non-deterministic result"),
            (Err(a), Err(b)) => {
                assert_eq!(a.status, b.status, "round {round}");
                assert_eq!(a.message, b.message, "round {round}");
            }
            _ => panic!("round {round}: two runs disagreed on success"),
        }
        // A trap must be a guest failure the host can classify, not a runtime
        // failure: the module was verified, so the runtime itself is intact.
        if let Err(Error { status, .. }) = &first {
            assert!(
                status.name() == "moonln_e_trap",
                "round {round}: verified program failed with {}",
                status.name()
            );
        }
    }
    assert!(
        accepted > 50,
        "only {accepted} generated programs verified; the generator is too weak to prove anything"
    );
}
