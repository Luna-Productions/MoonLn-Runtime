//! Parity: the C ABI must report exactly what the core computes.
//!
//! The ABI is a facade. A facade that disagrees with the thing behind it is worse
//! than no facade, because a host trusts the status code it receives. These tests
//! drive the exported functions with the same programs the core tests use and
//! compare the two answers: the value, the status and the diagnostic offset.
//!
//! They also run under Miri, which is the only way to check the pointer arithmetic
//! in `moonln-abi` against the aliasing rules rather than against a reviewer's
//! reading of them.

use moonln_abi::context_ops::{
    moonln_context_create, moonln_context_destroy, moonln_context_diagnostic, moonln_module_load,
    moonln_module_run, moonln_module_unload,
};
use moonln_abi_types::{Diagnostic, Handle, Status};
use moonln_core::{encode, Op, Program, DEFAULT_STEP_BUDGET};

struct Context(*mut moonln_core::Context);

impl Context {
    fn new() -> Self {
        let mut raw = core::ptr::null_mut();
        assert_eq!(moonln_context_create(&mut raw), Status::OK);
        assert!(!raw.is_null());
        Self(raw)
    }

    fn load(&mut self, ops: &[Op]) -> (Status, Handle) {
        let image = encode(ops);
        let mut handle = Handle::default();
        let status = moonln_module_load(self.0, image.as_ptr(), image.len(), &mut handle);
        (status, handle)
    }

    fn run(&mut self, handle: Handle) -> (Status, i64) {
        let mut value: i64 = i64::MIN;
        let status = moonln_module_run(self.0, handle, &mut value);
        (status, value)
    }

    fn diagnostic(&mut self) -> Diagnostic {
        let mut diagnostic = Diagnostic::new();
        assert_eq!(
            moonln_context_diagnostic(self.0, &mut diagnostic),
            Status::OK
        );
        diagnostic
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        assert_eq!(moonln_context_destroy(self.0), Status::OK);
    }
}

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

/// A verified program, biased towards arithmetic and towards values that trap.
fn well_formed_program(rng: &mut Rng) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut depth: usize = 0;
    let target = 1 + rng.below(20) as usize;

    while ops.len() < target {
        let op = match (depth, rng.below(8)) {
            (0, _) => Op::Const(rng.next() as i64),
            (1, 0..=3) => Op::Const(rng.next() as i64),
            (1, 4) => Op::Dup,
            (1, _) => Op::Const(rng.next() as i64),
            (_, 0..=2) => Op::Const(rng.next() as i64),
            (_, 3) => Op::Add,
            (_, 4) => Op::Sub,
            (_, 5) => Op::Mul,
            (_, 6) => Op::Div,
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
fn the_abi_returns_the_same_value_as_the_core() {
    let mut context = Context::new();
    let mut rng = Rng(0x00AB_1C0D_E000_0001);
    let mut succeeded = 0;
    let mut trapped = 0;

    for round in 0..500 {
        let ops = well_formed_program(&mut rng);
        let image = encode(&ops);
        let program = Program::decode(&image).expect("decodes");
        moonln_core::verify(&program)
            .unwrap_or_else(|error| panic!("round {round}: generator produced {error:?}"));
        let expected = moonln_core::run(&program, DEFAULT_STEP_BUDGET);

        let (load_status, handle) = context.load(&ops);
        assert_eq!(load_status, Status::OK, "round {round}");

        let (status, value) = context.run(handle);
        match expected {
            Ok(expected_value) => {
                assert_eq!(status, Status::OK, "round {round}");
                assert_eq!(value, expected_value, "round {round}: {ops:?}");
                succeeded += 1;
            }
            Err(error) => {
                assert_eq!(status, error.status, "round {round}: {ops:?}");
                assert_eq!(
                    value,
                    i64::MIN,
                    "round {round}: a failed run must not write the value"
                );
                let diagnostic = context.diagnostic();
                assert_eq!(diagnostic.code, error.status, "round {round}");
                assert_eq!(
                    diagnostic.ir_offset, error.ir_offset,
                    "round {round}: the offset must survive the boundary"
                );
                trapped += 1;
            }
        }

        assert_eq!(moonln_module_unload(context.0, handle), Status::OK);
        assert_eq!(
            context.run(handle).0,
            Status::STALE_HANDLE,
            "round {round}: an unloaded handle must not run"
        );
    }

    assert!(succeeded > 100, "only {succeeded} programs succeeded");
    assert!(trapped > 20, "only {trapped} programs trapped");
}

#[test]
fn two_handles_to_the_same_image_are_independent() {
    let mut context = Context::new();
    let ops = [Op::Const(6), Op::Const(7), Op::Mul, Op::Ret];
    let (first_status, first) = context.load(&ops);
    let (second_status, second) = context.load(&ops);
    assert_eq!(first_status, Status::OK);
    assert_eq!(second_status, Status::OK);
    assert_ne!(first, second);

    assert_eq!(context.run(first), (Status::OK, 42));
    assert_eq!(moonln_module_unload(context.0, first), Status::OK);
    assert_eq!(
        context.run(first).0,
        Status::STALE_HANDLE,
        "unloading one handle must not affect the other"
    );
    assert_eq!(context.run(second), (Status::OK, 42));
}

#[test]
fn a_rejected_image_reports_its_offset_through_the_abi() {
    let mut context = Context::new();
    let ops = [Op::Const(1), Op::Const(2), Op::Add];
    let program = Program::decode(&encode(&ops)).expect("decodes");
    let expected = moonln_core::verify(&program).expect_err("rejected");

    let (status, handle) = context.load(&ops);
    assert_eq!(status, Status::VERIFY);
    assert_eq!(handle, Handle::default(), "nothing is loaded");

    let diagnostic = context.diagnostic();
    assert_eq!(diagnostic.code, Status::VERIFY);
    assert_eq!(diagnostic.ir_offset, expected.ir_offset);
    assert!(diagnostic.message_len > 0);
}

#[test]
fn a_poisoned_context_still_answers_with_its_diagnostic() {
    // Poisoning cannot be reached from the ABI without a runtime bug, so it is
    // forced through the core type and then observed through the ABI.
    let mut core_context = moonln_core::Context::new();
    core_context.poison(moonln_core::Error::new(Status::PANIC, "forced"));
    let raw: *mut moonln_core::Context = &mut core_context;

    let ops = [Op::Const(1), Op::Ret];
    let image = encode(&ops);
    let mut handle = Handle::default();
    assert_eq!(
        moonln_module_load(raw, image.as_ptr(), image.len(), &mut handle),
        Status::PANIC
    );
    assert_eq!(moonln_module_unload(raw, handle), Status::PANIC);

    let mut diagnostic = Diagnostic::new();
    assert_eq!(moonln_context_diagnostic(raw, &mut diagnostic), Status::OK);
    assert_eq!(diagnostic.code, Status::PANIC);
    assert_eq!(diagnostic.failure_class, Status::PANIC.failure_class());
    assert!(diagnostic.message_len > 0);
}
