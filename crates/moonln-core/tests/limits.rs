//! Boundaries: the exact edges of every documented limit.
//!
//! Each limit in the specification is a number a producer can hit exactly, so each
//! one is tested at `limit - 1`, `limit` and `limit + 1` where that is meaningful.
//! A limit tested only at its easy side is a limit nobody knows the shape of: the
//! classic defect is an off-by-one that rejects the largest legal module or accepts
//! the smallest illegal one.

use moonln_core::{
    encode, run, verify, Op, Program, DEFAULT_STEP_BUDGET, HEADER_BYTES, MAGIC, MAX_MODULE_BYTES,
    MAX_STACK,
};

fn header(count: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER_BYTES);
    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(&0_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u16.to_le_bytes());
    bytes.extend_from_slice(&count.to_le_bytes());
    bytes
}

// --------------------------------------------------------------- module size ---

#[test]
fn a_module_of_exactly_the_size_limit_is_accepted() {
    // 12-byte header, then `const` (9 bytes) instructions, then one `drop` to use up
    // the remainder so the image is exactly MAX_MODULE_BYTES.
    let body = MAX_MODULE_BYTES - HEADER_BYTES;
    let consts = (body - 1) / 9;
    let mut bytes = header(u32::try_from(consts + 1).expect("fits"));
    for _ in 0..consts {
        bytes.push(0x01);
        bytes.extend_from_slice(&0_i64.to_le_bytes());
    }
    bytes.push(0x07);
    assert_eq!(bytes.len(), MAX_MODULE_BYTES);

    let program = Program::decode(&bytes).expect("the largest legal module decodes");
    assert_eq!(program.instrs.len(), consts + 1);

    // It decodes; the stack limit, not the size limit, is what rejects it.
    let error = verify(&program).expect_err("too many values for the stack");
    assert!(
        error.message.contains("exceeds the limit"),
        "{}",
        error.message
    );
}

#[test]
fn one_byte_past_the_size_limit_is_a_quota_failure() {
    let mut bytes = header(1);
    bytes.extend_from_slice(&[0x08]);
    bytes.resize(MAX_MODULE_BYTES + 1, 0);
    let error = Program::decode(&bytes).expect_err("too large");
    assert_eq!(error.status, moonln_abi_types::Status::BUDGET_EXCEEDED);
}

// ------------------------------------------------------------------- header ---

#[test]
fn a_declared_count_larger_than_the_body_fails_without_allocating_for_it() {
    // The header claims 4 billion instructions in a 12-byte image. The decoder must
    // stop at the first missing byte rather than reserving for the claim.
    let bytes = header(u32::MAX);
    let error = Program::decode(&bytes).expect_err("truncated");
    assert_eq!(error.status, moonln_abi_types::Status::VERIFY);
    assert!(
        error.message.contains("ends inside instruction 0"),
        "{}",
        error.message
    );
}

#[test]
fn a_declared_count_smaller_than_the_body_is_trailing_bytes() {
    let mut bytes = header(1);
    bytes.extend_from_slice(&[0x08, 0x08]);
    let error = Program::decode(&bytes).expect_err("trailing");
    assert!(error.message.contains("trailing byte"), "{}", error.message);
}

#[test]
fn every_truncation_of_a_const_is_rejected_at_the_instruction() {
    let image = encode(&[Op::Const(0x0102_0304_0506_0708), Op::Ret]);
    // Drop between 1 and 8 bytes of the operand: each is a distinct truncation.
    for missing in 1..=8 {
        let bytes = &image[..image.len() - 1 - missing];
        let error = Program::decode(bytes).expect_err("truncated const");
        assert_eq!(
            error.ir_offset, HEADER_BYTES as u64,
            "missing {missing} bytes must be reported at the const"
        );
    }
}

#[test]
fn an_empty_body_with_a_zero_count_decodes_and_fails_verification() {
    let bytes = header(0);
    let program = Program::decode(&bytes).expect("well formed but empty");
    assert!(program.instrs.is_empty());
    let error = verify(&program).expect_err("empty");
    assert!(
        error.message.contains("no instructions"),
        "{}",
        error.message
    );
}

#[test]
fn unknown_opcodes_are_rejected_at_their_offset() {
    for opcode in [0x00_u8, 0x09, 0x0a, 0x7f, 0xff] {
        let mut bytes = header(1);
        bytes.push(opcode);
        let error = Program::decode(&bytes).expect_err("unknown opcode");
        assert_eq!(error.ir_offset, HEADER_BYTES as u64);
        assert!(
            error.message.contains("unknown opcode"),
            "{}",
            error.message
        );
    }
}

#[test]
fn reserved_header_fields_must_be_zero() {
    for flags in [1_u16, 2, 0x8000, u16::MAX] {
        let mut bytes = header(1);
        bytes[6..8].copy_from_slice(&flags.to_le_bytes());
        bytes.push(0x08);
        let error = Program::decode(&bytes).expect_err("flags");
        assert_eq!(error.ir_offset, 6);
    }
    for version in [1_u16, 2, u16::MAX] {
        let mut bytes = header(1);
        bytes[4..6].copy_from_slice(&version.to_le_bytes());
        bytes.push(0x08);
        let error = Program::decode(&bytes).expect_err("version");
        assert_eq!(error.ir_offset, 4);
    }
}

// --------------------------------------------------------------- stack limit ---

#[test]
fn the_stack_limit_is_exact() {
    // At the limit: MAX_STACK values, then collapse to one and return.
    let mut ops = vec![Op::Const(1)];
    for _ in 1..MAX_STACK {
        ops.push(Op::Dup);
    }
    for _ in 1..MAX_STACK {
        ops.push(Op::Drop);
    }
    ops.push(Op::Ret);
    let program = Program::decode(&encode(&ops)).expect("decodes");
    verify(&program).expect("exactly at the limit is legal");
    assert_eq!(run(&program, DEFAULT_STEP_BUDGET), Ok(1));

    // One past the limit: the same program with one extra `dup`.
    let mut too_deep = vec![Op::Const(1)];
    for _ in 1..=MAX_STACK {
        too_deep.push(Op::Dup);
    }
    for _ in 1..=MAX_STACK {
        too_deep.push(Op::Drop);
    }
    too_deep.push(Op::Ret);
    let program = Program::decode(&encode(&too_deep)).expect("decodes");
    let error = verify(&program).expect_err("one past the limit");
    assert!(
        error.message.contains("exceeds the limit"),
        "{}",
        error.message
    );
}

// -------------------------------------------------------------------- budget ---

fn four_instruction_program() -> Program {
    Program::decode(&encode(&[Op::Const(1), Op::Const(2), Op::Add, Op::Ret])).expect("decodes")
}

#[test]
fn the_budget_is_inclusive_of_the_last_instruction() {
    let program = four_instruction_program();
    verify(&program).expect("verified");

    // Four instructions need four steps; a budget of four is enough.
    assert_eq!(run(&program, 4), Ok(3));

    // Three is not: the fourth instruction is refused, and the offset names it.
    let error = run(&program, 3).expect_err("budget");
    assert_eq!(error.status, moonln_abi_types::Status::BUDGET_EXCEEDED);
    assert_eq!(error.ir_offset, u64::from(program.instrs[3].offset));

    // Zero refuses the first instruction, not the zeroth: offsets start at the
    // header, so the first instruction is at HEADER_BYTES.
    let error = run(&program, 0).expect_err("budget");
    assert_eq!(error.ir_offset, HEADER_BYTES as u64);
}

#[test]
fn the_largest_legal_module_runs_under_the_default_budget() {
    // The invariant the default budget exists to satisfy: any image that decodes is
    // at most MAX_MODULE_BYTES long, every instruction occupies at least one byte,
    // so no legal module can need more steps than the budget. This test builds the
    // worst case — an image of exactly MAX_MODULE_BYTES made almost entirely of
    // one-byte instructions — and runs it with the default budget.
    //
    // Without the invariant the two quotas disagree: a 1 MiB module of `dup`/`drop`
    // pairs is legal, verifies, and needs more steps than a smaller default budget,
    // so a host that loaded it successfully could not run it.
    let one_byte_ops = MAX_MODULE_BYTES - HEADER_BYTES - 9;
    let mut ops = Vec::with_capacity(one_byte_ops + 2);
    ops.push(Op::Const(0));
    for index in 0..one_byte_ops - 1 {
        // Keep the depth in {1, 2}: `dup` then `drop`, repeatedly.
        ops.push(if index % 2 == 0 { Op::Dup } else { Op::Drop });
    }
    ops.push(Op::Ret);

    let image = encode(&ops);
    assert_eq!(
        image.len(),
        MAX_MODULE_BYTES,
        "the image is exactly the limit"
    );

    let program = Program::decode(&image).expect("the largest legal module decodes");
    verify(&program).expect("verified");
    assert_eq!(
        program.instrs.len() as u64,
        DEFAULT_STEP_BUDGET - 20,
        "the worst case uses almost every step the budget allows"
    );
    let steps = program.instrs.len() as u64;
    assert_eq!(run(&program, DEFAULT_STEP_BUDGET), Ok(0));
    assert_eq!(run(&program, steps), Ok(0), "the exact count is enough");
    assert_eq!(
        run(&program, steps - 1).expect_err("one step short").status,
        moonln_abi_types::Status::BUDGET_EXCEEDED
    );
}
