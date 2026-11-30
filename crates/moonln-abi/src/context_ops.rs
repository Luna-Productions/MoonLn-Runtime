//! Context and module operations: the first part of the ABI that holds state.
//!
//! Every function here follows the same shape (ADR-0004):
//!
//! 1. validate every argument before touching anything;
//! 2. do the work through `moonln-core`, which is safe Rust;
//! 3. write the caller's output only on success;
//! 4. never let a panic cross the boundary, and poison the Context if one escapes.
//!
//! The pointer handling in this file is the reason `moonln-abi` is one of the two
//! crates allowed to contain `unsafe` (architecture spec §12). Each block names
//! the invariant it relies on.

// These entry points are safe to call from C by construction: null is rejected,
// every argument is validated before use, and panics are contained. A non-null
// pointer must still satisfy the contract documented on each function, exactly as
// with any C API. Rust callers should use `moonln-core` directly, where the same
// operations are safe and typed; the `unsafe` in each body is the cost of the C
// boundary, not of the design.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use core::ptr;
use std::panic::{catch_unwind, AssertUnwindSafe};

use moonln_abi_types::{Diagnostic, Handle, Status};
use moonln_core::{Context, Error, MAX_MODULE_BYTES};

/// Whether a poisoned Context may still be used.
///
/// Poisoning has exactly two exceptions, and naming them here keeps the rule in
/// one place instead of in every entry point: a host must be able to read the
/// diagnostic that explains the panic, and must be able to destroy the Context.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Poison {
    /// Refuse the call with [`Status::PANIC`] (every operation on guest state).
    Reject,
    /// Run anyway (reading the diagnostic, which is how a poisoned Context
    /// explains itself).
    Allow,
}

/// Runs `body` against a live Context, converting a panic into [`Status::PANIC`].
///
/// A panic poisons the Context: after one, the runtime's invariants are unknown,
/// so the only honest answer is to tell the host to destroy it (ADR-0014 §4).
///
/// The poison check lives here, at the single choke point every entry point passes
/// through, rather than in each operation. A new entry point therefore inherits
/// the rule instead of having to remember it.
fn with_context(context: *mut Context, body: impl FnOnce(&mut Context) -> Status) -> Status {
    with_context_inner(context, Poison::Reject, body)
}

fn with_context_inner(
    context: *mut Context,
    poison: Poison,
    body: impl FnOnce(&mut Context) -> Status,
) -> Status {
    if context.is_null() {
        return Status::INVALID_ARGUMENT;
    }
    // SAFETY: non-null, and the contract requires a pointer from
    // `moonln_context_create` that has not been destroyed. `&mut` is sound because
    // every operation here is context-affine.
    let context = unsafe { &mut *context };
    if poison == Poison::Reject && context.is_poisoned() {
        return Status::PANIC;
    }
    // SAFETY: `AssertUnwindSafe` is justified because a panicking body leaves the
    // Context poisoned and every later call rejects it, so no partial state is
    // observed through the ABI.
    match catch_unwind(AssertUnwindSafe(|| body(context))) {
        Ok(status) => status,
        Err(_) => {
            context
                .poison(Error::new(
                    Status::PANIC,
                    "panic caught at the ABI boundary; the context must be destroyed",
                ))
                .status
        }
    }
}

/// Creates a Context.
///
/// # Safety
///
/// `out` must be null or point to writable storage for one pointer.
#[no_mangle]
pub extern "C" fn moonln_context_create(out: *mut *mut Context) -> Status {
    if out.is_null() {
        return Status::INVALID_ARGUMENT;
    }
    let context = Box::into_raw(Box::new(Context::new()));
    // SAFETY: `out` is non-null and, per the contract, writable for one pointer.
    unsafe { out.write(context) };
    Status::OK
}

/// Destroys a Context and everything it owns.
///
/// # Safety
///
/// `context` must be null or a pointer returned by [`moonln_context_create`] that
/// has not already been destroyed. Destroying twice is undefined behaviour; the
/// runtime cannot detect it because the pointer is opaque to the host.
#[no_mangle]
pub extern "C" fn moonln_context_destroy(context: *mut Context) -> Status {
    if context.is_null() {
        return Status::INVALID_ARGUMENT;
    }
    // SAFETY: non-null, created by `moonln_context_create`, and owned by the
    // runtime, so `Box::from_raw` reclaims it exactly once.
    let owned = unsafe { Box::from_raw(context) };
    // SAFETY: `AssertUnwindSafe` is justified because nothing is observed after
    // the drop; a panicking destructor is contained and reported.
    match catch_unwind(AssertUnwindSafe(move || drop(owned))) {
        Ok(()) => Status::OK,
        Err(_) => Status::PANIC,
    }
}

/// Decodes, verifies and loads a module into a Context.
///
/// # Safety
///
/// `context` must be a live Context; `bytes` must be null or point to `len`
/// readable bytes; `out_module` must be null or point to writable storage for one
/// handle.
#[no_mangle]
pub extern "C" fn moonln_module_load(
    context: *mut Context,
    bytes: *const u8,
    len: usize,
    out_module: *mut Handle,
) -> Status {
    if out_module.is_null() || (bytes.is_null() && len > 0) {
        return Status::INVALID_ARGUMENT;
    }
    // The length is rejected before the slice exists, not after. `from_raw_parts`
    // requires a range valid for reads, so a host that passes a stale or impossible
    // length would be depending on the runtime to detect it *after* forming a slice
    // that is already unsound. The limit is the decoder's, and exceeding it is the
    // quota failure the header documents.
    if len > MAX_MODULE_BYTES {
        // Through `with_context` so the failure is recorded: a host reads the
        // diagnostic after a failed call, and a status with no explanation behind it
        // is a status the host has to guess at. A poisoned Context still answers
        // `PANIC` and keeps the diagnostic that explains the poisoning.
        return with_context(context, |context| {
            context
                .record(Error::new(
                    Status::BUDGET_EXCEEDED,
                    format!("module is {len} bytes, limit is {MAX_MODULE_BYTES}"),
                ))
                .status
        });
    }
    let image: &[u8] = if len == 0 {
        &[]
    } else {
        // SAFETY: `bytes` is non-null when `len` is non-zero, and the contract
        // requires `len` readable bytes at that address.
        unsafe { core::slice::from_raw_parts(bytes, len) }
    };

    with_context(context, |context| match context.load(image) {
        Ok(handle) => {
            // SAFETY: `out_module` was checked non-null above and the contract
            // requires it to be writable for one handle.
            unsafe { out_module.write(handle) };
            Status::OK
        }
        Err(error) => error.status,
    })
}

/// Unloads a module and invalidates its handle.
///
/// A handle is scoped to the Context that issued it and is not globally unique: the
/// first module of every Context is `{index: 0, generation: 1}`. Passing a handle
/// from another Context is a host error that this function can only detect when the
/// index or generation happens not to collide, so a host that owns several Contexts
/// must keep their handles apart. The same applies to [`moonln_module_run`].
///
/// # Safety
///
/// `context` must be a live Context.
#[no_mangle]
pub extern "C" fn moonln_module_unload(context: *mut Context, module: Handle) -> Status {
    with_context(context, |context| match context.unload(module) {
        Ok(()) => Status::OK,
        Err(error) => error.status,
    })
}

/// Runs a module and writes its result.
///
/// The result is written only on success, so a failed call leaves the caller's
/// storage untouched.
///
/// # Safety
///
/// `context` must be a live Context; `out_value` must be null or point to writable
/// storage for one 64-bit integer.
#[no_mangle]
pub extern "C" fn moonln_module_run(
    context: *mut Context,
    module: Handle,
    out_value: *mut i64,
) -> Status {
    if out_value.is_null() {
        return Status::INVALID_ARGUMENT;
    }
    with_context(context, |context| match context.run(module) {
        Ok(value) => {
            // SAFETY: `out_value` was checked non-null above and the contract
            // requires it to be writable for one integer.
            unsafe { out_value.write(value) };
            Status::OK
        }
        Err(error) => error.status,
    })
}

/// Copies the Context's last diagnostic into caller storage.
///
/// # Safety
///
/// `context` must be a live Context; `out` must be null or point to writable
/// storage for a `moonln_diagnostic_t`.
#[no_mangle]
pub extern "C" fn moonln_context_diagnostic(context: *mut Context, out: *mut Diagnostic) -> Status {
    if out.is_null() {
        return Status::INVALID_ARGUMENT;
    }
    // SAFETY: `out` is non-null, and the contract requires the caller to have set
    // `struct_size` before the call, so reading that one field is valid. Only the
    // field is read: the rest of the struct may be uninitialised.
    let caller_size = unsafe { (*out).struct_size } as usize;
    if caller_size < core::mem::size_of::<Diagnostic>() {
        return Status::INVALID_ARGUMENT;
    }

    with_context_inner(context, Poison::Allow, |context| {
        // SAFETY: `out` was checked non-null and large enough, and the contract
        // requires writable storage for a `moonln_diagnostic_t`. `ptr::write` does
        // not read the old contents, which may be uninitialised.
        unsafe { ptr::write(out, context.diagnostic()) };
        Status::OK
    })
}

#[cfg(test)]
mod tests {
    use core::ptr;

    use moonln_abi_types::{Diagnostic, Handle, Status};
    use moonln_core::{encode, Context, Op};

    use super::{
        moonln_context_create, moonln_context_destroy, moonln_context_diagnostic,
        moonln_module_load, moonln_module_run, moonln_module_unload, with_context,
    };

    fn load(context: *mut moonln_core::Context, ops: &[Op]) -> (Status, Handle) {
        let image = encode(ops);
        let mut handle = Handle::default();
        let status = moonln_module_load(context, image.as_ptr(), image.len(), &mut handle);
        (status, handle)
    }

    #[test]
    fn a_context_is_created_and_destroyed() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);
        assert!(!context.is_null());
        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn null_arguments_are_rejected_without_side_effects() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(
            moonln_context_create(ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );
        assert_eq!(
            moonln_context_destroy(ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );
        assert_eq!(
            moonln_module_unload(ptr::null_mut(), Handle::default()),
            Status::INVALID_ARGUMENT
        );
        assert_eq!(
            moonln_module_run(ptr::null_mut(), Handle::default(), ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );

        assert_eq!(moonln_context_create(&mut context), Status::OK);
        let image = encode(&[Op::Const(1), Op::Ret]);
        assert_eq!(
            moonln_module_load(context, image.as_ptr(), image.len(), ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );
        assert_eq!(
            moonln_module_load(context, ptr::null(), 8, ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );
        let mut handle = Handle::default();
        assert_eq!(
            moonln_module_load(context, ptr::null(), 8, &mut handle),
            Status::INVALID_ARGUMENT
        );
        assert_eq!(
            moonln_module_run(context, Handle::default(), ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );
        assert_eq!(
            moonln_context_diagnostic(context, ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );
        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn a_module_is_loaded_run_and_unloaded() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        let (status, module) = load(
            context,
            &[
                Op::Const(2),
                Op::Const(3),
                Op::Add,
                Op::Const(4),
                Op::Mul,
                Op::Ret,
            ],
        );
        assert_eq!(status, Status::OK);

        let mut value: i64 = 0;
        assert_eq!(moonln_module_run(context, module, &mut value), Status::OK);
        assert_eq!(value, 20);

        assert_eq!(moonln_module_unload(context, module), Status::OK);
        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn a_verifier_rejection_is_reported_with_its_offset() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        // Ends without `ret`: decoded, then rejected.
        let (status, _) = load(context, &[Op::Const(1), Op::Const(2), Op::Add]);
        assert_eq!(status, Status::VERIFY);

        let mut diagnostic = Diagnostic::new();
        assert_eq!(
            moonln_context_diagnostic(context, &mut diagnostic),
            Status::OK
        );
        assert_eq!(diagnostic.code, Status::VERIFY);
        assert_eq!(diagnostic.failure_class, Status::VERIFY.failure_class());
        assert!(diagnostic.ir_offset > 0);
        assert!(diagnostic.message_len > 0);

        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn a_trap_leaves_the_context_usable() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        let (status, bad) = load(context, &[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]);
        assert_eq!(status, Status::OK);
        let (status, good) = load(context, &[Op::Const(2), Op::Const(2), Op::Add, Op::Ret]);
        assert_eq!(status, Status::OK);

        let mut value: i64 = -1;
        assert_eq!(moonln_module_run(context, bad, &mut value), Status::TRAP);
        assert_eq!(value, -1, "a failed run must not write the output");

        assert_eq!(moonln_module_run(context, good, &mut value), Status::OK);
        assert_eq!(value, 4);

        let mut diagnostic = Diagnostic::new();
        assert_eq!(
            moonln_context_diagnostic(context, &mut diagnostic),
            Status::OK
        );
        assert_eq!(diagnostic.code, Status::TRAP);

        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn a_stale_handle_is_reported_not_dereferenced() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        let (status, module) = load(context, &[Op::Const(1), Op::Ret]);
        assert_eq!(status, Status::OK);
        assert_eq!(moonln_module_unload(context, module), Status::OK);

        let mut value: i64 = 0;
        assert_eq!(
            moonln_module_run(context, module, &mut value),
            Status::STALE_HANDLE
        );
        assert_eq!(moonln_module_unload(context, module), Status::STALE_HANDLE);

        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn the_diagnostic_requires_a_large_enough_struct() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        let mut diagnostic = Diagnostic::new();
        diagnostic.struct_size = 8;
        assert_eq!(
            moonln_context_diagnostic(context, &mut diagnostic),
            Status::INVALID_ARGUMENT
        );

        diagnostic.struct_size = (core::mem::size_of::<Diagnostic>() + 16) as u32;
        assert_eq!(
            moonln_context_diagnostic(context, &mut diagnostic),
            Status::OK
        );

        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    /// The panic boundary is the one ABI guarantee that cannot be observed from
    /// outside the crate without deliberately corrupting the runtime, so it is
    /// tested here by panicking inside the containment helper on purpose. Without
    /// this test the `catch_unwind` and the poisoning would only be exercised by a
    /// real bug, which is exactly the wrong time to find out they do not work.
    #[test]
    fn a_panicking_body_is_contained_and_poisons_the_context() {
        let mut context = moonln_core::Context::new();
        let raw: *mut moonln_core::Context = &mut context;

        let status = with_context(raw, |_| panic!("deliberate panic for the boundary test"));
        assert_eq!(
            status,
            Status::PANIC,
            "the panic must not unwind past the ABI"
        );

        assert!(
            context.is_poisoned(),
            "a contained panic must leave the context unusable"
        );

        // Every later call is rejected, and none of them can resurrect it.
        assert_eq!(with_context(raw, |_| Status::OK), Status::PANIC);
        let image = encode(&[Op::Const(1), Op::Ret]);
        let mut handle = Handle::default();
        assert_eq!(
            moonln_module_load(raw, image.as_ptr(), image.len(), &mut handle),
            Status::PANIC,
            "a poisoned context must refuse guest code"
        );

        // The host can still read why: the diagnostic is how a poisoned context
        // explains itself, so it must survive poisoning.
        let mut diagnostic = Diagnostic::new();
        assert_eq!(
            moonln_context_diagnostic(raw, &mut diagnostic),
            Status::OK,
            "reading the diagnostic must stay possible after a panic"
        );
        assert_eq!(diagnostic.code, Status::PANIC);
        assert!(!diagnostic.message.is_empty());
    }

    #[test]
    fn a_panic_in_the_body_poisons_the_context() {
        // The poisoning path is the runtime's "I failed" contract (ADR-0014 §4): a
        // panic must become MOONLN_E_PANIC, must not unwind into C, and must leave the
        // Context refusing every later call. Nothing in the current operations can
        // panic, so the branch is driven directly - otherwise it is a promise no test
        // has ever executed.
        let mut context = Context::new();
        let raw: *mut Context = &mut context;

        let status = with_context(raw, |_| panic!("deliberate panic for the test"));
        assert_eq!(status, Status::PANIC);
        assert!(context.is_poisoned());
        assert_eq!(context.diagnostic().code, Status::PANIC);

        // Every operation that touches guest state now refuses, and the diagnostic
        // still explains why.
        let image = encode(&[Op::Const(1), Op::Ret]);
        let mut handle = Handle::default();
        assert_eq!(
            moonln_module_load(raw, image.as_ptr(), image.len(), &mut handle),
            Status::PANIC
        );
        assert_eq!(with_context(raw, |_| Status::OK), Status::PANIC);
        assert_eq!(context.diagnostic().code, Status::PANIC);
    }

    #[test]
    fn an_impossible_length_is_rejected_before_the_slice_exists() {
        // `usize::MAX` would make `from_raw_parts` unsound if it were formed first;
        // the check must come before. Under Miri this test fails loudly if the order
        // regresses, because the slice construction itself is diagnosed.
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        let image = encode(&[Op::Const(1), Op::Ret]);
        let mut handle = Handle::default();
        assert_eq!(
            moonln_module_load(context, image.as_ptr(), usize::MAX, &mut handle),
            Status::BUDGET_EXCEEDED
        );
        assert_eq!(
            handle,
            Handle::default(),
            "a rejected load must not write the caller's handle"
        );

        // One byte past the documented limit is enough; the check is not a
        // heuristic.
        assert_eq!(
            moonln_module_load(
                context,
                image.as_ptr(),
                moonln_core::MAX_MODULE_BYTES + 1,
                &mut handle
            ),
            Status::BUDGET_EXCEEDED
        );

        // The failure is recorded, not just returned: the diagnostic is where a host
        // looks for the reason.
        let mut diagnostic = Diagnostic::new();
        assert_eq!(
            moonln_context_diagnostic(context, &mut diagnostic),
            Status::OK
        );
        assert_eq!(diagnostic.code, Status::BUDGET_EXCEEDED);
        assert!(diagnostic.message_len > 0);

        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn a_handle_is_scoped_to_its_context() {
        // Handles are `{index, generation}` with no context tag, so the first module
        // of two contexts has the same handle. This test records the consequence
        // rather than leaving it to be discovered: a host that mixes handles across
        // contexts gets another Context's module, not a rejection.
        let mut first: *mut moonln_core::Context = ptr::null_mut();
        let mut second: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut first), Status::OK);
        assert_eq!(moonln_context_create(&mut second), Status::OK);

        let (status, a) = load(first, &[Op::Const(1), Op::Ret]);
        assert_eq!(status, Status::OK);
        let (status, b) = load(second, &[Op::Const(2), Op::Ret]);
        assert_eq!(status, Status::OK);
        assert_eq!(a, b, "the handles collide by construction");

        let mut value: i64 = 0;
        assert_eq!(moonln_module_run(second, a, &mut value), Status::OK);
        assert_eq!(
            value, 2,
            "the foreign handle ran the second context's module"
        );

        assert_eq!(moonln_context_destroy(first), Status::OK);
        assert_eq!(moonln_context_destroy(second), Status::OK);
    }

    #[test]
    fn a_failed_load_leaves_the_handle_untouched() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        let mut handle = Handle {
            index: 7,
            generation: 9,
        };
        let image = encode(&[Op::Const(1), Op::Const(2), Op::Add]);
        assert_eq!(
            moonln_module_load(context, image.as_ptr(), image.len(), &mut handle),
            Status::VERIFY
        );
        assert_eq!(handle.index, 7);
        assert_eq!(handle.generation, 9);

        assert_eq!(moonln_context_destroy(context), Status::OK);
    }

    #[test]
    fn an_empty_module_is_rejected_by_the_verifier() {
        let mut context: *mut moonln_core::Context = ptr::null_mut();
        assert_eq!(moonln_context_create(&mut context), Status::OK);

        let mut handle = Handle::default();
        assert_eq!(
            moonln_module_load(context, ptr::null(), 0, &mut handle),
            Status::VERIFY,
            "a zero-length image decodes to zero instructions and is rejected"
        );

        assert_eq!(moonln_context_destroy(context), Status::OK);
    }
}
