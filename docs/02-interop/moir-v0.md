# MoIR v0 — The Instruction Set Implemented Today

| Field | Value |
| --- | --- |
| Status | Implemented — the format is real, versioned and exercised from Rust, C and C# |
| Contract | [`crates/moonln-core/src/moir.rs`](../../crates/moonln-core/src/moir.rs) |
| Related | `D-04`, [interoperability-design §2](interoperability-design.md), [error model](error-model.md), [execution-model comparison](../03-decisions/execution-model-comparison.md) |

MoIR is the Moon Intermediate Representation: the only thing the runtime executes.
This document specifies v0, the version that exists in the repository today.

**v0 is a spike that survived, not the final instruction set.** It exists to prove
the vertical slice end to end — decode, verify, execute, report — with an
instruction set small enough that every rule can be tested. It has no calls, no
memory, no aggregates, no imports and no types beyond `i64`. Those arrive with the
value representation (`O-03`) and the module system, and they will be a new
version, because the format is versioned precisely so that adding them does not
silently change what v0 means.

## 1. Why a bytecode, and not just a tree

Three reasons, all of which show up in the code rather than in theory:

* a byte image is the only thing that can cross a C ABI without a shared
  allocator, so `moonln_module_load` takes bytes and nothing else;
* verification is tractable on a linear instruction stream: the five rules in §4
  are a single forward pass with a stack-depth counter;
* a versioned image is a stable interface between a compiler, a host and a
  runtime that are released independently.

The cost is a compiler front end that has to lower to a stack machine. That is
accepted: the front end does not exist yet, and the runtime should not be designed
around a compiler that has not been written.

## 2. Image layout

All fields are little-endian. There is no alignment padding and no section table.

| Offset | Size | Field | Meaning |
| --- | --- | --- | --- |
| 0 | 4 | `magic` | ASCII `MLIR`. Anything else is rejected. |
| 4 | 2 | `version` | Format version. v0 is `0`. |
| 6 | 2 | `flags` | Reserved. Must be `0`; a non-zero value is rejected rather than ignored. |
| 8 | 4 | `count` | Number of instructions that follow. |
| 12 | … | `instrs` | `count` encoded instructions, back to back. |

The decoder rejects four classes of malformed input, each with its own message and
byte offset: an image shorter than the 12-byte header, a wrong magic, an
unsupported version, and non-zero flags. It then decodes exactly `count`
instructions and rejects any trailing byte, so an image has exactly one valid
interpretation.

## 3. Instruction set

The stack holds `i64` values. `a` is the value pushed first, `b` the value pushed
second; for binary operations `b` is the right operand.

| Opcode | Mnemonic | Encoding | Stack effect | Traps |
| --- | --- | --- | --- | --- |
| `0x01` | `const` | opcode + `i64` (9 bytes) | `→ a` | never |
| `0x02` | `add` | opcode (1 byte) | `a b → a+b` | overflow |
| `0x03` | `sub` | opcode | `a b → a-b` | overflow |
| `0x04` | `mul` | opcode | `a b → a*b` | overflow |
| `0x05` | `div` | opcode | `a b → a/b` (truncates toward zero) | division by zero, `i64::MIN / -1` |
| `0x06` | `dup` | opcode | `a → a a` | never |
| `0x07` | `drop` | opcode | `a →` | never |
| `0x08` | `ret` | opcode | `a →` (ends the module with `a`) | never |

`div` truncates toward zero, as Rust and C99 do, so `-7 2 div` is `-3`, not `-4`.
Whether that is the right rule for Luna Script is a language decision; the runtime's
job is to state its own rule and keep it.

Arithmetic is checked, not wrapping. Overflow, division by zero and
`i64::MIN / -1` are traps with a diagnostic pointing at the instruction; they are
not undefined behaviour and not a silent wrong answer. Whether the language above
the runtime treats overflow as an error is a language decision, and v0 says it is
an error because the alternative is a class of bug that cannot be found later.

## 4. Verification rules

Verification is separate from decoding: decoding answers "is this a well-formed
byte sequence?", verification answers "is this a valid program?". The five rules,
in the order the verifier applies them:

1. the program has at least one instruction;
2. no instruction consumes more operands than the stack holds;
3. the stack never exceeds `MAX_STACK` (256 slots);
4. `ret` appears exactly once, as the last instruction;
5. `ret` is reached with exactly one value on the stack.

Rules 1, 4 and 5 together mean a program cannot fall off its end or return
nothing, which is why the interpreter may assume a result exists without a
per-instruction check. Rule 3 bounds the stack so that a module cannot exhaust the
host's memory with an operand stack alone.

A rejected module never enters the context, so a host cannot run it by accident.
Every rule has a rejection test in `verify.rs`, and `tests/mutation.rs` asserts
that no mutated image panics the runtime and that the same image is always
classified the same way.

## 5. Execution

Execution is a single forward pass over the instruction stream with an explicit
operand stack. There is no call stack, no heap and no re-entry in v0, so a module
runs once, returns one value, and is done.

| Limit | Value | Constant |
| --- | --- | --- |
| Largest module image | 1 MiB | `MAX_MODULE_BYTES` |
| Deepest operand stack | 256 values | `MAX_STACK` |
| Steps per run (default) | 1 048 576 | `DEFAULT_STEP_BUDGET` |

The default budget is one step per byte of the largest legal image. Every
instruction occupies at least one byte, so no image that passes verification can
need more steps than this: a verified v0 module always runs to completion under the
default budget, and `MOONLN_E_BUDGET_EXCEEDED` from a verified module is not
reachable in v0. The two quotas are chosen together for that reason — a budget below
the largest possible instruction count would let a host load a module it cannot run.

The step budget is what makes a module's cost bounded even without loops: v0
cannot loop, but the budget and the counter are already in place, because the
interpreter that gains loops must not also gain an unbounded execution path. A run
that exhausts the budget fails with `MOONLN_E_BUDGET_EXCEEDED` and leaves the
context usable.

A trap does not poison the context: the guest's data may be arbitrary, but the
runtime is consistent, so other modules may still run. Only a contained panic
poisons it (see [error model](error-model.md) §3).

## 6. Worked example

`2 3 add 4 mul ret` computes `(2 + 3) * 4 = 20`:

```text
4d 4c 49 52   magic "MLIR"
00 00         version 0
00 00         flags 0
06 00 00 00   six instructions
01 02 00 00 00 00 00 00 00   const 2
01 03 00 00 00 00 00 00 00   const 3
02                           add
01 04 00 00 00 00 00 00 00   const 4
04                           mul
08                           ret
```

The image is 42 bytes. All three conformance programs build exactly this sequence
by hand — from Rust, from C and from C# — because a format that only its own
tooling can produce is not an interface.

## 7. Status codes a module can produce

| Condition | Status |
| --- | --- |
| Malformed image (magic, version, flags, truncation, trailing bytes, unknown opcode) | `MOONLN_E_VERIFY` |
| Image larger than the limit | `MOONLN_E_BUDGET_EXCEEDED` |
| Invalid program (stack underflow, no `ret`, stack depth at `ret`) | `MOONLN_E_VERIFY` |
| Arithmetic trap | `MOONLN_E_TRAP` |
| Step budget exhausted | `MOONLN_E_BUDGET_EXCEEDED` |
| Handle no longer names a live module | `MOONLN_E_STALE_HANDLE` |

The split between the first and third rows matters to a host: the first means "the
producer emitted garbage", the third means "the producer emitted a program that
cannot run". Both are guest failures, and the diagnostic's message says which.

## 8. What v0 deliberately does not have

| Missing | Why it is missing | Depends on |
| --- | --- | --- |
| Calls, frames, recursion | Needs a calling convention and a stack model | `O-03` |
| Linear memory, load/store | Needs a memory model and its bounds rules | `O-03` |
| Types other than `i64` | Needs the value representation | `O-03` |
| Imports and exports | Needs the module and package system | `O-04` |
| Host calls | Needs capabilities and the ABI's function surface | ADR-0004 |
| Control flow | Needs verification of joins, not just a depth counter | `O-03` |

Each of these changes what a valid program is, which is why the version field
exists and why v1 will be a new version rather than a reinterpretation of v0.

How a version may be extended — sections, declared features, the partitioned opcode
space — is proposed in [ADR-0017](../03-decisions/ADR-0017-moir-evolution.md). v0
does not follow those rules: it has no sections, `flags` must be zero and every
unknown opcode is rejected, which is correct for a format with one version and is
exactly what ADR-0017 replaces.
