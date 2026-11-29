# Implementation status

Current state of the repository, verified by running commands against the tree,
not by reading earlier documents. The [repository audit](repository-audit.md) is a
historical snapshot of the greenfield commit and is **not** a description of what
exists today.

Last verified: Phase 1 completion, commit on `main` (see `git log`).

## 1. Implemented and tested

| Component | What exists | Evidence |
| --- | --- | --- |
| `crates/moonln-abi-types` | Status codes, failure classes, `Handle`, `Str`, `AbiVersion`, `Diagnostic`, version constants. No dependencies, no allocation, no `unsafe`. | 21 unit tests, including every struct offset and size |
| `crates/moonln-abi` | `moonln_abi_version` and `moonln_status_name`, exported as `cdylib`, `staticlib` and `rlib`, each wrapped in `catch_unwind` | 7 unit tests; `ffi/tests/abi_call.c` (46 checks) and `abi_call_cpp.cpp` (10 checks) link the real library and call it |
| `tools/archcheck` | Dependency direction, cycles, external dependencies in runtime crates, .NET optionality, `unsafe` allow-list and `SAFETY:` requirement, header/library symbol equality, .NET binding rules (declared entry points, explicit `EntryPoint`, no `PackageReference`) | 26 unit tests; runs clean on the workspace with `--lib` |
| `bindings/csharp` | `MoonLn.Runtime` over the Tier-1 ABI: `Load()` with host-side major check, `Version`, `StatusName`, typed errors. Multi-targets `netstandard2.0` and `net8.0`, no NuGet dependency | `MoonLn.Runtime.Tests` runs 55 checks against the real library and parses the header to derive the codes and names; exit code 1 on drift |
| `tools/doccheck` | Documentation integrity: links, anchors, tables, fences, requirement ids, reachability, ADR index, ADR status agreement | 7 unit tests; 39 documents, 0 problems. Verified that a status changed in only one of its two places fails the run |
| Toolchain configuration | `rust-toolchain.toml` (1.100.1), `rustfmt.toml`, `clippy.toml`, `deny.toml`, workspace manifest with lints and profiles | `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` all clean locally |
| C contract | `ffi/include/moonln.h`, `moonln_version.h` with compile-time layout assertions | Compiles as C11 and C++17 with `-Wall -Wextra -Wpedantic -Werror` |
| CI | `.github/workflows/ci.yml`: toolchain, fmt, clippy, tests, docs, architecture, C/C++, .NET binding, .NET-free build, dependency policy | **Green on GitHub** for all ten jobs (run 46321387834). The first run found three real defects, all fixed; see the commit log |

## 2. Implemented but not adequately tested

| Item | Gap |
| --- | --- |
| ABI layout on targets other than x86-64 Linux | The layout assertions are compile-time, but CI only builds `ubuntu-latest`. macOS and Windows are untested. |
| `moonln_abi_version` forward compatibility | A larger `struct_size` is accepted and tested; a host built against a *newer* runtime reading the extra fields is not exercised, because no newer runtime exists. |
| Panic path | `catch_unwind` is present on both entry points but no test forces a panic, because neither function can panic. The path is unverified until a fallible function exists. |
| `deny.toml` | The policy is written and wired into CI; the workspace has no external dependencies yet, so the rules have not yet rejected anything. |
| .NET binding on .NET Framework | `netstandard2.0` compiles, but only the `net8.0` asset is executed, on Linux. PowerShell 5.1 and .NET Framework 4.8 are unexercised, and `MOONLN_ABI_PATH` does not apply there. |
| .NET binding on Windows and macOS | Library resolution has candidates for `moonln_abi.dll` and `libmoonln_abi.dylib`, but neither is tested. |
| `moonln_status_class` | Does not exist, so the binding deliberately classifies nothing; every consumer would classify for itself. Recorded as the first ABI gap in [language bridges](../02-interop/language-bridges.md) §6. |

## 3. Documented but not implemented

Everything in this table is a specification, not code. None of it should be
described as "the runtime".

| Area | Where it is specified | State |
| --- | --- | --- |
| Context lifecycle, handle table | architecture spec §7, ADR-0003 | Not started (Phase 2) |
| Value representation | architecture spec §8, `O-03` | Decided by evidence, not implemented |
| Heap and collector | ADR-0003, `O-04` | Not started (Phase 2) |
| Module format, verifier | ADR-0005 (reserved), `O-05` | Not started (Phase 2) |
| Interpreter | ADR-0002 | Prototype only, in `spikes/` |
| AOT / JIT | ADR-0002, ADR-0008 (reserved) | Prototype only (S3) |
| Capability model | architecture spec §9 | Not started (Phase 2) |
| `moonln-cli` | roadmap 2.7 | Not started |
| .NetMoon | interop design §5, ADR-0012 (reserved) | Not started (Phase 6). The Phase 1 .NET binding is not .NetMoon: it wraps the C ABI and adds no .NET-side runtime services. |
| Language bridge recipes (Python, Java, Go, Node) | [language bridges](../02-interop/language-bridges.md) | Documented only; no code in this repository, by policy |
| Luna Script front-end | luna-script-integration | Not started; lives in a separate repository |
| Benchmark harness (roadmap 1.11) | roadmap 1.11 | Not done. The five spikes produced one-off measurements; there is no `benches/` suite yet. |

## 4. Still undecided

| Decision | State after Phase 1 |
| --- | --- |
| `O-01` execution model | Evidence from S2 and S3; recommendation recorded, owner approval outstanding |
| `O-03` value representation | Evidence from S1; recommendation recorded, owner approval outstanding |
| `O-04` garbage collection | Evidence from S4; recommendation recorded, owner approval outstanding |
| `O-06` WebAssembly and browser | Not investigated. No spike was run; nothing in the repository supports a claim either way |
| `O-11` supported targets | Partially answered: x86-64 Linux is the only target that has been built. No cross-target work has been done |

ADR-0001 through ADR-0004 and ADR-0014 remain **Proposed**. Phase 1 produced
evidence for them; it did not accept them.

## 5. Blocked

| Item | Blocker |
| --- | --- |
| .NetMoon | No .NET SDK in the development environment, and no decision on which .NET versions to support |
| `O-02` duplicated runtimes in other Moon repositories | No access to Moon Tool, Moon PlayGame, MoonApp or .NetMoon repositories from this environment |
| Luna Script end-to-end | The compiler and front-end are a separate project; only the IR contract is specified here |
| Cross-platform claims | No CI runner on macOS or Windows |

## What this means

The repository now has a working Rust workspace, a C ABI that a C program can
link against and call, and automated enforcement of the architectural rules. It
does **not** have a runtime: no execution engine, no heap, no module loader, no
context. Phase 2 starts from a foundation that is verified, not from a
specification that is assumed.
