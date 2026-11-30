# Implementation status

Current state of the repository, verified by running commands against the tree,
not by reading earlier documents. The [repository audit](repository-audit.md) is a
historical snapshot of the greenfield commit and is **not** a description of what
exists today.

Last verified: `main` at `611114e`, plus the uncommitted conformance work
described below, on 2026-11-30. `scripts/check.sh` passes all 15 steps locally;
CI is green for every runner, including macOS and Windows.

This table is the **single source of truth** for what is implemented and how it is
tested. Several documents still restate a count; `G-20` in
[the gap register](../08-maturity/engineering-gaps.md) tracks them, and a count
elsewhere that disagrees with this table is a defect in that document, not a second
opinion. Duplicated status text is how `AGENTS.md` came to claim there was no
execution engine after one existed (`G-01`).

## 1. Implemented and tested

| Component | What exists | Evidence |
| --- | --- | --- |
| `crates/moonln-abi-types` | Status codes, failure classes, `Handle`, `Str`, `AbiVersion`, `Diagnostic`, version constants. No dependencies, no allocation, no `unsafe`. | 21 unit tests, including every struct offset and size, plus `tests/error_model_doc.rs`: the status table in `docs/02-interop/error-model.md` must name every code, its number and its failure class as the runtime does |
| `crates/moonln-core` | The runtime core: `Context`, generation-checked handle table, MoIR v0 decoder, five-rule verifier, stack interpreter with checked arithmetic and a step budget, error type with message truncation. Safe Rust, one dependency (`moonln-abi-types`). | 49 unit tests, 1 doc test and ten integration suites: `tests/mutation.rs` (5 000 mutated images, 2 000 random images, and every value of every header field), `tests/corpus.rs` (26 committed module images, outcome in the file name), `tests/moir_doc.rs` (the specification's layout, opcode, limits and worked example must be what the code produces), `tests/vectors.rs` (the 16 published conformance vectors must produce their documented outcome), `tests/properties.rs` (2 000 round-trip programs, 2 000 verified programs run twice for determinism), `tests/threading.rs` (Send/Sync asserted at compile time, parallel contexts, shared read-only access), `tests/semantics.rs` (a second implementation of the instruction set as an oracle: an exhaustive operand matrix over the `i64` edges and 3 000 random programs compared with it), `tests/limits.rs` (every documented limit at `limit − 1`, `limit` and `limit + 1`, including the largest legal module), `tests/handles.rs` (5 000 slot reuses, interleaved objects, generation-zero sentinel), `tests/context_identity.rs` (a handle from one Context is indistinguishable from another Context's, which is the limitation [ADR-0016](../03-decisions/ADR-0016-cross-context-handle-identity.md) proposes to remove) |
| `crates/moonln-abi` | Nine exported functions: `moonln_abi_version`, `moonln_status_name`, `moonln_status_class`, `moonln_context_create`, `moonln_context_destroy`, `moonln_module_load`, `moonln_module_unload`, `moonln_module_run`, `moonln_context_diagnostic`. Each validates its arguments; a poisoned Context is rejected at the `with_context` choke point, with reading the diagnostic and destroying the Context as the only exceptions. | 24 unit tests, including a deliberate panic inside the boundary (`a_panicking_body_is_contained_and_poisons_the_context`), plus two integration suites: `tests/parity.rs` (the ABI and the core classify and execute the same images identically) and `tests/conformance.rs` (every published conformance vector holds through the exported functions, with a diagnostic behind every rejection); `ffi/tests/abi_call.c` (154 checks) and `abi_call_cpp.cpp` (10 checks) link the real library, build MoIR images by hand and run them |
| `tools/archcheck` | Dependency direction, cycles, external dependencies in runtime crates, .NET optionality, `unsafe` allow-list and `SAFETY:` requirement, header/library/baseline symbol equality, .NET binding rules (declared entry points, explicit `EntryPoint`, no `PackageReference`). The reviewed baseline is `ffi/abi-symbols.txt`, so adding or removing a public symbol is a diff a reviewer sees. | 27 unit tests; runs clean on the seven-member workspace with `--lib`; negative-tested by adding a baseline symbol with no export |
| `bindings/csharp` | `MoonLn.Runtime` over the Tier-1 ABI: `Load()` with host-side major check, `MoonLnContext` (a `SafeHandle`), `MoonLnHandle`, `MoonLnDiagnostic`, `MoonLnStatusClass`, typed errors. Multi-targets `netstandard2.0` and `net8.0`, no NuGet dependency | `MoonLn.Runtime.Tests` runs 138 checks against the real library, parses the header to derive codes and names, executes a module end to end and replays the published conformance vectors through the binding; exit code 1 on drift |
| `crates/moonln-cli` | The `moonln` command: `run` (verify and execute, printing the `i64` result), `verify` (decode and verify only), `inspect` (instruction listing with byte offsets). Stable exit codes: 0 success, 1 module failed, 2 bad usage, 3 unreadable file. No dependency beyond the runtime. | 16 unit tests, 16 process-level tests that run the real binary and check exit codes and streams, 1 doc test |
| `benches/harness` | Benchmark harness (roadmap 1.11): median-of-21 samples for context create/destroy, module load and module run, a committed baseline in `benches/baseline.txt`, and a 10% regression gate | `cargo run --release -p bench -- --check` compares with the baseline; `scripts/check.sh` runs it in report mode |
| `tools/doccheck` | Documentation integrity: links, anchors, tables, fences, requirement ids, reachability, ADR index, ADR status agreement, repository-map `exists` claims against disk, and crate coverage of this table | 11 unit tests; 50 documents, 0 problems; negative-tested by injecting a nonexistent path into the map |
| Toolchain configuration | `rust-toolchain.toml` (1.100.1), `rustfmt.toml`, `clippy.toml`, `deny.toml`, workspace manifest with lints and profiles | `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` all clean locally |
| C contract | `ffi/include/moonln.h`, `moonln_version.h` with compile-time layout assertions, and documented lifetime and thread-safety rules per function | Compiles as C11 and C++17 with `-Wall -Wextra -Wpedantic -Werror` |
| CI | `.github/workflows/ci.yml`: toolchain and lockfile, fmt, clippy, tests, cross-platform (macOS and Windows), docs, architecture, C/C++, .NET binding, .NET-free build, dependency policy | Twelve runners, green at run 46323773677 |

**What "the first executable slice" means, precisely.** A host can create a
context, load a module image, run it, read an `i64` result, read a diagnostic and
destroy the context. The instruction set is eight opcodes with `i64` values only:
no calls, no memory, no aggregates, no imports. It is specified in
[MoIR v0](../02-interop/moir-v0.md).

## 2. Implemented but not adequately tested

| Item | Gap |
| --- | --- |
| ABI layout on targets other than x86-64 Linux | The Rust suite, the library build and the benchmark harness now run on macOS and Windows, but the C/C++ conformance programs and the .NET binding still run on Linux only |
| `moonln_abi_version` forward compatibility | A larger `struct_size` is accepted and tested; a host built against a *newer* runtime reading the extra fields is not exercised, because no newer runtime exists. |
| Verifier and decoder coverage | 5 000 deterministic mutations, 2 000 random images and a 26-file corpus. That is directed testing, not coverage-guided fuzzing; a `cargo-fuzz` target needs a nightly toolchain decision (`G-14`) |
| Memory safety of the `unsafe` block | Exercised by 47 tests under Miri and by the C conformance program under AddressSanitizer with no report, but neither runs in CI, so neither is a gate (`G-15`); no coverage-guided fuzzing (`G-14`) |
| Reproducibility of outputs | Inputs are pinned and `--locked` is enforced; two builds have never been compared byte for byte (`G-19`) |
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
| .NetMoon | interop design §5, ADR-0012 (reserved) | Not started (Phase 6). The Phase 1 .NET binding is not .NetMoon: it wraps the C ABI and adds no .NET-side runtime services. |
| Language bridge recipes (Python, Java, Go, Node) | [language bridges](../02-interop/language-bridges.md) | Documented only; no code in this repository, by policy |
| Luna Script front-end | luna-script-integration | Not started; lives in a separate repository |
| Context-scoped handle identity | [ADR-0016](../03-decisions/ADR-0016-cross-context-handle-identity.md), `moonln.h` handle rules | The header requires a host to return a handle to its own Context; the runtime cannot enforce it, because the handle carries no context identity. Pinned by `crates/moonln-core/tests/context_identity.rs` |

## 4. Still undecided

| Decision | State |
| --- | --- |
| `O-01` execution model | Evidence from S2 and S3; an interpreter now exists for v0 and matches the recommendation. Owner approval of ADR-0002 outstanding |
| `O-03` value representation | Evidence from S1; recommendation recorded, owner approval outstanding. Blocks every instruction beyond `i64` |
| `O-04` garbage collection | Evidence from S4; recommendation recorded, owner approval outstanding |
| `O-06` WebAssembly and browser | Not investigated. No spike was run; nothing in the repository supports a claim either way |
| `O-11` supported targets | Partially answered by evidence: Linux x86-64, macOS arm64 and Windows x86-64 are built and tested in CI. Linux ARM64, Windows ARM64, macOS x86-64 and wasm32 have no evidence, so they are not claimed |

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
