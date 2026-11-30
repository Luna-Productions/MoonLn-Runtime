//! Status codes and failure classes.
//!
//! The numeric values are the ABI (ADR-0004 A11: append-only). The names are the
//! single source of truth for what `moonln_status_name` returns, so the C facade
//! cannot drift from the Rust mapping.

/// A Tier-1 status code.
///
/// Wraps the raw `int32_t` rather than using a Rust enum: an unknown value coming
/// from a newer runtime must be representable, and a Rust enum with 13 variants
/// has no room for one.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Status(i32);

impl Status {
    /// Success.
    pub const OK: Self = Self(0);
    /// A caller-side mistake: null pointer, wrong `struct_size`, a length that
    /// cannot be read. A handle that names nothing is
    /// [`Status::STALE_HANDLE`], and a handle from another Context cannot be
    /// detected at all — see the ABI documentation on `moonln_module_run`.
    pub const INVALID_ARGUMENT: Self = Self(1);
    /// Host and runtime disagree on the ABI major version.
    pub const ABI_MISMATCH: Self = Self(2);
    /// Heap quota or the operating system refused memory.
    pub const OUT_OF_MEMORY: Self = Self(3);
    /// A module failed verification.
    pub const VERIFY: Self = Self(4);
    /// A declared dependency is missing or incompatible.
    pub const MISSING_DEP: Self = Self(5);
    /// The context does not hold the capability the call needs.
    pub const CAPABILITY_DENIED: Self = Self(6);
    /// A grant names a capability this runtime does not provide.
    pub const UNKNOWN_CAPABILITY: Self = Self(7);
    /// The guest faulted at run time.
    pub const TRAP: Self = Self(8);
    /// An instruction, time, stack or allocation budget was exhausted.
    pub const BUDGET_EXCEEDED: Self = Self(9);
    /// The host cancelled the operation.
    pub const CANCELLED: Self = Self(10);
    /// An internal panic was caught at the boundary; the context is poisoned.
    pub const PANIC: Self = Self(11);
    /// The handle's generation no longer matches a live object.
    pub const STALE_HANDLE: Self = Self(12);

    /// Every code defined by this ABI revision, in ascending order.
    pub const ALL: [Self; 13] = [
        Self::OK,
        Self::INVALID_ARGUMENT,
        Self::ABI_MISMATCH,
        Self::OUT_OF_MEMORY,
        Self::VERIFY,
        Self::MISSING_DEP,
        Self::CAPABILITY_DENIED,
        Self::UNKNOWN_CAPABILITY,
        Self::TRAP,
        Self::BUDGET_EXCEEDED,
        Self::CANCELLED,
        Self::PANIC,
        Self::STALE_HANDLE,
    ];

    /// Builds a status from its raw value, including values this revision does
    /// not define. A future runtime may return a code this build has never heard
    /// of, and that must not be an error in itself.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Self {
        Self(raw)
    }

    /// The raw value that crosses the ABI.
    #[must_use]
    pub const fn raw(self) -> i32 {
        self.0
    }

    /// Whether this is [`Status::OK`].
    #[must_use]
    pub const fn is_ok(self) -> bool {
        self.0 == 0
    }

    /// The C identifier, NUL-terminated, exactly as `moonln_status_name` returns
    /// it. Unknown codes yield `b"moonln_e_unknown\0"`.
    #[must_use]
    pub const fn name_bytes(self) -> &'static [u8] {
        match self.0 {
            0 => b"moonln_ok\0",
            1 => b"moonln_e_invalid_argument\0",
            2 => b"moonln_e_abi_mismatch\0",
            3 => b"moonln_e_out_of_memory\0",
            4 => b"moonln_e_verify\0",
            5 => b"moonln_e_missing_dep\0",
            6 => b"moonln_e_capability_denied\0",
            7 => b"moonln_e_unknown_capability\0",
            8 => b"moonln_e_trap\0",
            9 => b"moonln_e_budget_exceeded\0",
            10 => b"moonln_e_cancelled\0",
            11 => b"moonln_e_panic\0",
            12 => b"moonln_e_stale_handle\0",
            _ => b"moonln_e_unknown\0",
        }
    }

    /// The C identifier without its terminator, for logs and messages.
    #[must_use]
    pub fn name(self) -> &'static str {
        let bytes = self.name_bytes();
        match core::str::from_utf8(&bytes[..bytes.len() - 1]) {
            Ok(name) => name,
            // Unreachable: the table is ASCII. Returning a fixed string keeps this
            // function panic-free, which the ABI requires of every entry point.
            Err(_) => "moonln_e_unknown",
        }
    }

    /// Who is expected to fix the failure, per
    /// [error model §2](../../../docs/02-interop/error-model.md).
    ///
    /// Unknown codes are classified as [`FailureClass::RUNTIME`]: a code this
    /// build does not understand is not a reason to keep trusting the context.
    #[must_use]
    pub const fn failure_class(self) -> FailureClass {
        match self.0 {
            0 => FailureClass::NONE,
            1 | 2 | 7 | 12 => FailureClass::HOST,
            4 | 5 | 8 => FailureClass::GUEST,
            3 | 6 | 9 | 10 => FailureClass::ENVIRONMENT,
            _ => FailureClass::RUNTIME,
        }
    }
}

/// Who is expected to fix a failure, which decides whether retrying is
/// meaningful.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct FailureClass(u32);

impl FailureClass {
    /// No failure.
    pub const NONE: Self = Self(0);
    /// The embedding host called the API wrongly.
    pub const HOST: Self = Self(1);
    /// The guest program is invalid or faulted.
    pub const GUEST: Self = Self(2);
    /// Quota, policy, cancellation or operating-system condition.
    pub const ENVIRONMENT: Self = Self(3);
    /// The runtime itself failed; the context cannot be trusted.
    pub const RUNTIME: Self = Self(4);

    /// Builds a class from its raw value.
    #[must_use]
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// The raw value that crosses the ABI.
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// A short lower-case name for logs.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self.0 {
            0 => "none",
            1 => "host",
            2 => "guest",
            3 => "environment",
            4 => "runtime",
            _ => "unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FailureClass, Status};

    #[test]
    fn raw_round_trip() {
        for status in Status::ALL {
            assert_eq!(Status::from_raw(status.raw()), status);
        }
        assert_eq!(FailureClass::from_raw(3), FailureClass::ENVIRONMENT);
        assert_eq!(FailureClass::from_raw(9).name(), "unknown");
    }

    #[test]
    fn names_are_lower_case_ascii() {
        for status in Status::ALL {
            let name = status.name();
            assert!(
                name.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                "{name} must be a lower-case C identifier"
            );
        }
    }

    #[test]
    fn ok_is_the_only_success() {
        assert!(Status::OK.is_ok());
        assert!(!Status::PANIC.is_ok());
        assert!(!Status::from_raw(-1).is_ok());
    }
}
