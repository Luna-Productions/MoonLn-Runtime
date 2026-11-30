//! The Context: the unit of isolation a host embeds.
//!
//! One Context owns its modules, its handle table and its last diagnostic.
//!
//! The ABI documents a Context as usable from any thread but never concurrently.
//! That is expressed here by requiring `&mut self` for every operation that touches
//! guest state, rather than by a lock: the borrow checker makes concurrent mutation
//! impossible to write, while a lock would hide the same host bug instead of
//! reporting it. Read-only inspection (`diagnostic`, `is_poisoned`, `module_count`)
//! takes `&self`, so `Context` is `Send` and `Sync` — a Context can be created on
//! one thread and driven from another, and a shared reference can be read from
//! several. `tests/threading.rs` asserts both properties, so a future field that
//! breaks them fails to compile rather than failing in a host.

use moonln_abi_types::{Diagnostic, Handle, Status};

use crate::error::Error;
use crate::handles::Table;
use crate::interp::{run, DEFAULT_STEP_BUDGET};
use crate::moir::Program;
use crate::verify::verify;

/// A runtime Context.
#[derive(Debug)]
pub struct Context {
    modules: Table<Program>,
    poisoned: bool,
    last_error: Option<Error>,
}

impl Context {
    /// Creates an empty Context.
    #[must_use]
    pub fn new() -> Self {
        Self {
            modules: Table::new(),
            poisoned: false,
            last_error: None,
        }
    }

    /// Whether a contained panic has made this Context unusable.
    #[must_use]
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    /// Number of loaded modules.
    #[must_use]
    pub fn module_count(&self) -> usize {
        self.modules.len()
    }

    /// Records a failure and returns it, for the `?` style used by callers.
    pub fn record(&mut self, error: Error) -> Error {
        self.last_error = Some(error.clone());
        error
    }

    /// Records a failure and marks the Context unusable.
    ///
    /// Called only when a panic was caught at the boundary: after a panic the
    /// runtime's invariants are unknown, so the contract is to destroy the Context
    /// rather than to attempt recovery (ADR-0014 §4).
    pub fn poison(&mut self, error: Error) -> Error {
        self.poisoned = true;
        self.record(error)
    }

    /// The most recent failure, or an all-zero diagnostic when there is none.
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        match &self.last_error {
            Some(error) => error.to_diagnostic(),
            None => Diagnostic::new(),
        }
    }

    /// Decodes, verifies and registers a module.
    ///
    /// Verification happens before the module enters the table, so a rejected
    /// module leaves no trace and cannot be run by accident.
    pub fn load(&mut self, bytes: &[u8]) -> Result<Handle, Error> {
        self.ensure_usable()?;
        let program = Program::decode(bytes).map_err(|error| self.record(error))?;
        verify(&program).map_err(|error| self.record(error))?;
        Ok(self.modules.insert(program))
    }

    /// Removes a module and invalidates its handle.
    pub fn unload(&mut self, handle: Handle) -> Result<(), Error> {
        self.ensure_usable()?;
        self.modules
            .remove(handle)
            .map(|_| ())
            .map_err(|error| self.record(error))
    }

    /// Runs a module with the default step budget.
    pub fn run(&mut self, handle: Handle) -> Result<i64, Error> {
        self.run_with_budget(handle, DEFAULT_STEP_BUDGET)
    }

    /// Runs a module with an explicit step budget.
    ///
    /// A trap does not poison the Context: the guest's data may be arbitrary but
    /// the runtime is consistent, so other modules may still run (error model §3).
    pub fn run_with_budget(&mut self, handle: Handle, budget: u64) -> Result<i64, Error> {
        self.ensure_usable()?;
        let result = match self.modules.get(handle) {
            Ok(program) => run(program, budget),
            Err(error) => Err(error),
        };
        result.map_err(|error| self.record(error))
    }

    fn ensure_usable(&self) -> Result<(), Error> {
        if self.poisoned {
            return Err(Error::new(
                Status::PANIC,
                "context is poisoned after a panic; destroy it",
            ));
        }
        Ok(())
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use moonln_abi_types::Status;

    use super::Context;
    use crate::error::Error;
    use crate::moir::{program, Op};

    fn module(ops: &[Op]) -> Vec<u8> {
        program(ops).encode()
    }

    #[test]
    fn a_loaded_module_runs_and_returns_its_value() {
        let mut context = Context::new();
        let handle = context
            .load(&module(&[Op::Const(6), Op::Const(7), Op::Mul, Op::Ret]))
            .expect("loads");
        assert_eq!(context.run(handle).expect("runs"), 42);
        assert_eq!(context.module_count(), 1);
    }

    #[test]
    fn a_rejected_module_is_not_loaded() {
        let mut context = Context::new();
        let error = context
            .load(&module(&[Op::Const(1), Op::Const(2), Op::Add]))
            .expect_err("rejected");
        assert_eq!(error.status, Status::VERIFY);
        assert_eq!(context.module_count(), 0);
        assert_eq!(context.diagnostic().code, Status::VERIFY);
    }

    #[test]
    fn a_trap_is_recorded_and_leaves_the_context_usable() {
        let mut context = Context::new();
        let bad = context
            .load(&module(&[Op::Const(1), Op::Const(0), Op::Div, Op::Ret]))
            .expect("loads");
        let good = context
            .load(&module(&[Op::Const(2), Op::Const(2), Op::Add, Op::Ret]))
            .expect("loads");

        assert_eq!(context.run(bad).expect_err("traps").status, Status::TRAP);
        assert!(!context.is_poisoned());
        assert_eq!(context.diagnostic().code, Status::TRAP);
        assert_eq!(context.run(good).expect("still usable"), 4);
    }

    #[test]
    fn a_later_success_does_not_erase_the_last_failure() {
        // The header documents this: the diagnostic is the most recent failure, and
        // a host reads it right after the call that failed. Clearing it on success
        // would make "read the diagnostic after an error" racy for no benefit.
        let mut context = Context::new();
        context
            .load(&module(&[Op::Const(1), Op::Const(2), Op::Add]))
            .expect_err("rejected");
        assert_eq!(context.diagnostic().code, Status::VERIFY);

        let handle = context
            .load(&module(&[Op::Const(1), Op::Ret]))
            .expect("loads");
        assert_eq!(context.run(handle).expect("runs"), 1);
        assert_eq!(
            context.diagnostic().code,
            Status::VERIFY,
            "a successful call must not rewrite the record"
        );
    }

    #[test]
    fn a_fresh_context_has_a_zero_diagnostic() {
        let diagnostic = Context::new().diagnostic();
        assert_eq!(diagnostic.code, Status::OK);
        assert_eq!(diagnostic.ir_offset, 0);
        assert_eq!(diagnostic.message_len, 0);
    }

    #[test]
    fn an_unloaded_handle_is_stale() {
        let mut context = Context::new();
        let handle = context
            .load(&module(&[Op::Const(1), Op::Ret]))
            .expect("loads");
        context.unload(handle).expect("unloads");
        assert_eq!(
            context.run(handle).expect_err("stale").status,
            Status::STALE_HANDLE
        );
        assert_eq!(context.module_count(), 0);
    }

    #[test]
    fn a_poisoned_context_refuses_every_operation() {
        let mut context = Context::new();
        let handle = context
            .load(&module(&[Op::Const(1), Op::Ret]))
            .expect("loads");
        context.poison(Error::new(Status::PANIC, "boom"));

        assert!(context.is_poisoned());
        for result in [
            context.load(&module(&[Op::Const(1), Op::Ret])).map(|_| ()),
            context.unload(handle),
            context.run(handle).map(|_| ()),
        ] {
            assert_eq!(result.expect_err("poisoned").status, Status::PANIC);
        }
    }

    #[test]
    fn the_budget_is_per_run_and_not_sticky() {
        let mut context = Context::new();
        let handle = context
            .load(&module(&[Op::Const(1), Op::Ret]))
            .expect("loads");
        assert_eq!(
            context
                .run_with_budget(handle, 0)
                .expect_err("budget")
                .status,
            Status::BUDGET_EXCEEDED
        );
        assert_eq!(context.run(handle).expect("runs again"), 1);
    }

    #[test]
    fn an_empty_diagnostic_is_all_zero() {
        let context = Context::new();
        let diagnostic = context.diagnostic();
        assert_eq!(diagnostic.code, Status::OK);
        assert_eq!(diagnostic.message_len, 0);
        assert_eq!(diagnostic.ir_offset, 0);
    }
}
