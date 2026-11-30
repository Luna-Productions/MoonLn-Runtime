//! The published conformance suite must hold through the C ABI.
//!
//! `docs/02-interop/moir-v0-conformance.md` is what a front-end implements against,
//! and a front-end outside Rust reaches the runtime through the nine exported
//! functions. Proving the suite in the core is not enough: the ABI is a facade, and
//! a facade can disagree with what it wraps.
//!
//! So this test reads the same table through the same strict reader as the core
//! (`crates/moonln-core/tests/support/conformance.rs`, included by path) and drives
//! the real exported functions with every row: create, load, run, read the
//! diagnostic, destroy. It runs under Miri with the rest of this crate.

#[path = "../../moonln-core/tests/support/conformance.rs"]
mod conformance;

use conformance::{parse_published, Outcome};
use moonln_abi::context_ops::{
    moonln_context_create, moonln_context_destroy, moonln_context_diagnostic, moonln_module_load,
    moonln_module_run,
};
use moonln_abi_types::{Diagnostic, Handle, Status};

#[test]
fn every_published_vector_holds_through_the_c_abi() {
    let vectors =
        parse_published().unwrap_or_else(|error| panic!("the suite does not parse: {error}"));

    for vector in &vectors {
        let mut raw = core::ptr::null_mut();
        assert_eq!(
            moonln_context_create(&mut raw),
            Status::OK,
            "vector `{}`",
            vector.id
        );

        let mut handle = Handle::default();
        let loaded =
            moonln_module_load(raw, vector.image.as_ptr(), vector.image.len(), &mut handle);
        let observed = if loaded == Status::OK {
            let mut value: i64 = i64::MIN;
            match moonln_module_run(raw, handle, &mut value) {
                Status::OK => Outcome::Value(value),
                Status::TRAP => Outcome::Trap,
                other => panic!("vector `{}` failed with {other:?}", vector.id),
            }
        } else {
            assert_eq!(
                loaded,
                Status::VERIFY,
                "vector `{}` must be rejected as VERIFY, not {loaded:?}",
                vector.id
            );
            // A status with no diagnostic behind it is a status the host has to
            // guess at, so every rejection must leave one that names the failure.
            let mut diagnostic = Diagnostic::new();
            assert_eq!(moonln_context_diagnostic(raw, &mut diagnostic), Status::OK);
            assert_eq!(
                diagnostic.code,
                Status::VERIFY,
                "the diagnostic for `{}` must explain the rejection",
                vector.id
            );
            assert!(
                !diagnostic.message_str().is_empty(),
                "the diagnostic for `{}` must say what is wrong",
                vector.id
            );
            Outcome::Rejected
        };

        assert_eq!(
            observed, vector.outcome,
            "vector `{}` does not do what the document says, through the ABI",
            vector.id
        );
        assert_eq!(moonln_context_destroy(raw), Status::OK);
    }

    assert!(
        vectors.len() >= 16,
        "the published suite has {} vectors; the reviewed ledger had 16",
        vectors.len()
    );
}
