//! The threading contract, as a compile-time and run-time test.
//!
//! The ABI documents a Context as usable from any thread but never concurrently.
//! That promise has two halves, and both are checkable:
//!
//! * `Send` — a Context can be moved to another thread, so a host may create it on
//!   one thread and run modules on another. This is what the ABI promises, and a
//!   regression here (an `Rc` field, a raw pointer) would be a breaking change for
//!   every host.
//! * `Sync` — `&Context` may be shared, which exposes only the read-only
//!   inspection methods. Mutation requires `&mut Context`, so the borrow checker
//!   makes "never concurrently" a compile-time property for mutation while leaving
//!   diagnostics readable from several threads.
//!
//! These are asserted rather than assumed: if someone later adds a field that
//! breaks either property, the test stops compiling, which is the earliest
//! possible warning.

use std::sync::Arc;
use std::thread;

use moonln_core::{encode, Context, Op};

fn assert_send<T: Send>() {}
fn assert_sync<T: Sync>() {}

#[test]
fn a_context_is_send_and_sync() {
    assert_send::<Context>();
    assert_sync::<Context>();
}

#[test]
fn a_context_can_be_moved_to_another_thread() {
    let image = encode(&[Op::Const(6), Op::Const(7), Op::Mul, Op::Ret]);
    let mut context = Context::new();
    let module = context.load(&image).expect("verified");

    let result = thread::spawn(move || {
        let value = context.run(module).expect("runs on the other thread");
        // Unloading and dropping on a foreign thread must also be sound: the ABI
        // does not require a Context to be destroyed where it was created.
        context.unload(module).expect("unloads");
        value
    })
    .join()
    .expect("no panic crosses the thread boundary");

    assert_eq!(result, 42);
}

#[test]
fn independent_contexts_run_in_parallel() {
    let workers = 8;
    let rounds = 250;

    let handles: Vec<_> = (0..workers)
        .map(|worker| {
            thread::spawn(move || {
                let image = encode(&[Op::Const(worker as i64 + 1), Op::Const(3), Op::Mul, Op::Ret]);
                for _ in 0..rounds {
                    let mut context = Context::new();
                    let module = context.load(&image).expect("verified");
                    let value = context.run(module).expect("runs");
                    assert_eq!(value, (worker as i64 + 1) * 3);
                    assert_eq!(context.module_count(), 1);
                    context.unload(module).expect("unloads");
                    assert_eq!(context.module_count(), 0);
                }
                worker
            })
        })
        .collect();

    let mut finished: Vec<usize> = handles
        .into_iter()
        .map(|handle| handle.join().expect("no worker panics"))
        .collect();
    finished.sort_unstable();
    assert_eq!(finished, (0..workers).collect::<Vec<_>>());
}

#[test]
fn a_shared_context_can_be_inspected_from_several_threads() {
    // Read-only sharing is sound because every mutating method takes `&mut self`.
    // The test is what keeps that claim honest: it would stop compiling the day a
    // mutation hides behind `&self`.
    let image = encode(&[Op::Const(1), Op::Ret]);
    let mut context = Context::new();
    context.load(&image).expect("verified");
    let shared = Arc::new(context);

    let readers: Vec<_> = (0..4)
        .map(|_| {
            let view = Arc::clone(&shared);
            thread::spawn(move || {
                assert_eq!(view.module_count(), 1);
                assert!(!view.is_poisoned());
                view.diagnostic().code.name()
            })
        })
        .collect();

    for reader in readers {
        assert_eq!(reader.join().expect("no reader panics"), "moonln_ok");
    }
}
