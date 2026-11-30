# Working in this repository

Instructions for anyone — human or agent — making changes here. It is the short
version; the authority is in `docs/`.

## What this project is

MoonLn is the single runtime for the Moon ecosystem: Moon Tool, Moon PlayGame,
MoonApp, .NetMoon and Luna Script all run on it. The runtime is written in Rust;
C is the ABI; C# is a binding and .NetMoon.

What exists today is one executable vertical slice: a Context with a
generation-checked handle table, a decoder and five-rule verifier for MoIR v0, a
stack interpreter for eight `i64` opcodes, nine C ABI functions, the C# binding
over them, and the `moonln` CLI (`run`, `verify`, `inspect`). There is no heap,
no garbage collector, no function call, no import and no AOT engine.
[docs/00-audit/implementation-status.md](docs/00-audit/implementation-status.md)
is the single source of truth for what is built and how it is tested; do not
restate its counts elsewhere, link to it.

Before starting work, read [the best route](docs/04-roadmap/best-route.md). It
names which Phase 2 deliverables are unblocked, which are waiting on an open
decision, and the two lanes (runtime capability, engineering maturity) that must
not compete for the same change. Starting blocked work is the most expensive
mistake available here, because the blocked work is all foundation.

## Rules that are not negotiable

| Rule | Where it comes from |
| --- | --- |
| One runtime. Frameworks add libraries and capabilities, never executors. | `C-01`, risk `R-01` |
| The C ABI in `ffi/include/moonln.h` is the only universal boundary. | [ADR-0004](docs/03-decisions/ADR-0004-c-abi-boundary.md) |
| No language is routed through another language's runtime. .NET is never a prerequisite. | [ADR-0015](docs/03-decisions/ADR-0015-language-bridge-scope.md), `D-01` |
| Luna Script is a separate project. No parser, no stdlib, no `luna_*` symbol here. | [luna-script-bootstrap.md](docs/02-interop/luna-script-bootstrap.md) |
| Every ADR is **Proposed**. Only the owner accepts one. Do not mark one Accepted. | `C-21` |
| Commits go directly on `main`, linear history, no merge commits, no PRs. | `CONTRIBUTING.md` §Commits |
| No Python, JavaScript or HTML in the repository. Tooling is Rust, CI is YAML, review is Markdown. | `repository-structure.md` §2.1 |
| No placeholder code. A function that pretends to work is worse than an absent one. | `C-25` |

## Where things go

| You are adding | It goes in | Notes |
| --- | --- | --- |
| An ABI function | `ffi/include/moonln.h` + `crates/moonln-abi` + a check in `ffi/tests/abi_call.c` | Read `ffi/tests/README.md` first |
| A runtime component | `crates/moonln-<component>` | Declare the layer in `docs/01-architecture/component-boundaries.md` |
| A .NET-side call | `bindings/csharp/MoonLn.Runtime/NativeMethods.cs` | Only symbols the header declares; `archcheck` enforces it |
| A check on the architecture | `tools/archcheck/src/<rule>.rs` + unit tests | A rule that is not executable is a suggestion |
| A check on the docs | `tools/doccheck` | Link, anchor, table, id, reachability, repository-map and crate-coverage checks |
| A malformed module that must stay rejected | `crates/moonln-core/tests/corpus/` as `bad_<slug>.moir` | The file name states the expected outcome; see `tests/corpus.rs` |
| A published conformance vector | `docs/02-interop/moir-v0-conformance.md` + the generator list in `crates/moonln-core/tests/vectors.rs` | Never hand-write the hex: run `cargo test -p moonln-core --test vectors -- --ignored --nocapture` and paste the rows |
| A defect in the decoder, verifier or interpreter | A regression file in the corpus first, then the fix | A fixed defect without a corpus file comes back |
| An experiment | `spikes/s<N>-<topic>/` with `run.sh` and output in `spikes/results/` | Excluded from the workspace; never a dependency |
| A decision | `docs/03-decisions/ADR-NNNN-<slug>.md` + a row in the ADR index | Numbers 0005–0013 are reserved; next free is 0016 |
| A document | `docs/<section>/` + a row in `docs/README.md` | Unreachable documents fail the build |

## Before you commit

```bash
sh scripts/check.sh
```

It runs formatting, the lockfile check, lints, tests, benchmarks, doccheck,
archcheck, the C and C++ conformance programs and — when a .NET SDK is installed —
the binding's 138 checks. It does not stop at the first failure. CI runs the same
steps as separate jobs, on Linux, macOS and Windows.

## What will fail your build, and why

| Failure | Cause |
| --- | --- |
| `archcheck: crate is not a workspace member` | A directory under `crates/` or `tools/` with a `Cargo.toml` that the workspace does not list |
| `archcheck: dependency points upwards` | A crate depending on a layer above it |
| `archcheck: external dependency in a runtime crate` | A `crates/` crate using a third-party crate; only `tools/` and `spikes/` may |
| `archcheck: unsafe` | `unsafe` outside the allow-list, or without a `// SAFETY:` comment |
| `archcheck: not declared in ffi/include/moonln.h` | A `DllImport` naming a symbol the header does not have |
| `archcheck: symbol in the library but not the header` | An export without a declaration, or the reverse |
| `doccheck: not reachable from docs/README.md` | A new document without an index row |
| `doccheck: says "accepted" but ... says "proposed"` | An ADR's status was changed in one of its two places; change the other, or revert |
| `doccheck: missing anchor` | A link to a heading that does not exist; anchors are slugified headings |
| `doccheck: marked exists but is not in the repository` | The map in `repository-structure.md` outlived a file; fix the map or restore the file |
| `doccheck: crate ... has no row in the status table` | A new crate nobody can assess; add its row to `implementation-status.md` |
| `vector ... does not do what the document says` | A published conformance row the runtime no longer satisfies; fix the runtime, or the row if the row was wrong |
| `the document names opcode ... differently from the runtime` | `moir-v0.md` and `Op::mnemonic` disagree; the code is the authority |
| `archcheck: exported but not recorded in ffi/abi-symbols.txt` | A public symbol added without review; record it in the same commit |

## Reading order, if you are new

`README.md` → `docs/README.md` → `docs/glossary.md` when a term is unfamiliar →
`docs/03-decisions/ADR-index.md` §6 when you want to know what is waiting for a
decision → `docs/08-maturity/maturity-assessment.md` when you want to know how
mature each part of the engineering is, and what evidence backs the claim.
