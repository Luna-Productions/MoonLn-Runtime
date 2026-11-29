//! C-compatible primitive types shared by the MoonLn runtime and its C ABI.
//!
//! This crate is layer L0 of the architecture
//! ([component boundaries](../../../docs/01-architecture/component-boundaries.md)):
//! it holds only types and constants that must be identical on both sides of the
//! boundary, and it has no dependencies, no allocation and no `unsafe`.
//!
//! The layout of every type here is part of the Tier-1 contract. Each one is
//! asserted against the C header by [`tests`] in this crate and by
//! `ffi/tests/abi_smoke.c`, so a change that would break a C caller fails the
//! build rather than a customer.
//!
//! ```
//! use moonln_abi_types::{Status, AbiVersion};
//!
//! let mut version = AbiVersion::new();
//! version.major = 0;
//! assert!(Status::OK.is_ok());
//! assert_eq!(Status::TRAP.name(), "moonln_e_trap");
//! ```

#![cfg_attr(not(test), no_std)]
#![deny(unsafe_code)]

mod status;
mod types;

pub use status::{FailureClass, Status};
pub use types::{
    AbiVersion, Diagnostic, Handle, Str, ABI_MAJOR, ABI_MINOR, ABI_PATCH, DIAGNOSTIC_MESSAGE_CAP,
};

#[cfg(test)]
mod layout_tests {
    use core::mem::{align_of, offset_of, size_of};

    use crate::{
        AbiVersion, Diagnostic, FailureClass, Handle, Status, Str, DIAGNOSTIC_MESSAGE_CAP,
    };

    // These numbers come from ffi/include/moonln.h. If one of them changes, the
    // C header must change in the same commit and ffi/tests/abi_smoke.c must
    // still compile.

    #[test]
    fn status_is_a_32_bit_code() {
        assert_eq!(size_of::<Status>(), 4);
        assert_eq!(align_of::<Status>(), 4);
    }

    #[test]
    fn failure_class_is_32_bits() {
        assert_eq!(size_of::<FailureClass>(), 4);
        assert_eq!(align_of::<FailureClass>(), 4);
    }

    #[test]
    fn handle_is_index_plus_generation() {
        assert_eq!(size_of::<Handle>(), 8);
        assert_eq!(offset_of!(Handle, index), 0);
        assert_eq!(offset_of!(Handle, generation), 4);
    }

    #[test]
    fn str_is_pointer_plus_length() {
        assert_eq!(size_of::<Str>(), size_of::<usize>() * 2);
        assert_eq!(offset_of!(Str, ptr), 0);
        assert_eq!(offset_of!(Str, len), size_of::<usize>());
    }

    #[test]
    fn abi_version_is_sixteen_bytes() {
        assert_eq!(size_of::<AbiVersion>(), 16);
        assert_eq!(offset_of!(AbiVersion, struct_size), 0);
        assert_eq!(offset_of!(AbiVersion, major), 4);
        assert_eq!(offset_of!(AbiVersion, minor), 8);
        assert_eq!(offset_of!(AbiVersion, patch), 12);
    }

    #[test]
    fn diagnostic_is_544_bytes() {
        assert_eq!(size_of::<Diagnostic>(), 544);
        assert_eq!(offset_of!(Diagnostic, struct_size), 0);
        assert_eq!(offset_of!(Diagnostic, code), 4);
        assert_eq!(offset_of!(Diagnostic, failure_class), 8);
        assert_eq!(offset_of!(Diagnostic, line), 12);
        assert_eq!(offset_of!(Diagnostic, column), 16);
        assert_eq!(offset_of!(Diagnostic, message_len), 20);
        assert_eq!(offset_of!(Diagnostic, ir_offset), 24);
        assert_eq!(offset_of!(Diagnostic, message), 32);
    }

    #[test]
    fn message_capacity_is_part_of_the_abi() {
        assert_eq!(DIAGNOSTIC_MESSAGE_CAP, 512);
        assert_eq!(size_of::<Diagnostic>(), 32 + DIAGNOSTIC_MESSAGE_CAP);
    }

    #[test]
    fn status_codes_are_frozen() {
        // Values are append-only (ADR-0004 A11); renumbering breaks every binding.
        assert_eq!(Status::OK.raw(), 0);
        assert_eq!(Status::INVALID_ARGUMENT.raw(), 1);
        assert_eq!(Status::ABI_MISMATCH.raw(), 2);
        assert_eq!(Status::OUT_OF_MEMORY.raw(), 3);
        assert_eq!(Status::VERIFY.raw(), 4);
        assert_eq!(Status::MISSING_DEP.raw(), 5);
        assert_eq!(Status::CAPABILITY_DENIED.raw(), 6);
        assert_eq!(Status::UNKNOWN_CAPABILITY.raw(), 7);
        assert_eq!(Status::TRAP.raw(), 8);
        assert_eq!(Status::BUDGET_EXCEEDED.raw(), 9);
        assert_eq!(Status::CANCELLED.raw(), 10);
        assert_eq!(Status::PANIC.raw(), 11);
        assert_eq!(Status::STALE_HANDLE.raw(), 12);
    }

    #[test]
    fn every_status_has_a_distinct_name() {
        let mut names: Vec<&str> = Status::ALL.iter().map(|s| s.name()).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "status names must be unique");
        assert_eq!(total, 13);
    }

    #[test]
    fn status_names_match_the_c_identifiers() {
        assert_eq!(Status::OK.name(), "moonln_ok");
        assert_eq!(Status::TRAP.name(), "moonln_e_trap");
        assert_eq!(Status::STALE_HANDLE.name(), "moonln_e_stale_handle");
        assert_eq!(Status::from_raw(9_999).name(), "moonln_e_unknown");
    }

    #[test]
    fn names_are_nul_terminated_for_c() {
        for status in Status::ALL {
            let bytes = status.name_bytes();
            assert_eq!(
                bytes.last(),
                Some(&0),
                "{} must end with NUL",
                status.name()
            );
            assert!(!bytes[..bytes.len() - 1].contains(&0));
        }
    }

    #[test]
    fn failure_classes_follow_the_error_model() {
        assert_eq!(Status::OK.failure_class(), FailureClass::NONE);
        assert_eq!(Status::INVALID_ARGUMENT.failure_class(), FailureClass::HOST);
        assert_eq!(Status::STALE_HANDLE.failure_class(), FailureClass::HOST);
        assert_eq!(
            Status::UNKNOWN_CAPABILITY.failure_class(),
            FailureClass::HOST
        );
        assert_eq!(Status::VERIFY.failure_class(), FailureClass::GUEST);
        assert_eq!(Status::TRAP.failure_class(), FailureClass::GUEST);
        assert_eq!(Status::MISSING_DEP.failure_class(), FailureClass::GUEST);
        assert_eq!(
            Status::OUT_OF_MEMORY.failure_class(),
            FailureClass::ENVIRONMENT
        );
        assert_eq!(
            Status::CAPABILITY_DENIED.failure_class(),
            FailureClass::ENVIRONMENT
        );
        assert_eq!(
            Status::BUDGET_EXCEEDED.failure_class(),
            FailureClass::ENVIRONMENT
        );
        assert_eq!(Status::CANCELLED.failure_class(), FailureClass::ENVIRONMENT);
        assert_eq!(Status::PANIC.failure_class(), FailureClass::RUNTIME);
        // An unknown code is treated as a runtime fault: the context cannot be trusted.
        assert_eq!(Status::from_raw(-1).failure_class(), FailureClass::RUNTIME);
    }

    #[test]
    fn version_constants_match_the_header() {
        assert_eq!(crate::ABI_MAJOR, 0);
        assert_eq!(crate::ABI_MINOR, 1);
        assert_eq!(crate::ABI_PATCH, 0);
    }
}
