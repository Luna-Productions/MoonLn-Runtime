//! MoIR v0: decoding and encoding.
//!
//! This is the draft format described in
//! `docs/02-interop/moir-v0.md`. It is deliberately small: the point of v0
//! is to make one module execute end to end, not to be the final instruction set.
//!
//! Layout, all fields little-endian:
//!
//! ```text
//! header  magic "MLIR" (4) | version u16 | flags u16 | count u32
//! instr   opcode u8, followed by the operands the opcode defines
//! ```
//!
//! Decoding is separated from verification on purpose: [`decode`] answers "is this
//! a well-formed byte sequence?", [`crate::verify`] answers "is this a valid
//! program?". A host that conflates the two cannot tell a truncated file from a
//! stack imbalance.

use moonln_abi_types::Status;

use crate::error::Error;

/// Magic bytes at the start of every module.
pub const MAGIC: [u8; 4] = *b"MLIR";
/// Format version understood by this build.
pub const VERSION: u16 = 0;
/// Largest module accepted, in bytes.
pub const MAX_MODULE_BYTES: usize = 1 << 20;
/// Bytes of fixed header: magic, version, flags, instruction count.
pub const HEADER_BYTES: usize = 12;

/// One instruction, with the byte offset it was decoded from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instr {
    /// The operation.
    pub op: Op,
    /// Byte offset in the module, for diagnostics.
    pub offset: u32,
}

/// The MoIR v0 instruction set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Push a 64-bit signed constant.
    Const(i64),
    /// Pop two values, push their wrapping-free sum; traps on overflow.
    Add,
    /// Pop two values, push `a - b`; traps on overflow.
    Sub,
    /// Pop two values, push `a * b`; traps on overflow.
    Mul,
    /// Pop two values, push `a / b`; traps on division by zero and on `i64::MIN / -1`.
    Div,
    /// Duplicate the top of the stack.
    Dup,
    /// Discard the top of the stack.
    Drop,
    /// Pop one value and finish with it.
    Ret,
}

impl Op {
    /// The byte that encodes this operation.
    #[must_use]
    pub const fn opcode(self) -> u8 {
        match self {
            Self::Const(_) => 0x01,
            Self::Add => 0x02,
            Self::Sub => 0x03,
            Self::Mul => 0x04,
            Self::Div => 0x05,
            Self::Dup => 0x06,
            Self::Drop => 0x07,
            Self::Ret => 0x08,
        }
    }

    /// The mnemonic used by diagnostics and by the `inspect` command.
    #[must_use]
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::Const(_) => "const",
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
            Self::Dup => "dup",
            Self::Drop => "drop",
            Self::Ret => "ret",
        }
    }

    /// Bytes this operation occupies, opcode included.
    #[must_use]
    pub const fn encoded_len(self) -> usize {
        match self {
            Self::Const(_) => 9,
            _ => 1,
        }
    }
}

/// A decoded, not yet verified, program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Instructions in emission order.
    pub instrs: Vec<Instr>,
}

impl Program {
    /// Decodes a module image.
    ///
    /// Fails with [`Status::VERIFY`] for anything that is not a well-formed v0
    /// image, and with [`Status::BUDGET_EXCEEDED`] for an image larger than
    /// [`MAX_MODULE_BYTES`], which is a quota rather than a syntax error.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_MODULE_BYTES {
            return Err(Error::new(
                Status::BUDGET_EXCEEDED,
                format!(
                    "module is {} bytes, limit is {MAX_MODULE_BYTES}",
                    bytes.len()
                ),
            ));
        }
        if bytes.len() < HEADER_BYTES {
            return Err(Error::verify(
                0,
                "module is shorter than the 12-byte header",
            ));
        }
        if bytes[..4] != MAGIC {
            return Err(Error::verify(0, "bad magic: expected MLIR"));
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != VERSION {
            return Err(Error::verify(
                4,
                format!("unsupported MoIR version {version}, expected {VERSION}"),
            ));
        }
        let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
        if flags != 0 {
            return Err(Error::verify(
                6,
                format!("unknown header flags {flags:#06x}"),
            ));
        }
        let count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);

        let mut instrs = Vec::with_capacity(count.min(1024) as usize);
        let mut cursor = HEADER_BYTES;
        for index in 0..count {
            let offset = cursor;
            let Some(&opcode) = bytes.get(cursor) else {
                return Err(Error::verify(
                    offset as u64,
                    format!("module ends inside instruction {index} of {count}"),
                ));
            };
            cursor += 1;
            let op = match opcode {
                0x01 => {
                    let Some(raw) = bytes.get(cursor..cursor + 8) else {
                        return Err(Error::verify(offset as u64, "const_i64 is truncated"));
                    };
                    cursor += 8;
                    Op::Const(i64::from_le_bytes(raw.try_into().expect("8 bytes")))
                }
                0x02 => Op::Add,
                0x03 => Op::Sub,
                0x04 => Op::Mul,
                0x05 => Op::Div,
                0x06 => Op::Dup,
                0x07 => Op::Drop,
                0x08 => Op::Ret,
                other => {
                    return Err(Error::verify(
                        offset as u64,
                        format!("unknown opcode {other:#04x}"),
                    ))
                }
            };
            instrs.push(Instr {
                op,
                offset: offset as u32,
            });
        }

        if cursor != bytes.len() {
            return Err(Error::verify(
                cursor as u64,
                format!(
                    "{} trailing byte(s) after the last instruction",
                    bytes.len() - cursor
                ),
            ));
        }

        Ok(Self { instrs })
    }

    /// Encodes a program. Used by tests and by tooling that builds modules.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&(self.instrs.len() as u32).to_le_bytes());
        for instr in &self.instrs {
            bytes.push(instr.op.opcode());
            if let Op::Const(value) = instr.op {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes
    }
}

/// Builds a program from operations, assigning offsets as it goes.
#[must_use]
pub fn program(ops: &[Op]) -> Program {
    let mut offset = HEADER_BYTES;
    let instrs = ops
        .iter()
        .map(|op| {
            let instr = Instr {
                op: *op,
                offset: offset as u32,
            };
            offset += op.encoded_len();
            instr
        })
        .collect();
    Program { instrs }
}

#[cfg(test)]
mod tests {
    use moonln_abi_types::Status;

    use super::{program, Op, Program, HEADER_BYTES};

    #[test]
    fn a_round_trip_preserves_the_program() {
        let original = program(&[Op::Const(2), Op::Const(3), Op::Add, Op::Ret]);
        let decoded = Program::decode(&original.encode()).expect("well formed");
        assert_eq!(decoded, original);
    }

    #[test]
    fn offsets_point_at_each_opcode() {
        let decoded = Program::decode(&program(&[Op::Const(1), Op::Ret]).encode()).expect("ok");
        assert_eq!(decoded.instrs[0].offset, HEADER_BYTES as u32);
        assert_eq!(decoded.instrs[1].offset, (HEADER_BYTES + 9) as u32);
    }

    #[test]
    fn a_short_image_is_rejected() {
        let error = Program::decode(b"MLIR").expect_err("short");
        assert_eq!(error.status, Status::VERIFY);
    }

    #[test]
    fn a_bad_magic_is_rejected() {
        let mut bytes = program(&[Op::Ret]).encode();
        bytes[0] = b'X';
        assert_eq!(
            Program::decode(&bytes).expect_err("magic").status,
            Status::VERIFY
        );
    }

    #[test]
    fn an_unknown_version_is_rejected() {
        let mut bytes = program(&[Op::Ret]).encode();
        bytes[4] = 9;
        let error = Program::decode(&bytes).expect_err("version");
        assert_eq!(error.status, Status::VERIFY);
        assert_eq!(error.ir_offset, 4);
    }

    #[test]
    fn unknown_flags_are_rejected() {
        let mut bytes = program(&[Op::Ret]).encode();
        bytes[6] = 1;
        assert_eq!(
            Program::decode(&bytes).expect_err("flags").status,
            Status::VERIFY
        );
    }

    #[test]
    fn trailing_bytes_are_rejected() {
        let mut bytes = program(&[Op::Ret]).encode();
        bytes.push(0);
        let error = Program::decode(&bytes).expect_err("trailing");
        assert_eq!(error.status, Status::VERIFY);
        assert!(error.message.contains("trailing"));
    }

    #[test]
    fn truncation_inside_an_instruction_is_rejected() {
        let bytes = program(&[Op::Const(1), Op::Ret]).encode();
        let error = Program::decode(&bytes[..bytes.len() - 5]).expect_err("truncated");
        assert_eq!(error.status, Status::VERIFY);
    }

    #[test]
    fn an_unknown_opcode_is_rejected() {
        let mut bytes = program(&[Op::Ret]).encode();
        bytes[HEADER_BYTES] = 0x7f;
        let error = Program::decode(&bytes).expect_err("opcode");
        assert_eq!(error.status, Status::VERIFY);
        assert!(error.message.contains("unknown opcode"));
    }

    #[test]
    fn an_oversized_module_is_a_quota_failure_not_a_syntax_error() {
        let bytes = vec![0_u8; super::MAX_MODULE_BYTES + 1];
        let error = Program::decode(&bytes).expect_err("too large");
        assert_eq!(error.status, Status::BUDGET_EXCEEDED);
    }

    #[test]
    fn an_empty_program_decodes_to_zero_instructions() {
        assert!(Program::decode(&program(&[]).encode())
            .expect("well formed")
            .instrs
            .is_empty());
    }
}
