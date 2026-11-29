//! POD types that cross the Tier-1 boundary.
//!
//! Every struct here mirrors a `typedef struct` in `ffi/include/moonln.h`. The
//! layouts are asserted in `lib.rs` and in `ffi/tests/abi_smoke.c`; nothing here
//! allocates, owns memory or has a destructor.

use crate::status::{FailureClass, Status};

/// ABI major version: incompatible changes only.
pub const ABI_MAJOR: u32 = 0;
/// ABI minor version: additive changes only.
pub const ABI_MINOR: u32 = 1;
/// ABI patch version: no layout or behavioural change.
pub const ABI_PATCH: u32 = 0;

/// Capacity of [`Diagnostic::message`], in bytes. Part of the ABI.
pub const DIAGNOSTIC_MESSAGE_CAP: usize = 512;

/// A generation-checked reference to a runtime object.
///
/// Passed by value. Resolved through the context's handle table, so a stale
/// generation produces [`Status::STALE_HANDLE`] instead of a use-after-free
/// (ADR-0003).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Handle {
    /// Slot in the context's handle table.
    pub index: u32,
    /// Generation of the object that occupied the slot.
    pub generation: u32,
}

/// A borrowed UTF-8 string: pointer plus length, never NUL-terminated.
///
/// The bytes are owned by the runtime and valid only for the duration of the
/// call that produced them, unless the producing function documents otherwise.
/// The pointer may be null only when `len` is zero.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Str {
    /// First byte of the string.
    pub ptr: *const u8,
    /// Length in bytes, excluding any terminator.
    pub len: usize,
}

/// Version information written by `moonln_abi_version`.
///
/// `struct_size` is set by the caller before the call, so a newer runtime can
/// detect an older host and truncate instead of overrunning (ADR-0004 A7).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AbiVersion {
    /// Size of this struct, set by the caller.
    pub struct_size: u32,
    /// Major version.
    pub major: u32,
    /// Minor version.
    pub minor: u32,
    /// Patch version.
    pub patch: u32,
}

impl AbiVersion {
    /// An empty version with `struct_size` already filled in, ready to pass.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            major: 0,
            minor: 0,
            patch: 0,
        }
    }
}

/// The reason the last operation on a context failed.
///
/// Copied into caller storage, so it has no lifetime: a host may keep it
/// indefinitely. `message` is UTF-8, **not** NUL-terminated; use `message_len`.
/// See [error model §4](../../../docs/02-interop/error-model.md).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Diagnostic {
    /// Size of this struct, set by the caller.
    pub struct_size: u32,
    /// The status this diagnostic explains.
    pub code: Status,
    /// Who is expected to fix the failure.
    pub failure_class: FailureClass,
    /// Source line, or 0 when unknown.
    pub line: u32,
    /// Source column, or 0 when unknown.
    pub column: u32,
    /// Bytes of UTF-8 in `message`.
    pub message_len: u32,
    /// Byte offset in the module's IR, or 0 when unknown.
    pub ir_offset: u64,
    /// Human-readable message, not NUL-terminated.
    pub message: [u8; DIAGNOSTIC_MESSAGE_CAP],
}

impl Diagnostic {
    /// An empty diagnostic with `struct_size` already filled in.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            struct_size: core::mem::size_of::<Self>() as u32,
            code: Status::OK,
            failure_class: FailureClass::NONE,
            line: 0,
            column: 0,
            message_len: 0,
            ir_offset: 0,
            message: [0; DIAGNOSTIC_MESSAGE_CAP],
        }
    }

    /// The message as a string slice, or `""` when it is not valid UTF-8.
    ///
    /// Invalid UTF-8 is a runtime defect, not a host error, so this never panics.
    #[must_use]
    pub fn message_str(&self) -> &str {
        let len = (self.message_len as usize).min(DIAGNOSTIC_MESSAGE_CAP);
        core::str::from_utf8(&self.message[..len]).unwrap_or("")
    }
}

impl Default for Diagnostic {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{AbiVersion, Diagnostic, Status, DIAGNOSTIC_MESSAGE_CAP};

    #[test]
    fn new_fills_struct_size() {
        assert_eq!(
            AbiVersion::new().struct_size as usize,
            core::mem::size_of::<AbiVersion>()
        );
        assert_eq!(
            Diagnostic::new().struct_size as usize,
            core::mem::size_of::<Diagnostic>()
        );
    }

    #[test]
    fn message_str_respects_message_len() {
        let mut diagnostic = Diagnostic::new();
        diagnostic.message[..4].copy_from_slice(b"trap");
        diagnostic.message_len = 4;
        assert_eq!(diagnostic.message_str(), "trap");
    }

    #[test]
    fn message_str_clamps_out_of_range_length() {
        let mut diagnostic = Diagnostic::new();
        diagnostic.message_len = u32::MAX;
        // The length is clamped to the buffer, so the slice is the 512 zero bytes
        // and never a read past the array.
        assert_eq!(diagnostic.message_str().len(), DIAGNOSTIC_MESSAGE_CAP);
    }

    #[test]
    fn message_str_rejects_invalid_utf8_without_panicking() {
        let mut diagnostic = Diagnostic::new();
        diagnostic.message[0] = 0xff;
        diagnostic.message_len = 1;
        assert_eq!(diagnostic.message_str(), "");
    }

    #[test]
    fn diagnostic_default_is_empty_and_ok() {
        let diagnostic = Diagnostic::default();
        assert_eq!(diagnostic.code, Status::OK);
        assert_eq!(diagnostic.message_len, 0);
        assert_eq!(diagnostic.message.len(), DIAGNOSTIC_MESSAGE_CAP);
    }
}
