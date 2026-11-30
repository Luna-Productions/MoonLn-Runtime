//! What a handle identifies, and what it does not.
//!
//! A `Handle` is `{index, generation}`. It carries no Context identity, so the
//! first module loaded in every Context is `{0, 1}` and a handle from one Context
//! resolves in another. These tests *pin that behaviour* rather than wishing it
//! away: they are the executable statement of the limitation documented in
//! `ffi/include/moonln.h` and analysed in
//! `docs/03-decisions/ADR-0016-cross-context-handle-identity.md`.
//!
//! When a decision changes the layout, these tests are the migration checklist:
//! each one currently asserts the permissive answer, and each one must be inverted
//! to assert rejection. Until then, an accidental change to handle semantics fails
//! here instead of surprising a host.

use moonln_abi_types::{Handle, Status};
use moonln_core::{encode, Context, Op};

fn module(value: i64) -> Vec<u8> {
    encode(&[Op::Const(value), Op::Ret])
}

#[test]
fn two_contexts_issue_the_same_first_handle() {
    let mut first = Context::new();
    let mut second = Context::new();

    let a = first.load(&module(1)).expect("loads");
    let b = second.load(&module(2)).expect("loads");

    assert_eq!(
        a, b,
        "two independent Contexts issue identical handles; the handle has no Context identity"
    );
    assert_eq!(a.index, 0);
    assert_eq!(a.generation, 1);
}

#[test]
fn a_handle_from_another_context_resolves_to_that_contexts_module() {
    // The hazard, demonstrated: Context B does not reject A's handle. It names
    // B's own module in the same slot, which is a different program.
    let mut first = Context::new();
    let mut second = Context::new();

    let a = first.load(&module(1)).expect("loads");
    let b = second.load(&module(2)).expect("loads");
    assert_eq!(a, b);

    assert_eq!(first.run(a), Ok(1));
    assert_eq!(
        second.run(a),
        Ok(2),
        "B accepted A's handle and ran B's module: no error, a different answer"
    );
}

#[test]
fn a_handle_from_another_context_is_stale_only_when_the_slot_is_empty() {
    // Whether the misuse is detected depends on the other Context's table, not on
    // the handle: an empty slot or a different generation is rejected, an occupied
    // one is not. That is exactly why the current representation cannot promise
    // isolation.
    let mut first = Context::new();
    let mut second = Context::new();

    let a = first.load(&module(1)).expect("loads");
    assert_eq!(
        a,
        Handle {
            index: 0,
            generation: 1
        }
    );

    // B has never loaded anything, so slot 0 is empty and the misuse is caught.
    let error = second.run(a).expect_err("an empty slot is stale");
    assert_eq!(error.status, Status::STALE_HANDLE);

    // Load and unload a module in B: slot 0 now has generation 2, so A's
    // generation-1 handle is stale for a *different* reason, and still not because
    // the Contexts differ.
    let b = second.load(&module(2)).expect("loads");
    second.unload(b).expect("unloads");
    let error = second.run(a).expect_err("an older generation is stale");
    assert_eq!(error.status, Status::STALE_HANDLE);
}

#[test]
fn a_handle_kept_across_context_destruction_names_a_new_module() {
    // A destroyed Context cannot be used again, but its handles can outlive it in
    // host code. A Context created afterwards starts at generation 1 again, so the
    // old handle silently names the new module.
    let a = {
        let mut context = Context::new();
        context.load(&module(7)).expect("loads")
    };

    let mut fresh = Context::new();
    let b = fresh.load(&module(8)).expect("loads");
    assert_eq!(a, b, "a recreated Context reissues the old handle");
    assert_eq!(fresh.run(a), Ok(8));
}

#[test]
fn the_tables_are_independent_even_though_the_handles_are_not() {
    // The isolation that does exist: unloading in one Context does not disturb the
    // other, and slot indices are allocated per Context.
    let mut first = Context::new();
    let mut second = Context::new();

    let a = first.load(&module(1)).expect("loads");
    let b = second.load(&module(2)).expect("loads");
    second.unload(b).expect("unloads");

    assert_eq!(first.run(a), Ok(1), "A is unaffected by B's unload");

    let c = first.load(&module(3)).expect("loads");
    assert_ne!(c, a, "a reloaded slot gets a new generation");
    assert_eq!(first.run(c), Ok(3));
}
