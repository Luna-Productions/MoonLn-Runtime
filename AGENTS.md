# Working in this repository

Instructions for anyone — human or agent — making changes here. It is the short
version; the authority is in `docs/`.

## What this project is

MoonLn is the single runtime for the Moon ecosystem: Moon Tool, Moon PlayGame,
MoonApp, .NetMoon and Luna Script all run on it. The runtime is written in Rust;
C is the ABI; C# is a binding and .NetMoon. There is no execution engine yet —
see [docs/00-audit/implementation-status.md](docs/00-audit/implementation-status.md)
before assuming anything exists.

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
| A check on the docs | `tools/doccheck` | Link, anchor, table, id and reachability checks |
| An experiment | `spikes/s<N>-<topic>/` with `run.sh` and output in `spikes/results/` | Excluded from the workspace; never a dependency |
| A decision | `docs/03-decisions/ADR-NNNN-<slug>.md` + a row in the ADR index | Numbers 0005–0013 are reserved; next free is 0016 |
| A document | `docs/<section>/` + a row in `docs/README.md` | Unreachable documents fail the build |

## Before you commit

```bash
sh scripts/check.sh
```

It runs formatting, lints, tests, doccheck, archcheck, the C and C++ conformance
programs and — when a .NET SDK is installed — the binding's 55 checks. It does
not stop at the first failure. CI runs the same steps as separate jobs.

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

## Reading order, if you are new

`README.md` → `docs/README.md` → `docs/glossary.md` when a term is unfamiliar →
`docs/03-decisions/ADR-index.md` §6 when you want to know what is waiting for a
decision.
