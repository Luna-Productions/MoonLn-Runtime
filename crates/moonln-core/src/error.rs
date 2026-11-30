//! The internal failure type and its translation to a Tier-1 diagnostic.

use moonln_abi_types::{Diagnostic, Status};

/// A failure inside the runtime, before it becomes a status code.
///
/// Carries what the host needs to act: the code, the failure class it implies,
/// a message and — when the failure is attributable to a module — the byte
/// offset of the offending instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Tier-1 status code.
    pub status: Status,
    /// Human-readable cause. Kept short: it is truncated into 512 bytes.
    pub message: String,
    /// Byte offset in the module's IR, or 0 when not attributable.
    pub ir_offset: u64,
}

impl Error {
    /// A failure with no IR position.
    pub fn new(status: Status, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            ir_offset: 0,
        }
    }

    /// A failure attributable to a byte offset in a module.
    pub fn at(status: Status, ir_offset: u64, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            ir_offset,
        }
    }

    /// A verification failure, which never invalidates the Context.
    pub fn verify(ir_offset: u64, message: impl Into<String>) -> Self {
        Self::at(Status::VERIFY, ir_offset, message)
    }

    /// A guest trap: deterministic, reproducible on every run and target.
    pub fn trap(ir_offset: u64, message: impl Into<String>) -> Self {
        Self::at(Status::TRAP, ir_offset, message)
    }

    /// Writes this failure into caller-owned diagnostic storage.
    ///
    /// The message is truncated at a UTF-8 boundary when it does not fit, so the
    /// result is always valid UTF-8 and `message_len` never exceeds the capacity.
    #[must_use]
    pub fn to_diagnostic(&self) -> Diagnostic {
        let mut diagnostic = Diagnostic::new();
        diagnostic.code = self.status;
        diagnostic.failure_class = self.status.failure_class();
        diagnostic.ir_offset = self.ir_offset;
        let bytes = self.message.as_bytes();
        let capacity = diagnostic.message.len();
        let mut len = bytes.len().min(capacity);
        while len > 0 && !self.message.is_char_boundary(len) {
            len -= 1;
        }
        diagnostic.message[..len].copy_from_slice(&bytes[..len]);
        diagnostic.message_len = len as u32;
        diagnostic
    }
}

#[cfg(test)]
mod tests {
    use moonln_abi_types::{FailureClass, Status, DIAGNOSTIC_MESSAGE_CAP};

    use super::Error;

    #[test]
    fn class_comes_from_the_status_code() {
        assert_eq!(
            Error::verify(0, "x").to_diagnostic().failure_class,
            FailureClass::GUEST
        );
        assert_eq!(
            Error::trap(0, "x").to_diagnostic().failure_class,
            FailureClass::GUEST
        );
        assert_eq!(
            Error::new(Status::PANIC, "x").to_diagnostic().failure_class,
            FailureClass::RUNTIME
        );
    }

    #[test]
    fn message_is_copied_with_its_length() {
        let diagnostic = Error::verify(7, "bad opcode").to_diagnostic();
        assert_eq!(diagnostic.code, Status::VERIFY);
        assert_eq!(diagnostic.ir_offset, 7);
        assert_eq!(diagnostic.message_len, 10);
        assert_eq!(&diagnostic.message[..10], b"bad opcode");
    }

    #[test]
    fn the_message_capacity_is_exact() {
        // 512 bytes fit; 513 do not, and the length field must say 512 either way.
        let fitting = "x".repeat(DIAGNOSTIC_MESSAGE_CAP);
        let diagnostic = Error::verify(0, fitting).to_diagnostic();
        assert_eq!(diagnostic.message_len as usize, DIAGNOSTIC_MESSAGE_CAP);
        assert_eq!(
            &diagnostic.message[..DIAGNOSTIC_MESSAGE_CAP],
            "x".repeat(DIAGNOSTIC_MESSAGE_CAP).as_bytes()
        );

        let overflowing = "x".repeat(DIAGNOSTIC_MESSAGE_CAP + 1);
        let diagnostic = Error::verify(0, overflowing).to_diagnostic();
        assert_eq!(diagnostic.message_len as usize, DIAGNOSTIC_MESSAGE_CAP);
    }

    #[test]
    fn a_multibyte_character_straddling_the_capacity_is_dropped_whole() {
        // 511 ASCII bytes then a two-byte character: the character would be split at
        // 512, so the message stops at 511 and stays valid UTF-8.
        let mut message = "x".repeat(DIAGNOSTIC_MESSAGE_CAP - 1);
        message.push('é');
        let diagnostic = Error::verify(0, message).to_diagnostic();
        assert_eq!(diagnostic.message_len as usize, DIAGNOSTIC_MESSAGE_CAP - 1);
        assert!(
            core::str::from_utf8(&diagnostic.message[..diagnostic.message_len as usize]).is_ok()
        );
    }

    #[test]
    fn long_messages_are_truncated_at_a_char_boundary() {
        // 400 bytes of two-byte characters: 200 characters, 400 bytes. Truncating
        // at an odd offset would split a character and produce invalid UTF-8.
        let message = "é".repeat(DIAGNOSTIC_MESSAGE_CAP);
        let diagnostic = Error::verify(0, message).to_diagnostic();
        assert_eq!(diagnostic.message_len as usize, DIAGNOSTIC_MESSAGE_CAP);
        assert!(
            core::str::from_utf8(&diagnostic.message[..diagnostic.message_len as usize]).is_ok()
        );
    }
}
