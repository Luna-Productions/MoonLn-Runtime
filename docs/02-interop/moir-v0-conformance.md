# MoIR v0 Conformance Vectors

| Field | Value |
| --- | --- |
| Status | Implemented — every row below is executed by the core, the C ABI and the .NET binding |
| Audience | A producer of MoIR: the Luna Script front-end, a derivative, or any language that emits modules through .NetMoon |
| Format | [MoIR v0](moir-v0.md) |
| Related | `C-05`, `D-04`, [Luna Script integration](luna-script-integration.md), [Luna Script bootstrap](luna-script-bootstrap.md) |

This is the acceptance suite a front-end implements against. It is a table of byte
images and the outcome MoonLn must produce for each, published as hex so that a
compiler written in any language can copy it without a Rust dependency.

The format itself is [moir-v0.md](moir-v0.md). This document adds nothing to the
format; it is the smallest set of cases that tells a producer whether it and the
runtime agree about the instruction set, the verifier and the traps.

## 1. How to run it

For each row, in order:

1. build the image from the hex column (bytes, left to right);
2. load it — this decodes and verifies;
3. if it loaded, run it once;
4. compare with the outcome column.

| Outcome | Meaning |
| --- | --- |
| `` `N` `` | The module loaded and returned the integer `N`. |
| `trap` | The module loaded and verified, and faulted during execution (`MOONLN_E_TRAP`). |
| `rejected` | The module did not load (`MOONLN_E_VERIFY`). Nothing executed. |

A producer that passes every row has the same reading of the format as the runtime
for these cases. It has not proved its compiler correct, and it has not tested
anything that v0 does not have — there are no calls, no memory and no aggregates to
test yet.

## 2. The suite

| Vector | Image (hex) | Outcome |
| --- | --- | --- |
| `add_two_values` | `4d4c495200000000040000000102000000000000000103000000000000000208` | `5` |
| `sub_uses_the_first_operand_first` | `4d4c49520000000004000000010a000000000000000104000000000000000308` | `6` |
| `mul` | `4d4c495200000000040000000106000000000000000107000000000000000408` | `42` |
| `div_truncates_toward_zero` | `4d4c4952000000000400000001f9ffffffffffffff0102000000000000000508` | `-3` |
| `dup_doubles_the_top` | `4d4c49520000000004000000011500000000000000060208` | `42` |
| `drop_discards_the_top` | `4d4c495200000000040000000101000000000000000102000000000000000708` | `1` |
| `min_i64_round_trips` | `4d4c4952000000000200000001000000000000008008` | `-9223372036854775808` |
| `add_overflow_traps` | `4d4c4952000000000400000001ffffffffffffff7f0101000000000000000208` | trap |
| `mul_overflow_traps` | `4d4c4952000000000400000001ffffffffffffff7f0102000000000000000408` | trap |
| `division_by_zero_traps` | `4d4c495200000000040000000101000000000000000100000000000000000508` | trap |
| `min_div_minus_one_traps` | `4d4c4952000000000400000001000000000000008001ffffffffffffffff0508` | trap |
| `underflow_is_rejected` | `4d4c495200000000020000000208` | rejected |
| `missing_ret_is_rejected` | `4d4c49520000000001000000010100000000000000` | rejected |
| `ret_must_be_last` | `4d4c4952000000000300000001010000000000000008010200000000000000` | rejected |
| `ret_needs_one_value` | `4d4c4952000000000300000001010000000000000001020000000000000008` | rejected |
| `empty_program_is_rejected` | `4d4c49520000000000000000` | rejected |

## 3. Why these rows

The rows are not a random sample; each one is the cheapest case that distinguishes
a correct reading from a plausible wrong one:

| Group | What it pins |
| --- | --- |
| `add_two_values`, `sub_uses_the_first_operand_first`, `mul` | Operand order. A stack machine that swaps operands still adds correctly and still subtracts wrongly. |
| `div_truncates_toward_zero` | Rounding rule: `-7 / 2` is `-3`, not `-4`. |
| `dup_doubles_the_top`, `drop_discards_the_top` | The stack effect column of the format. |
| `min_i64_round_trips` | The constant is 64-bit and little-endian: a producer that writes a 32-bit constant fails here and nowhere else. |
| `add_overflow_traps`, `mul_overflow_traps` | Arithmetic is checked, not wrapping. A producer that assumes two's-complement wrapping gets a wrong answer instead of a trap. |
| `division_by_zero_traps`, `min_div_minus_one_traps` | The two division traps, including the one that is only a trap because the runtime says so. |
| `underflow_is_rejected`, `missing_ret_is_rejected`, `ret_must_be_last`, `ret_needs_one_value`, `empty_program_is_rejected` | The five verifier rules. Each row violates exactly one, so a rejection that names the wrong rule is visible. |

## 4. Change policy

The rows are append-only within MoIR v0. Adding a row is a documentation change;
changing or removing one changes what v0 means and therefore requires a new format
version, because a module accepted under the old reading must keep its meaning.

The policy is mechanical, not editorial. Every published id is also recorded in
[`moir-v0-conformance.baseline`](moir-v0-conformance.baseline), the reviewed ledger,
and three independent readers compare the table with it:

| Reader | Where | What it does |
| --- | --- | --- |
| Rust core | `crates/moonln-core/tests/vectors.rs` | Executes every row in `moonln-core` and checks the image is in canonical form |
| C ABI | `crates/moonln-abi/tests/conformance.rs` | Drives `moonln_context_create` / `module_load` / `module_run` / `context_diagnostic` with every row, under Miri as well |
| .NET binding | `bindings/csharp/MoonLn.Runtime.Tests/Program.cs` | Replays every row through `MoonLnContext` over P/Invoke |

All three parse the table strictly: a row with an unknown shape, a bad id, an
odd or non-hexadecimal image, a duplicate id or an outcome that is not `N`, `trap`
or `rejected` is a parse error, never a skipped line. Each also refuses a table
that drops a ledger id, and a table that publishes an id the ledger does not have.
The two Rust readers share one implementation
(`crates/moonln-core/tests/support/conformance.rs`); the C# reader is written
independently on purpose, because a second implementation that cannot disagree is
not a second opinion.

To add a vector:

1. add it to `generated_rows()` in `crates/moonln-core/tests/vectors.rs`;
2. run `cargo test -p moonln-core --test vectors -- --ignored --nocapture` and paste
   the printed row into §2 — never type the hex;
3. add the id to `moir-v0-conformance.baseline`, in the same commit;
4. run `sh scripts/check.sh`, which replays the table through all three readers.

`[RECOMMENDED]` A front-end runs this suite in its own CI against the runtime
release it targets, and records the runtime version it passed against. That is
what makes "compiles for MoonLn" a claim with evidence behind it rather than an
intention.

## 5. What the suite is not

* It is not the internal regression corpus: `crates/moonln-core/tests/corpus/`
  holds the malformed images the runtime must keep rejecting, with the expected
  outcome in the file name. Those are maintained by the runtime project for its own
  history; this table is what an outside producer needs.
* It is not a language test. Which traps Luna Script turns into exceptions, which
  integers it exposes, and what its standard library does are language decisions
  (`D-03`).
* It is not a performance benchmark and carries no timing.
