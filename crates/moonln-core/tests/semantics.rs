//! Semantics: a second implementation of the instruction set, used as an oracle.
//!
//! `properties.rs` checks that the runtime never panics and is deterministic. It
//! cannot check that the runtime computes the *right answer*, because it compares
//! the runtime with itself. This file writes the semantics down twice: once as the
//! runtime implements them, and once from the table in
//! `docs/02-interop/moir-v0.md`, in a deliberately different shape. Where the two
//! disagree, one of them is wrong and the test names the operands.
//!
//! The matrix at the bottom is exhaustive over the interesting operand values for
//! every binary operator, because operand order and sign handling are exactly the
//! defects a random program finds late and a matrix finds immediately.

use moonln_core::{encode, run, verify, Op, Program, DEFAULT_STEP_BUDGET};

/// What the reference implementation refuses to compute, in the vocabulary of the
/// specification rather than of the runtime's status codes.
#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    /// An instruction needed more operands than were on the stack.
    Underflow,
    /// A checked operation left the `i64` range.
    Overflow,
    /// `div` by zero.
    DivisionByZero,
    /// The program ran out of instructions without `ret`.
    MissingRet,
}

/// The instruction set, implemented from the table in the specification.
///
/// Written without `checked_*` on purpose: the range test is spelled out with
/// `i128` so an accidental reliance on Rust's own overflow behaviour in the runtime
/// cannot hide behind the same primitive here.
fn reference(ops: &[Op]) -> Result<i64, Refusal> {
    let mut stack: Vec<i128> = Vec::new();
    let pop = |stack: &mut Vec<i128>| stack.pop().ok_or(Refusal::Underflow);

    for op in ops {
        match *op {
            Op::Const(value) => stack.push(i128::from(value)),
            Op::Add | Op::Sub | Op::Mul | Op::Div => {
                let right = pop(&mut stack)?;
                let left = pop(&mut stack)?;
                let result = match *op {
                    Op::Add => left + right,
                    Op::Sub => left - right,
                    Op::Mul => left * right,
                    Op::Div => {
                        if right == 0 {
                            return Err(Refusal::DivisionByZero);
                        }
                        // Truncation toward zero, which is what Rust and C99 do and
                        // what the specification now states.
                        left / right
                    }
                    _ => unreachable!("handled by the outer match"),
                };
                if result < i128::from(i64::MIN) || result > i128::from(i64::MAX) {
                    return Err(Refusal::Overflow);
                }
                stack.push(result);
            }
            Op::Dup => {
                let top = *stack.last().ok_or(Refusal::Underflow)?;
                stack.push(top);
            }
            Op::Drop => {
                pop(&mut stack)?;
            }
            Op::Ret => return pop(&mut stack).map(|value| value as i64),
        }
    }

    Err(Refusal::MissingRet)
}

/// Runs a program through the real runtime, mapping a failure to the reference's
/// vocabulary so the two can be compared.
fn runtime(ops: &[Op]) -> Result<i64, Refusal> {
    let image = encode(ops);
    let program = Program::decode(&image).expect("the encoder produces a valid image");
    verify(&program).expect("the generated programs are verified");
    match run(&program, DEFAULT_STEP_BUDGET) {
        Ok(value) => Ok(value),
        Err(error) => {
            let message = error.message.as_str();
            let refusal = if message.contains("underflow") {
                Refusal::Underflow
            } else if message.contains("division by zero") {
                Refusal::DivisionByZero
            } else if message.contains("overflow") {
                Refusal::Overflow
            } else if message.contains("without ret") {
                Refusal::MissingRet
            } else {
                panic!("unexpected runtime failure: {message}");
            };
            Err(refusal)
        }
    }
}

/// Operand values chosen to hit every branch of a checked operation: the two
/// ends of the range, their neighbours, the values that break division, and the
/// additive and multiplicative identities.
const OPERANDS: [i64; 9] = [
    i64::MIN,
    i64::MIN + 1,
    -2,
    -1,
    0,
    1,
    2,
    i64::MAX - 1,
    i64::MAX,
];

const BINARY: [Op; 4] = [Op::Add, Op::Sub, Op::Mul, Op::Div];

#[test]
fn the_matrix_of_boundary_operands_agrees_with_the_reference() {
    let mut cases = 0;
    for op in BINARY {
        for left in OPERANDS {
            for right in OPERANDS {
                let ops = [Op::Const(left), Op::Const(right), op, Op::Ret];
                let expected = reference(&ops);
                let actual = runtime(&ops);
                assert_eq!(actual, expected, "{} {left} {right}", op.mnemonic());
                cases += 1;
            }
        }
    }
    assert_eq!(cases, BINARY.len() * OPERANDS.len() * OPERANDS.len());
}

#[test]
fn every_operator_refuses_what_it_should() {
    // The interesting refusals, named individually so a regression says which one.
    let overflow = [
        (Op::Add, i64::MAX, 1),
        (Op::Add, i64::MIN, -1),
        (Op::Sub, i64::MIN, 1),
        (Op::Sub, i64::MAX, -1),
        (Op::Mul, i64::MAX, 2),
        (Op::Mul, i64::MIN, 2),
        (Op::Mul, i64::MIN, -1),
        (Op::Div, i64::MIN, -1),
    ];
    for (op, left, right) in overflow {
        let ops = [Op::Const(left), Op::Const(right), op, Op::Ret];
        assert_eq!(
            runtime(&ops),
            Err(Refusal::Overflow),
            "{} {left} {right} must be an overflow trap",
            op.mnemonic()
        );
    }

    let no_trap = [
        (Op::Add, i64::MAX, 0),
        (Op::Sub, i64::MIN, 0),
        (Op::Mul, i64::MIN, 1),
        (Op::Mul, 0, i64::MIN),
        (Op::Div, i64::MIN, 1),
        (Op::Div, 0, i64::MIN),
    ];
    for (op, left, right) in no_trap {
        let ops = [Op::Const(left), Op::Const(right), op, Op::Ret];
        assert_eq!(
            runtime(&ops),
            reference(&ops),
            "{} {left} {right} must not trap",
            op.mnemonic()
        );
        assert!(runtime(&ops).is_ok(), "{} {left} {right}", op.mnemonic());
    }

    assert_eq!(
        runtime(&[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]),
        Err(Refusal::DivisionByZero)
    );
    assert_eq!(
        runtime(&[Op::Const(0), Op::Const(0), Op::Div, Op::Ret]),
        Err(Refusal::DivisionByZero),
        "zero divided by zero is a trap, not a value"
    );
}

#[test]
fn division_truncates_toward_zero() {
    // The specification says truncation toward zero, not floor division. The
    // difference is visible only with a negative operand, which is why it is
    // written down and pinned.
    let cases = [
        (7, 2, 3),
        (-7, 2, -3),
        (7, -2, -3),
        (-7, -2, 3),
        (1, 2, 0),
        (-1, 2, 0),
        (i64::MAX, i64::MAX, 1),
        (i64::MIN, 1, i64::MIN),
    ];
    for (left, right, expected) in cases {
        let ops = [Op::Const(left), Op::Const(right), Op::Div, Op::Ret];
        assert_eq!(
            runtime(&ops),
            Ok(expected),
            "{left} / {right} must truncate toward zero"
        );
        assert_eq!(reference(&ops), Ok(expected));
    }
}

#[test]
fn stack_operations_behave_as_the_table_says() {
    assert_eq!(runtime(&[Op::Const(21), Op::Dup, Op::Add, Op::Ret]), Ok(42));
    assert_eq!(
        runtime(&[Op::Const(1), Op::Const(2), Op::Drop, Op::Ret]),
        Ok(1)
    );
    assert_eq!(runtime(&[Op::Const(5), Op::Dup, Op::Mul, Op::Ret]), Ok(25));

    // Underflow cannot come from a verified program, so it is checked against the
    // reference only: the runtime's `run` is documented as trusting the verifier.
    assert_eq!(reference(&[Op::Drop, Op::Ret]), Err(Refusal::Underflow));
    assert_eq!(reference(&[Op::Dup, Op::Ret]), Err(Refusal::Underflow));
    assert_eq!(reference(&[Op::Add, Op::Ret]), Err(Refusal::Underflow));
    assert_eq!(
        reference(&[Op::Const(1), Op::Const(2)]),
        Err(Refusal::MissingRet)
    );
}

#[test]
fn a_full_stack_is_executed_correctly() {
    // 256 values is MAX_STACK. `dup` to the limit, then collapse with `add`: the
    // result is 1 << 255 as an i64, which is 0 — so collapse with multiplication
    // by 1 instead to keep the arithmetic inside the range.
    let mut ops = vec![Op::Const(1)];
    for _ in 1..moonln_core::MAX_STACK {
        ops.push(Op::Dup);
    }
    for _ in 1..moonln_core::MAX_STACK {
        ops.push(Op::Add);
    }
    ops.push(Op::Ret);
    assert_eq!(ops.len(), 2 * moonln_core::MAX_STACK);
    assert_eq!(runtime(&ops), Ok(moonln_core::MAX_STACK as i64));
}

/// xorshift64*: the same dependency-free generator the property tests use.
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

/// A program that satisfies the verifier, biased towards arithmetic so the oracle
/// is exercised rather than the stack shuffling.
fn well_formed_program(rng: &mut Rng) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut depth: usize = 0;
    let target = 1 + rng.below(32) as usize;

    while ops.len() < target {
        let op = match (depth, rng.below(10)) {
            (0, _) => Op::Const(rng.next() as i64),
            (1, 0..=2) => Op::Const(rng.next() as i64),
            (1, 3) => Op::Dup,
            (1, _) => Op::Const(rng.next() as i64),
            (_, 0..=3) => Op::Const(rng.next() as i64),
            (_, 4) => Op::Add,
            (_, 5) => Op::Sub,
            (_, 6) => Op::Mul,
            (_, 7) => Op::Div,
            (_, 8) => Op::Dup,
            (_, _) => Op::Drop,
        };
        match op {
            Op::Const(_) | Op::Dup => depth += 1,
            _ => depth -= 1,
        }
        ops.push(op);
    }

    while depth > 1 {
        ops.push(Op::Drop);
        depth -= 1;
    }
    if depth == 0 {
        ops.push(Op::Const(0));
    }
    ops.push(Op::Ret);
    ops
}

#[test]
fn random_programs_agree_with_the_reference() {
    let mut rng = Rng(0x0DDB_A11C_0FFE_E001);
    let mut compared = 0;
    for round in 0..3_000 {
        let ops = well_formed_program(&mut rng);
        let expected = reference(&ops);
        let actual = runtime(&ops);
        assert_eq!(
            actual, expected,
            "round {round}: {ops:?} disagrees with the specification"
        );
        compared += 1;
    }
    assert_eq!(compared, 3_000);
}
