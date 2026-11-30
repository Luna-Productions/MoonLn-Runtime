//! Tier-1 C ABI facade for the MoonLn runtime.
//!
//! This crate exports the symbols declared in `ffi/include/moonln.h`: version
//! negotiation, status naming and classification, and the Context and module
//! operations that make up the first executable slice. Value, capability,
//! dependency and streaming operations are not declared yet.
//!
//! Rules that apply to every function in this crate (ADR-0004):
//!
//! * a panic never crosses the boundary: each entry point is wrapped in
//!   [`catch_unwind`] and a caught panic becomes [`Status::PANIC`];
//! * arguments are validated before anything is written, so a rejected call has
//!   no side effect;
//! * no global mutable state: every Context is owned by a caller-held pointer;
//! * every symbol is `extern "C"`, `#[no_mangle]` and prefixed `moonln_`.

#![deny(unsafe_op_in_unsafe_fn)]
#![deny(missing_docs)]

use core::ffi::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use moonln_abi_types::{AbiVersion, FailureClass, Status, ABI_MAJOR, ABI_MINOR, ABI_PATCH};

pub mod context_ops;

/// Runs `body`, converting a panic into [`Status::PANIC`].
///
/// `AssertUnwindSafe` is correct here because the only state a call can touch is
/// the caller's output buffer, and a panicking implementation never leaves a
/// partially written result: each function validates first and writes last.
fn guard(body: impl FnOnce() -> Status) -> Status {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(Status::PANIC)
}

/// Writes the ABI version implemented by this runtime.
///
/// # Arguments
///
/// `out` must be non-null and point to writable storage owned by the caller. Its
/// `struct_size` field must be set to at least `sizeof(moonln_abi_version_t)`;
/// a larger value is accepted so a host built against a newer minor version keeps
/// working, and the extra bytes are left untouched.
///
/// # Returns
///
/// [`Status::OK`] on success, [`Status::INVALID_ARGUMENT`] if `out` is null or
/// `struct_size` is too small, [`Status::PANIC`] if the implementation panicked.
///
/// The host compares the returned `major` with the `MOONLN_ABI_MAJOR` it was
/// compiled against and refuses to continue on a mismatch. This function cannot
/// detect that mismatch itself: the host never transmits its own version.
///
/// # Safety
///
/// The caller guarantees that `out` is either null or points to a valid,
/// writable `AbiVersion` for the duration of the call.
///
/// # Thread safety
///
/// Thread-safe: no state is read or written outside the caller's buffer.
#[no_mangle]
pub extern "C" fn moonln_abi_version(out: *mut AbiVersion) -> Status {
    guard(|| abi_version(out))
}

/// Writes the version into `out`, without the panic guard.
fn abi_version(out: *mut AbiVersion) -> Status {
    if out.is_null() {
        return Status::INVALID_ARGUMENT;
    }

    // SAFETY: `out` is non-null, and the caller's contract (documented on the
    // public wrapper) guarantees it points to a writable `AbiVersion`.
    let out = unsafe { &mut *out };

    if (out.struct_size as usize) < core::mem::size_of::<AbiVersion>() {
        return Status::INVALID_ARGUMENT;
    }

    out.major = ABI_MAJOR;
    out.minor = ABI_MINOR;
    out.patch = ABI_PATCH;
    Status::OK
}

/// Returns the stable, lower-case C identifier for a status code.
///
/// The returned pointer refers to a static, NUL-terminated string that lives for
/// the lifetime of the process; the caller must not free it. Unknown codes yield
/// `"moonln_e_unknown"`, and the function never returns null.
///
/// # Thread safety
///
/// Thread-safe: the strings are immutable statics and no context is involved.
#[no_mangle]
pub extern "C" fn moonln_status_name(code: Status) -> *const c_char {
    // The mapping is a `match` over a static table and cannot panic, but the
    // guard is kept because ADR-0004 A5 applies to every entry point: a future
    // change that introduces a panic must degrade, not unwind into C.
    catch_unwind(AssertUnwindSafe(|| {
        code.name_bytes().as_ptr().cast::<c_char>()
    }))
    .unwrap_or_else(|_| Status::PANIC.name_bytes().as_ptr().cast::<c_char>())
}

/// Classifies a status code for the host.
///
/// The class answers "who is expected to fix this?", which is what decides
/// whether retrying is meaningful (error model §2). It is a pure function: no
/// Context, no state, no failure.
///
/// An unknown code is classified as `MOONLN_CLASS_RUNTIME`, because a code this
/// build does not understand is not a reason to keep trusting the Context.
///
/// Thread safety: thread-safe, no Context required.
#[no_mangle]
pub extern "C" fn moonln_status_class(code: Status) -> u32 {
    // Cannot panic: the mapping is a match over constants. The guard keeps the
    // ADR-0004 A5 promise uniform across entry points.
    catch_unwind(AssertUnwindSafe(|| code.failure_class().raw()))
        .unwrap_or(FailureClass::RUNTIME.raw())
}

#[cfg(test)]
mod tests {
    use core::ffi::CStr;

    use moonln_abi_types::{AbiVersion, Status, ABI_MAJOR, ABI_MINOR, ABI_PATCH};

    use super::{moonln_abi_version, moonln_status_name};

    #[test]
    fn version_is_written_for_a_valid_buffer() {
        let mut version = AbiVersion::new();
        assert_eq!(moonln_abi_version(&mut version), Status::OK);
        assert_eq!(version.major, ABI_MAJOR);
        assert_eq!(version.minor, ABI_MINOR);
        assert_eq!(version.patch, ABI_PATCH);
    }

    #[test]
    fn null_output_is_rejected() {
        assert_eq!(
            moonln_abi_version(core::ptr::null_mut()),
            Status::INVALID_ARGUMENT
        );
    }

    #[test]
    fn small_struct_size_is_rejected_without_writing() {
        let mut version = AbiVersion::new();
        version.struct_size = 4;
        assert_eq!(moonln_abi_version(&mut version), Status::INVALID_ARGUMENT);
        assert_eq!(version.major, 0);
        assert_eq!(version.minor, 0);
        assert_eq!(version.patch, 0);
    }

    #[test]
    fn larger_struct_size_is_accepted_for_forward_compatibility() {
        let mut version = AbiVersion::new();
        version.struct_size += 16;
        assert_eq!(moonln_abi_version(&mut version), Status::OK);
        assert_eq!(version.major, ABI_MAJOR);
    }

    #[test]
    fn status_names_are_nul_terminated_and_stable() {
        let first = moonln_status_name(Status::TRAP);
        let second = moonln_status_name(Status::TRAP);
        assert_eq!(first, second, "the same code must yield the same pointer");
        // SAFETY: `moonln_status_name` always returns a valid NUL-terminated static.
        let text = unsafe { CStr::from_ptr(first) };
        assert_eq!(text.to_str().expect("ASCII"), "moonln_e_trap");
    }

    #[test]
    fn unknown_codes_map_to_unknown_name() {
        // SAFETY: as above; the function never returns null.
        let text = unsafe { CStr::from_ptr(moonln_status_name(Status::from_raw(4242))) };
        assert_eq!(text.to_str().expect("ASCII"), "moonln_e_unknown");
    }

    #[test]
    fn every_documented_code_has_its_own_name() {
        let mut seen = Vec::new();
        for status in Status::ALL {
            // SAFETY: as above.
            let text = unsafe { CStr::from_ptr(moonln_status_name(status)) };
            seen.push(text.to_str().expect("ASCII").to_string());
        }
        let total = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), total);
    }
}

/// Compares the numbers in this crate with the numbers in the C headers.
///
/// The conformance programs prove that the codes *behave* consistently, which
/// only covers the codes a test happens to exercise. These tests compare the
/// declarations themselves, so adding a code to one side and not the other fails
/// here, in the commit that does it, rather than in a host that meets the new code
/// first.
#[cfg(test)]
mod contract_tests {
    use moonln_abi_types::{FailureClass, Status, ABI_MAJOR, ABI_MINOR, ABI_PATCH};

    const HEADER: &str = include_str!("../../../ffi/include/moonln.h");
    const VERSION_HEADER: &str = include_str!("../../../ffi/include/moonln_version.h");

    /// `MOONLN_X = 3` entries, from either enum in the header.
    fn enum_entries(header: &str) -> Vec<(String, i64)> {
        header
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                if !line.starts_with("MOONLN_") {
                    return None;
                }
                let (name, value) = line.split_once('=')?;
                // An entry may be followed by a `/* ... */` note on the same line.
                let value = value.split("/*").next().unwrap_or(value);
                let value = value.trim().trim_end_matches(',').trim();
                Some((name.trim().to_string(), value.parse().ok()?))
            })
            .collect()
    }

    fn define(header: &str, name: &str) -> Option<i64> {
        header.lines().find_map(|line| {
            let rest = line.trim().strip_prefix("#define ")?;
            let (defined, value) = rest.split_once(char::is_whitespace)?;
            (defined == name)
                .then(|| value.trim().trim_matches('"').parse().ok())
                .flatten()
        })
    }

    #[test]
    fn every_status_code_has_the_number_the_header_gives_it() {
        let entries = enum_entries(HEADER);
        for status in Status::ALL {
            let name = status.name().to_ascii_uppercase();
            let declared = entries
                .iter()
                .find(|(entry, _)| *entry == name)
                .unwrap_or_else(|| panic!("{name} is missing from ffi/include/moonln.h"));
            assert_eq!(
                declared.1,
                i64::from(status.raw()),
                "{name} is {} in the header and {} in Rust",
                declared.1,
                status.raw()
            );
        }
    }

    #[test]
    fn the_header_declares_no_status_code_this_build_does_not_know() {
        let declared: Vec<String> = enum_entries(HEADER)
            .into_iter()
            .map(|(name, _)| name)
            .filter(|name| name == "MOONLN_OK" || name.starts_with("MOONLN_E_"))
            .collect();
        let known: Vec<String> = Status::ALL
            .iter()
            .map(|status| status.name().to_ascii_uppercase())
            .collect();
        assert_eq!(
            declared, known,
            "the header's status codes and Status::ALL must be the same list, in the same order"
        );
    }

    #[test]
    fn every_failure_class_has_the_number_the_header_gives_it() {
        let entries = enum_entries(HEADER);
        for class in [
            FailureClass::NONE,
            FailureClass::HOST,
            FailureClass::GUEST,
            FailureClass::ENVIRONMENT,
            FailureClass::RUNTIME,
        ] {
            let name = format!("MOONLN_CLASS_{}", class.name().to_ascii_uppercase());
            let declared = entries
                .iter()
                .find(|(entry, _)| *entry == name)
                .unwrap_or_else(|| panic!("{name} is missing from ffi/include/moonln.h"));
            assert_eq!(
                declared.1,
                i64::from(class.raw()),
                "{name} is {} in the header and {} in Rust",
                declared.1,
                class.raw()
            );
        }
    }

    #[test]
    fn the_abi_version_matches_the_version_header() {
        assert_eq!(
            define(VERSION_HEADER, "MOONLN_ABI_MAJOR"),
            Some(i64::from(ABI_MAJOR))
        );
        assert_eq!(
            define(VERSION_HEADER, "MOONLN_ABI_MINOR"),
            Some(i64::from(ABI_MINOR))
        );
        assert_eq!(
            define(VERSION_HEADER, "MOONLN_ABI_PATCH"),
            Some(i64::from(ABI_PATCH))
        );

        let expected = format!("{ABI_MAJOR}.{ABI_MINOR}.{ABI_PATCH}");
        assert!(
            VERSION_HEADER.contains(&format!("\"{expected}\"")),
            "MOONLN_ABI_VERSION_STRING must be \"{expected}\""
        );
    }
}
