//! The MoonLn runtime core: contexts, handles, the MoIR verifier and interpreter.
//!
//! Layer L1 of the architecture. This crate is where guest code is actually
//! handled; the C ABI in `moonln-abi` is a facade over it, and a Rust host API will
//! be a second facade over the same types.
//!
//! What is here today is the smallest honest vertical slice: a Context with a
//! generation-checked handle table, a decoder and verifier for MoIR v0, and an
//! interpreter for that instruction set. There is no heap, no collector, no
//! capability check and no dependency resolution yet — those are Phase 2 and
//! Phase 3 work, and pretending otherwise in code would be worse than leaving them
//! absent.
//!
//! ```
//! use moonln_core::{encode, Context, Op};
//!
//! let image = encode(&[Op::Const(2), Op::Const(3), Op::Mul, Op::Ret]);
//! let mut context = Context::new();
//! let module = context.load(&image).expect("verified");
//! assert_eq!(context.run(module).expect("runs"), 6);
//! ```
//!
//! Deliberate properties:
//!
//! * no `unsafe`: the crate is safe Rust, which `archcheck` enforces by keeping
//!   `moonln-core` out of the `unsafe` allow-list;
//! * no external dependency: the only crate it uses is `moonln-abi-types`, so the
//!   runtime's dependency graph stays auditable;
//! * no global state: every operation takes `&mut Context`, which is why the ABI
//!   can promise a Context is usable from any thread but not concurrently.

#![deny(missing_docs)]

pub mod context;
pub mod error;
pub mod handles;
pub mod interp;
pub mod moir;
pub mod verify;

pub use context::Context;
pub use error::Error;
pub use handles::Table;
pub use interp::{run, DEFAULT_STEP_BUDGET};
pub use moir::{program, Instr, Op, Program, HEADER_BYTES, MAGIC, MAX_MODULE_BYTES, VERSION};
pub use verify::{verify, MAX_STACK};

/// Encodes a program from its operations, for hosts that build modules in code.
#[must_use]
pub fn encode(ops: &[Op]) -> Vec<u8> {
    program(ops).encode()
}
