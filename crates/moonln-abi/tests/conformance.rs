//! The published conformance suite must hold through the C ABI.
//!
//! `docs/02-interop/moir-v0-conformance.md` is what a front-end implements against,
//! and a front-end outside Rust reaches the runtime through the nine exported
//! functions. Proving the suite in the core is not enough: the ABI is a facade, and
//! a facade can disagree with what it wraps.
//!
//! So this test parses the same table out of the document and drives the real
//! exported functions with every row: create, load, run, read the diagnostic,
//! destroy. It runs under Miri with the rest of this crate.
//!
//! `include_str!` is used so the test does not depend on the working directory.

use moonln_abi::context_ops::{
    moonln_context_create, moonln_context_destroy, moonln_context_diagnostic, moonln_module_load,
    moonln_module_run,
};
use moonln_abi_types::{Diagnostic, Handle, Status};

const CONFORMANCE: &str = include_str!("../../../docs/02-interop/moir-v0-conformance.md");

/// One `| name | hex | outcome |` row.
fn vectors() -> Vec<(String, Vec<u8>, String)> {
    let mut vectors = Vec::new();
    for line in CONFORMANCE.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("| `") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once("` | `") else {
            continue;
        };
        let Some((hex, rest)) = rest.split_once("` | ") else {
            continue;
        };
        let digits: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        assert_eq!(
            digits.len() % 2,
            0,
            "vector {name} has an odd number of hex digits"
        );
        let image = (0..digits.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&digits[index..index + 2], 16).expect("hex"))
            .collect();
        vectors.push((
            name.to_string(),
            image,
            rest.trim_end_matches('|').trim().to_string(),
        ));
    }
    vectors
}

#[test]
fn every_published_vector_holds_through_the_c_abi() {
    let vectors = vectors();
    assert!(!vectors.is_empty(), "the conformance table must parse");

    for (name, image, expected) in vectors {
        let mut raw = core::ptr::null_mut();
        assert_eq!(moonln_context_create(&mut raw), Status::OK, "vector {name}");

        let mut handle = Handle::default();
        let loaded = moonln_module_load(raw, image.as_ptr(), image.len(), &mut handle);
        let observed = if loaded == Status::OK {
            let mut value: i64 = i64::MIN;
            match moonln_module_run(raw, handle, &mut value) {
                Status::OK => format!("`{value}`"),
                Status::TRAP => "trap".to_string(),
                other => panic!("vector `{name}` failed with {other:?}"),
            }
        } else {
            assert_eq!(
                loaded,
                Status::VERIFY,
                "vector `{name}` must be rejected as VERIFY, not {loaded:?}"
            );
            // A status with no diagnostic behind it is a status the host has to
            // guess at, so every rejection must leave one that names the failure.
            let mut diagnostic = Diagnostic::new();
            assert_eq!(moonln_context_diagnostic(raw, &mut diagnostic), Status::OK);
            assert_eq!(
                diagnostic.code,
                Status::VERIFY,
                "the diagnostic for `{name}` must explain the rejection"
            );
            assert!(
                !diagnostic.message_str().is_empty(),
                "the diagnostic for `{name}` must say what is wrong"
            );
            "rejected".to_string()
        };

        assert_eq!(
            observed, expected,
            "vector `{name}` does not do what the document says, through the ABI"
        );
        assert_eq!(moonln_context_destroy(raw), Status::OK);
    }
}
