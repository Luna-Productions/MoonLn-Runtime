//! Verification: the gate between a byte image and execution.
//!
//! The verifier is the only component that decides whether guest code may run, and
//! it does so without trusting the producer (ADR-0005, `R-03`). Every rule below
//! has a rejection test in this module and is exercised by the mutation test in
//! `tests/mutation.rs`.
//!
//! Rules, in the order they are checked:
//!
//! 1. the program has at least one instruction;
//! 2. the stack never holds fewer operands than an instruction consumes;
//! 3. the stack never exceeds [`MAX_STACK`] slots;
//! 4. `ret` appears exactly once, and only as the last instruction;
//! 5. `ret` is reached with exactly one value on the stack.
//!
//! Rules 1, 4 and 5 together mean a program cannot fall off its end or return
//! nothing, which is why the interpreter may assume a result exists.

use crate::error::Error;
use crate::moir::{Op, Program};

/// Deepest operand stack a module may declare. A fixed limit keeps the
/// interpreter's stack allocation bounded and predictable.
pub const MAX_STACK: usize = 256;

/// Verifies a decoded program.
pub fn verify(program: &Program) -> Result<(), Error> {
    if program.instrs.is_empty() {
        return Err(Error::verify(0, "program has no instructions"));
    }

    let last = program.instrs.len() - 1;
    let mut depth: usize = 0;

    for (index, instr) in program.instrs.iter().enumerate() {
        let offset = u64::from(instr.offset);
        match instr.op {
            Op::Const(_) => depth += 1,
            Op::Add | Op::Sub | Op::Mul | Op::Div => {
                if depth < 2 {
                    return Err(Error::verify(
                        offset,
                        format!(
                            "{} needs two operands but the stack holds {depth}",
                            instr.op.mnemonic()
                        ),
                    ));
                }
                depth -= 1;
            }
            Op::Dup => {
                if depth < 1 {
                    return Err(Error::verify(offset, "dup needs one operand"));
                }
                depth += 1;
            }
            Op::Drop => {
                if depth < 1 {
                    return Err(Error::verify(offset, "drop needs one operand"));
                }
                depth -= 1;
            }
            Op::Ret => {
                if index != last {
                    return Err(Error::verify(offset, "ret must be the last instruction"));
                }
                if depth != 1 {
                    return Err(Error::verify(
                        offset,
                        format!("ret needs exactly one value but the stack holds {depth}"),
                    ));
                }
            }
        }

        if depth > MAX_STACK {
            return Err(Error::verify(
                offset,
                format!("stack depth {depth} exceeds the limit of {MAX_STACK}"),
            ));
        }
    }

    // The loop accepted a trailing `ret` only if it was the last instruction and
    // the stack held one value; anything else means the program can run off its
    // own end.
    match program.instrs.last() {
        Some(instr) if instr.op == Op::Ret => Ok(()),
        // Point at the instruction that should have been `ret`, not one byte past
        // it: for a 9-byte `const` the next byte is inside its operand, and for a
        // 1-byte op it is past the end of the module. Either would send a reader to
        // a byte that does not mean anything.
        Some(instr) => Err(Error::verify(
            u64::from(instr.offset),
            "program does not end with ret",
        )),
        None => Err(Error::verify(0, "program has no instructions")),
    }
}

#[cfg(test)]
mod tests {
    use moonln_abi_types::Status;

    use super::{verify, MAX_STACK};
    use crate::moir::{program, Op};

    fn accept(ops: &[Op]) {
        verify(&program(ops)).expect("should verify");
    }

    fn reject(ops: &[Op]) -> String {
        let error = verify(&program(ops)).expect_err("should be rejected");
        assert_eq!(error.status, Status::VERIFY);
        error.message
    }

    #[test]
    fn rule_1_a_program_must_have_instructions() {
        assert!(reject(&[]).contains("no instructions"));
    }

    #[test]
    fn rule_2_operands_must_exist() {
        assert!(reject(&[Op::Add, Op::Ret]).contains("two operands"));
        assert!(reject(&[Op::Const(1), Op::Add, Op::Ret]).contains("two operands"));
        assert!(reject(&[Op::Dup, Op::Ret]).contains("dup needs one operand"));
        assert!(reject(&[Op::Drop, Op::Const(1), Op::Ret]).contains("drop needs one operand"));
        accept(&[Op::Const(1), Op::Const(2), Op::Add, Op::Ret]);
    }

    #[test]
    fn rule_3_the_stack_has_a_limit() {
        // Exactly at the limit is legal, provided the stack is reduced before ret.
        let mut at_limit = vec![Op::Const(0); MAX_STACK];
        at_limit.extend(core::iter::repeat_n(Op::Drop, MAX_STACK - 1));
        at_limit.push(Op::Ret);
        accept(&at_limit);

        // One slot deeper is rejected at the instruction that exceeds the limit.
        let mut too_deep = vec![Op::Const(0); MAX_STACK + 1];
        too_deep.extend(core::iter::repeat_n(Op::Drop, MAX_STACK));
        too_deep.push(Op::Ret);
        assert!(reject(&too_deep).contains("exceeds the limit"));
    }

    #[test]
    fn rule_4_ret_is_last_and_unique() {
        assert!(reject(&[Op::Const(1), Op::Ret, Op::Const(2), Op::Ret])
            .contains("ret must be the last instruction"));
        assert!(reject(&[Op::Const(1), Op::Const(2), Op::Add]).contains("does not end with ret"));
    }

    #[test]
    fn a_missing_ret_is_reported_at_the_instruction_that_is_not_ret() {
        // Not past it: the offending instruction is the last one, and pointing one
        // byte later lands inside a `const` operand or beyond the module.
        let missing_ret = program(&[Op::Const(1), Op::Const(2)]);
        let error = verify(&missing_ret).expect_err("rejected");
        assert_eq!(error.ir_offset, u64::from(missing_ret.instrs[1].offset));

        let ends_in_add = program(&[Op::Const(1), Op::Const(2), Op::Add]);
        let error = verify(&ends_in_add).expect_err("rejected");
        assert_eq!(error.ir_offset, u64::from(ends_in_add.instrs[2].offset));
    }

    #[test]
    fn rule_5_ret_needs_exactly_one_value() {
        assert!(reject(&[Op::Const(1), Op::Const(2), Op::Ret]).contains("exactly one value"));
        assert!(
            reject(&[Op::Const(1), Op::Const(2), Op::Add, Op::Drop, Op::Ret])
                .contains("stack holds 0")
        );
    }

    #[test]
    fn a_balanced_program_is_accepted() {
        accept(&[Op::Const(6), Op::Const(7), Op::Mul, Op::Ret]);
        accept(&[Op::Const(1), Op::Dup, Op::Add, Op::Ret]);
    }

    #[test]
    fn the_offset_points_at_the_offending_instruction() {
        let program = program(&[Op::Const(1), Op::Const(2), Op::Add, Op::Drop, Op::Ret]);
        let error = verify(&program).expect_err("rejected");
        assert_eq!(error.ir_offset, u64::from(program.instrs[4].offset));
    }
}
