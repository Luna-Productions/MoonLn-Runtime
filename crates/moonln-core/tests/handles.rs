//! Handle lifetime: the property that makes a host's stale handle harmless.
//!
//! The ABI promises that a handle kept past its object's life resolves to
//! `MOONLN_E_STALE_HANDLE`, never to a dangling pointer and never to the next object
//! in the same slot. That promise rests on three things: the generation is bumped on
//! removal, a slot is only reused with its new generation, and generation zero — the
//! all-zero "no handle" value — is never issued. Each is tested here, at scale,
//! because a table that leaks or reissues a generation is exactly the kind of defect
//! that a two-object test cannot see.

use moonln_abi_types::{Handle, Status};
use moonln_core::{encode, Context, Op, Table};

fn assert_stale<T: core::fmt::Debug>(table: &Table<T>, handle: Handle) {
    let error = table.get(handle).expect_err("must be stale");
    assert_eq!(error.status, Status::STALE_HANDLE);
}

#[test]
fn one_slot_is_reused_forever_without_reissuing_a_generation() {
    let mut table = Table::new();
    let mut previous: Option<Handle> = None;

    for round in 0..5_000 {
        let handle = table.insert(round);
        assert_eq!(handle.index, 0, "round {round}: one live object, one slot");
        assert_ne!(handle.generation, 0, "round {round}: zero is never issued");
        if let Some(old) = previous {
            assert!(
                handle.generation > old.generation,
                "round {round}: generation must advance"
            );
            assert_stale(&table, old);
        }
        assert_eq!(table.len(), 1);
        assert_eq!(table.remove(handle).expect("live"), round);
        assert_eq!(table.len(), 0);
        previous = Some(handle);
    }
}

#[test]
fn interleaved_objects_keep_their_own_values_and_handles() {
    let mut table = Table::new();
    let mut handles: Vec<Handle> = (0..64_i64).map(|value| table.insert(value)).collect();
    assert_eq!(table.len(), 64);

    // Remove every other object; the survivors must still resolve to their values.
    for index in (0..64).step_by(2) {
        assert_eq!(table.remove(handles[index]).expect("live"), index as i64);
        assert_stale(&table, handles[index]);
    }
    for index in (1..64).step_by(2) {
        assert_eq!(*table.get(handles[index]).expect("live"), index as i64);
    }
    assert_eq!(table.len(), 32);

    // Refill: the freed slots are reused, and the new handles do not revive the old.
    let refilled: Vec<Handle> = (0..32_i64).map(|value| table.insert(100 + value)).collect();
    assert_eq!(table.len(), 64);
    for (position, handle) in refilled.iter().enumerate() {
        assert_eq!(*table.get(*handle).expect("live"), 100 + position as i64);
    }
    for index in (0..64).step_by(2) {
        assert_stale(&table, handles[index]);
    }
    handles.extend(refilled);
}

#[test]
fn a_handle_with_the_right_index_and_the_wrong_generation_is_stale() {
    let mut table = Table::new();
    let handle = table.insert(1_i64);
    for generation in [0, 2, 3, u32::MAX] {
        assert_stale(
            &table,
            Handle {
                index: handle.index,
                generation,
            },
        );
    }
}

#[test]
fn the_zero_handle_never_resolves_even_after_reuse() {
    let mut table = Table::new();
    for value in 0..10_i64 {
        let handle = table.insert(value);
        assert_ne!(handle.generation, 0);
        assert_stale(&table, Handle::default());
        table.remove(handle).expect("live");
        assert_stale(&table, Handle::default());
    }
}

#[test]
fn removal_is_not_repeatable_and_returns_the_value_once() {
    let mut table = Table::new();
    let handle = table.insert("value");
    assert_eq!(table.remove(handle).expect("live"), "value");
    assert_eq!(
        table.remove(handle).expect_err("already removed").status,
        Status::STALE_HANDLE
    );
    assert!(table.is_empty());
}

#[test]
fn an_index_never_issued_is_stale() {
    let mut table = Table::new();
    table.insert(1_i64);
    for index in [1, 2, 1_000, u32::MAX] {
        assert_stale(
            &table,
            Handle {
                index,
                generation: 1,
            },
        );
    }
}

#[test]
fn a_context_issues_independent_handles_to_independent_modules() {
    let mut context = Context::new();
    let one = context
        .load(&encode(&[Op::Const(1), Op::Ret]))
        .expect("loads");
    let two = context
        .load(&encode(&[Op::Const(2), Op::Ret]))
        .expect("loads");
    assert_ne!(one, two);
    assert_eq!(context.run(one).expect("runs"), 1);
    assert_eq!(context.run(two).expect("runs"), 2);
    assert_eq!(context.run(one).expect("still runs"), 1);

    context.unload(one).expect("unloads");
    assert_eq!(
        context.run(one).expect_err("stale").status,
        Status::STALE_HANDLE
    );
    assert_eq!(context.run(two).expect("unaffected"), 2);
    assert_eq!(context.module_count(), 1);
}

#[test]
fn a_thousand_load_unload_cycles_do_not_leak_slots() {
    // `module_count` is the observable: if a slot leaked, the count would climb.
    let mut context = Context::new();
    let image = encode(&[Op::Const(7), Op::Ret]);
    let mut previous: Option<Handle> = None;
    for round in 0..1_000 {
        let handle = context.load(&image).expect("loads");
        assert_eq!(context.module_count(), 1, "round {round}");
        assert_eq!(context.run(handle).expect("runs"), 7);
        if let Some(old) = previous {
            assert_eq!(
                context.run(old).expect_err("stale").status,
                Status::STALE_HANDLE,
                "round {round}: the previous handle must be dead"
            );
        }
        context.unload(handle).expect("unloads");
        assert_eq!(context.module_count(), 0, "round {round}");
        previous = Some(handle);
    }
}
