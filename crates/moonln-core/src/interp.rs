//! The MoIR v0 interpreter.
//!
//! A verified program cannot underflow its stack, run off its end or return
//! nothing, so this loop is small. It is still written without `expect` on guest
//! data: a panic here would be reported as `MOONLN_E_PANIC`, which is a worse
//! diagnosis than a trap at the right offset.
//!
//! Arithmetic is checked. Division by zero and `i64::MIN / -1` are traps, not
//! undefined behaviour, and a wrapping add is a trap rather than a silent result:
//! the language above this decides whether overflow is an error, and v0 says it is.

use moonln_abi_types::Status;

use crate::error::Error;
use crate::moir::{Op, Program};

/// Steps a module may execute before the budget is exhausted.
///
/// One step per byte of the largest legal image. Every instruction occupies at least
/// one byte, so no legal module can contain more instructions than this: the default
/// budget therefore cannot refuse a verified v0 module, and a `BUDGET_EXCEEDED` from
/// [`run`] with the default means the program was not verified, not that a legal
/// module was too long. The limit is kept as an explicit number rather than derived
/// at run time so that adding loops later changes the budget's meaning, not its
/// value, and that change has to be argued in the specification.
pub const DEFAULT_STEP_BUDGET: u64 = crate::MAX_MODULE_BYTES as u64;

/// Runs a verified program and returns its result.
///
/// A program that was not verified first may produce a trap or a wrong result;
/// [`crate::Context::load`] always verifies, so a host cannot reach this state
/// through the ABI. The stack bound is the verifier's ([`crate::MAX_STACK`]); this
/// loop does not re-check it, because a second copy of the rule is a second thing
/// to keep true.
pub fn run(program: &Program, budget: u64) -> Result<i64, Error> {
    let mut stack: Vec<i64> = Vec::with_capacity(16);
    let mut steps: u64 = 0;

    for instr in &program.instrs {
        let offset = u64::from(instr.offset);
        steps += 1;
        if steps > budget {
            return Err(Error::at(
                Status::BUDGET_EXCEEDED,
                offset,
                format!("step budget of {budget} exhausted"),
            ));
        }

        match instr.op {
            Op::Const(value) => stack.push(value),
            Op::Add => {
                let (left, right) = pop2(&mut stack, offset)?;
                let value = left
                    .checked_add(right)
                    .ok_or_else(|| Error::trap(offset, "integer overflow in add"))?;
                stack.push(value);
            }
            Op::Sub => {
                let (left, right) = pop2(&mut stack, offset)?;
                let value = left
                    .checked_sub(right)
                    .ok_or_else(|| Error::trap(offset, "integer overflow in sub"))?;
                stack.push(value);
            }
            Op::Mul => {
                let (left, right) = pop2(&mut stack, offset)?;
                let value = left
                    .checked_mul(right)
                    .ok_or_else(|| Error::trap(offset, "integer overflow in mul"))?;
                stack.push(value);
            }
            Op::Div => {
                let (left, right) = pop2(&mut stack, offset)?;
                if right == 0 {
                    return Err(Error::trap(offset, "division by zero"));
                }
                let value = left
                    .checked_div(right)
                    .ok_or_else(|| Error::trap(offset, "integer overflow in div"))?;
                stack.push(value);
            }
            Op::Dup => {
                let top = *stack
                    .last()
                    .ok_or_else(|| Error::trap(offset, "stack underflow in dup"))?;
                stack.push(top);
            }
            Op::Drop => {
                stack
                    .pop()
                    .ok_or_else(|| Error::trap(offset, "stack underflow in drop"))?;
            }
            Op::Ret => {
                return stack
                    .pop()
                    .ok_or_else(|| Error::trap(offset, "ret with an empty stack"));
            }
        }
    }

    // Unreachable for a verified program, which must end in `ret`. Report the
    // offset just past the last instruction rather than 0, which would point at
    // the header and send a reader to the wrong place.
    let end = program
        .instrs
        .last()
        .map_or(0, |instr| u64::from(instr.offset) + 1);
    Err(Error::trap(end, "program ended without ret"))
}

fn pop2(stack: &mut Vec<i64>, offset: u64) -> Result<(i64, i64), Error> {
    let right = stack
        .pop()
        .ok_or_else(|| Error::trap(offset, "stack underflow"))?;
    let left = stack
        .pop()
        .ok_or_else(|| Error::trap(offset, "stack underflow"))?;
    Ok((left, right))
}

#[cfg(test)]
mod tests {
    use moonln_abi_types::Status;

    use super::{run, DEFAULT_STEP_BUDGET};
    use crate::moir::{program, Op};
    use crate::verify::verify;

    fn execute(ops: &[Op]) -> i64 {
        let program = program(ops);
        verify(&program).expect("verified");
        run(&program, DEFAULT_STEP_BUDGET).expect("runs")
    }

    #[test]
    fn arithmetic_uses_the_stack_order() {
        assert_eq!(execute(&[Op::Const(2), Op::Const(3), Op::Add, Op::Ret]), 5);
        assert_eq!(execute(&[Op::Const(2), Op::Const(3), Op::Mul, Op::Ret]), 6);
        assert_eq!(execute(&[Op::Const(9), Op::Const(3), Op::Div, Op::Ret]), 3);
    }

    #[test]
    fn subtraction_uses_the_operand_order_of_the_source() {
        // 10 4 sub is 10 - 4, not 4 - 10.
        assert_eq!(execute(&[Op::Const(10), Op::Const(4), Op::Sub, Op::Ret]), 6);
    }

    #[test]
    fn dup_and_drop_are_visible_in_the_result() {
        assert_eq!(execute(&[Op::Const(21), Op::Dup, Op::Add, Op::Ret]), 42);
        assert_eq!(execute(&[Op::Const(1), Op::Const(2), Op::Drop, Op::Ret]), 1);
    }

    #[test]
    fn division_by_zero_traps_at_the_instruction() {
        let program = program(&[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]);
        verify(&program).expect("verified");
        let error = run(&program, DEFAULT_STEP_BUDGET).expect_err("traps");
        assert_eq!(error.status, Status::TRAP);
        assert_eq!(error.ir_offset, u64::from(program.instrs[2].offset));
        assert!(error.message.contains("division by zero"));
    }

    #[test]
    fn overflow_traps_instead_of_wrapping() {
        let program = program(&[Op::Const(i64::MAX), Op::Const(1), Op::Add, Op::Ret]);
        verify(&program).expect("verified");
        let error = run(&program, DEFAULT_STEP_BUDGET).expect_err("traps");
        assert_eq!(error.status, Status::TRAP);
        assert!(error.message.contains("overflow"));
    }

    #[test]
    fn the_minimum_divided_by_minus_one_traps() {
        let program = program(&[Op::Const(i64::MIN), Op::Const(-1), Op::Div, Op::Ret]);
        verify(&program).expect("verified");
        assert_eq!(
            run(&program, DEFAULT_STEP_BUDGET)
                .expect_err("traps")
                .status,
            Status::TRAP
        );
    }

    #[test]
    fn a_small_budget_stops_execution() {
        let program = program(&[Op::Const(1), Op::Const(2), Op::Add, Op::Ret]);
        verify(&program).expect("verified");
        let error = run(&program, 2).expect_err("budget");
        assert_eq!(error.status, Status::BUDGET_EXCEEDED);
        assert_eq!(error.ir_offset, u64::from(program.instrs[2].offset));
    }

    #[test]
    fn an_unverified_program_that_falls_off_the_end_points_past_the_last_instruction() {
        // `verify` rejects this program, so `run` is only reachable directly. The
        // offset must still be useful: 0 would name the header.
        let program = program(&[Op::Const(1), Op::Const(2)]);
        let error = run(&program, DEFAULT_STEP_BUDGET).expect_err("no ret");
        assert_eq!(error.status, Status::TRAP);
        assert_eq!(error.ir_offset, u64::from(program.instrs[1].offset) + 1);
        assert!(error.message.contains("without ret"));
    }

    #[test]
    fn traps_are_deterministic() {
        let program = program(&[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]);
        verify(&program).expect("verified");
        let first = run(&program, DEFAULT_STEP_BUDGET).expect_err("traps");
        let second = run(&program, DEFAULT_STEP_BUDGET).expect_err("traps");
        assert_eq!(first, second, "the same module must fail the same way");
    }
}
