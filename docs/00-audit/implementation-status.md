# Implementation status

Current state of the repository, verified by running commands against the tree,
not by reading earlier documents. The [repository audit](repository-audit.md) is a
historical snapshot of the greenfield commit and is **not** a description of what
exists today.

Last verified: `main`, after the first executable slice (`cargo test --workspace`,
`scripts/check.sh`, the C and C# conformance programs and the benchmark harness all
pass locally).

## 1. Implemented and tested

| Component | What exists | Evidence |
| --- | --- | --- |
| `crates/moonln-abi-types` | Status codes, failure classes, `Handle`, `Str`, `AbiVersion`, `Diagnostic`, version constants. No dependencies, no allocation, no `unsafe`. | 21 unit tests, including every struct offset and size |
| `crates/moonln-core` | The runtime core: `Context`, generation-checked handle table, MoIR v0 decoder, five-rule verifier, stack interpreter with checked arithmetic and a step budget, error type with message truncation. Safe Rust, one dependency (`moonln-abi-types`). | 41 unit tests, 1 doc test and 2 integration tests (`tests/mutation.rs`: 5 000 mutated images, determinism, rejected modules leave no trace) |
| `crates/moonln-abi` | Nine exported functions: `moonln_abi_version`, `moonln_status_name`, `moonln_status_class`, `moonln_context_create`, `moonln_context_destroy`, `moonln_module_load`, `moonln_module_unload`, `moonln_module_run`, `moonln_context_diagnostic`. Each validates its arguments, contains panics and poisons the Context after one. | 15 unit tests; `ffi/tests/abi_call.c` (100 checks) and `abi_call_cpp.cpp` (10 checks) link the real library, build MoIR images by hand and run them |
| `tools/archcheck` | Dependency direction, cycles, external dependencies in runtime crates, .NET optionality, `unsafe` allow-list and `SAFETY:` requirement, header/library symbol equality, .NET binding rules (declared entry points, explicit `EntryPoint`, no `PackageReference`) | 26 unit tests; runs clean on the six-member workspace with `--lib` |
| `bindings/csharp` | `MoonLn.Runtime` over the Tier-1 ABI: `Load()` with host-side major check, `MoonLnContext` (a `SafeHandle`), `MoonLnHandle`, `MoonLnDiagnostic`, `MoonLnStatusClass`, typed errors. Multi-targets `netstandard2.0` and `net8.0`, no NuGet dependency | `MoonLn.Runtime.Tests` runs 94 checks against the real library, parses the header to derive codes and names, and executes a module end to end; exit code 1 on drift |
| `crates/moonln-cli` | The `moonln` command: `run` (verify and execute, printing the `i64` result), `verify` (decode and verify only), `inspect` (instruction listing with byte offsets). Stable exit codes: 0 success, 1 module failed, 2 bad usage, 3 unreadable file. No dependency beyond the runtime. | 13 unit tests, 6 process-level tests that run the real binary and check exit codes and streams, 1 doc test |
| `benches/harness` | Benchmark harness (roadmap 1.11): median-of-21 samples for context create/destroy, module load and module run, a committed baseline in `benches/baseline.txt`, and a 10% regression gate | `cargo run --release -p bench -- --check` compares with the baseline; `scripts/check.sh` runs it in report mode |
| `tools/doccheck` | Documentation integrity: links, anchors, tables, fences, requirement ids, reachability, ADR index, ADR status agreement | 7 unit tests; 40 documents, 0 problems |
| Toolchain configuration | `rust-toolchain.toml` (1.100.1), `rustfmt.toml`, `clippy.toml`, `deny.toml`, workspace manifest with lints and profiles | `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` all clean locally |
| C contract | `ffi/include/moonln.h`, `moonln_version.h` with compile-time layout assertions, and documented lifetime and thread-safety rules per function | Compiles as C11 and C++17 with `-Wall -Wextra -Wpedantic -Werror` |
| CI | `.github/workflows/ci.yml`: toolchain, fmt, clippy, tests, docs, architecture, C/C++, .NET binding, .NET-free build, dependency policy | Green for all ten jobs at the previous commit; the slice adds a benchmark step |

**What "the first executable slice" means, precisely.** A host can create a
context, load a module image, run it, read an `i64` result, read a diagnostic and
destroy the context. The instruction set is eight opcodes with `i64` values only:
no calls, no memory, no aggregates, no imports. It is specified in
[MoIR v0](../02-interop/moir-v0.md).

## 2. Implemented but not adequately tested

| Item | Gap |
| --- | --- |
| ABI layout on targets other than x86-64 Linux | The layout assertions are compile-time, but CI only builds `ubuntu-latest`. macOS and Windows are untested. |
| `moonln_abi_version` forward compatibility | A larger `struct_size` is accepted and tested; a host built against a *newer* runtime reading the extra fields is not exercised, because no newer runtime exists. |
| Panic path | `catch_unwind` and poisoning are implemented and unit-tested through `Context::poison`, but no ABI call can be forced to panic from outside, so the boundary catch is unverified end to end. |
| Thread safety | The ABI documents contexts as context-affine and the Rust API enforces `&mut`, but no test exercises separate contexts on several threads at once. |
| Verifier coverage | 5 000 deterministic mutations plus 2 000 random images. That is a smoke test, not coverage-guided fuzzing; a `cargo-fuzz` target is roadmap work. |
| Interpreter performance | Measured by the harness (≈2 ns per instruction on the development machine) but not compared with a second implementation, and not measured on ARM. |
| `deny.toml` | The policy is wired into CI; the workspace still has no external dependency, so the rules have not yet rejected anything. |
| .NET binding on .NET Framework | `netstandard2.0` compiles, but only the `net8.0` asset is executed, on Linux. PowerShell 5.1 and .NET Framework 4.8 are unexercised, and `MOONLN_ABI_PATH` does not apply there. |
| .NET binding on Windows and macOS | Library resolution has candidates for `moonln_abi.dll` and `libmoonln_abi.dylib`, but neither is tested. |
| Diagnostic message content | Truncation at a UTF-8 boundary is tested; message *wording* is not covered by any test and may change between releases without notice. |

## 3. Documented but not implemented

Everything in this table is a specification, not code. None of it should be
described as "the runtime".

| Area | Where it is specified | State |
| --- | --- | --- |
| Value representation | architecture spec §8, `O-03` | Decided by evidence, not implemented |
| Heap and collector | ADR-0003, `O-04` | Not started (Phase 2) |
| Control flow, calls, linear memory | [MoIR v0](../02-interop/moir-v0.md) §8 | Not in v0; a new version, not a reinterpretation |
| Module imports, exports, packages | architecture spec §6, `O-04` | Not started (Phase 2) |
| Capability model | architecture spec §9 | Not started (Phase 2) |
| AOT / JIT | ADR-0002, ADR-0008 (reserved) | Prototype only (S3) |
| `moonln-cli` | roadmap 2.7 | Not started |
| .NetMoon | interop design §5, ADR-0012 (reserved) | Not started (Phase 6). The Phase 1 .NET binding is not .NetMoon: it wraps the C ABI and adds no .NET-side runtime services. |
| Language bridge recipes (Python, Java, Go, Node) | [language bridges](../02-interop/language-bridges.md) | Documented only; no code in this repository, by policy |
| Luna Script front-end | luna-script-integration | Not started; lives in a separate repository |

## 4. Still undecided

| Decision | State |
| --- | --- |
| `O-01` execution model | Evidence from S2 and S3; an interpreter now exists for v0 and matches the recommendation. Owner approval of ADR-0002 outstanding |
| `O-03` value representation | Evidence from S1; recommendation recorded, owner approval outstanding. Blocks every instruction beyond `i64` |
| `O-04` garbage collection | Evidence from S4; recommendation recorded, owner approval outstanding |
| `O-06` WebAssembly and browser | Not investigated. No spike was run; nothing in the repository supports a claim either way |
| `O-11` supported targets | Partially answered: x86-64 Linux is the only target that has been built. No cross-target work has been done |

ADR-0001 through ADR-0004, ADR-0014 and ADR-0015 remain **Proposed**. The code now
implements parts of ADR-0004 (the C boundary) and ADR-0014 (classes, diagnostics,
poisoning), which is evidence for them, not acceptance of them: acceptance is the
owner's decision and is recorded as described in the
[ADR index](../03-decisions/ADR-index.md) §6.

## 5. Blocked

| Item | Blocker |
| --- | --- |
| .NetMoon | No decision on which .NET versions to support; the SDK is available in this environment, but no .NET-facing service exists to build |
| `O-02` duplicated runtimes in other Moon repositories | No access to Moon Tool, Moon PlayGame, MoonApp or .NetMoon repositories from this environment |
| Luna Script end-to-end | The compiler and front-end are a separate project; only the IR contract is specified here |
| Cross-platform claims | No CI runner on macOS or Windows |

## What this means

The repository has a runtime that executes something: a context, a handle table, a
verifier and an interpreter for an eight-opcode instruction set, reachable from
Rust, from C and from .NET, with the same behaviour in all three and a benchmark
baseline that makes a slowdown visible.

It is not a language runtime yet. There are no values beyond `i64`, no heap, no
collector, no calls and no memory, so no Luna Script program could be compiled to
it. The next decisions that unlock real work are the value representation
(`O-03`), which every instruction beyond `i64` depends on, and the owner's
acceptance of the ADRs this code was written against.
