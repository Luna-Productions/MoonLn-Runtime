<p align="center">
  <img src="assets/brand/moonln-logo.svg" alt="MoonLn" width="420">
</p>

# MoonLn

[![CI](https://github.com/Luna-Productions/MoonLn-Runtime/actions/workflows/ci.yml/badge.svg)](https://github.com/Luna-Productions/MoonLn-Runtime/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-000000.svg)](Cargo.toml)

MoonLn is the central runtime of the Moon ecosystem and the execution foundation
for Luna Script. It loads compiled modules, manages their memory, schedules their
work, mediates access to the outside world through capabilities, and exposes one
stable boundary to every host that embeds it.

```
MoonLn        central runtime
Moon Tool     development tooling
Moon PlayGame game framework
.NetMoon      .NET interoperability
MoonApp       application framework
```

Luna Script has first-class, native integration with MoonLn, and it is a
separate project: the language is built *on* the runtime, not inside it. Other
languages participate through the C ABI, with .NetMoon for .NET interoperability.
A Luna Script application does not require .NET.

## Status

**Phase 2 — the first executable slice runs; it is not a language runtime yet.**

A host can create a context, load a module image, run it, read an `i64` result,
read a diagnostic and destroy the context — from Rust, from C and from .NET, with
the same behaviour in all three. The instruction set is eight opcodes with `i64`
values only: no calls, no memory, no aggregates, no imports, and therefore no Luna
Script program can be compiled to it yet. It is specified in
[MoIR v0](docs/02-interop/moir-v0.md).

What exists, and is checkable rather than described:

* a Rust workspace (`crates/moonln-abi-types`, `crates/moonln-core`,
  `crates/moonln-abi`) with formatting, lints and tests enforced;
* `moonln-core`: the Context, a generation-checked handle table, the MoIR v0
  decoder, a five-rule verifier and a stack interpreter with checked arithmetic
  and a step budget — 49 unit tests and seven integration suites, including 5 000
  mutated module images that must never panic the runtime;
* nine implemented C ABI functions, which a C program links against and calls
  ([`ffi/tests/abi_call.c`](ffi/tests/abi_call.c), 176 checks) — the header
  contract in [`ffi/include/moonln.h`](ffi/include/moonln.h) is no longer
  declarations only;
* a .NET binding, [`bindings/csharp`](bindings/csharp/), which wraps that same ABI
  and passes 94 conformance checks against the real library, including running a
  module end to end;
* `benches/harness`, a benchmark harness with a committed baseline and a 10%
  regression gate, so a slowdown is visible in the commit that causes it;
* `tools/archcheck`, which makes the architectural rules executable: dependency
  direction, cycles, external dependencies in runtime crates, .NET optionality,
  the `unsafe` policy and the header/library symbol surface;
* `tools/doccheck`, which validates the documentation on every push;
* CI that builds with .NET removed from `PATH`, so the "Luna Script does not need
  .NET" requirement is tested rather than asserted — and a separate job that
  builds and tests the binding, so the two claims stay symmetric;
* five technical spikes with committed measurements, which turned three open
  decisions from assumptions into evidence.

What is deliberately **not** here: the Luna Script compiler, its parser, its
standard library and .NetMoon. The
[Luna Script bootstrap](docs/02-interop/luna-script-bootstrap.md) records what the
runtime owes before that language work can start, and what can start today.

Every ADR remains **Proposed**: Phase 1 produced the measurements, it did not
close the decisions. The precise state, including what is documented but not
implemented, is in
[docs/00-audit/implementation-status.md](docs/00-audit/implementation-status.md).

The visual identity has been refactored alongside the documentation: the logo is
now a vector system with light, dark and monochrome variants, and the
inconsistencies found in the previous artwork are recorded in
[docs/05-brand/identity.md](docs/05-brand/identity.md).

## The `moonln` command

`cargo run -p moonln-cli -- <command>` (or `target/release/moonln` after a build):

```bash
moonln run module.moir             # verify, execute, print the i64 result
moonln run module.moir --budget 50 # same, with an explicit step budget
moonln verify module.moir          # decode and verify without executing
moonln inspect module.moir         # instruction listing with byte offsets
```

Exit codes are part of the interface: `0` success, `1` the module was rejected,
trapped or ran out of budget, `2` the command line was wrong, `3` the file could
not be read. A diagnostic goes to stderr and names the status and the IR offset:

```text
error: module.moir: moonln_e_verify: add needs two operands but the stack holds 0 (ir offset 12)
```

## Build and test

Requires a C compiler and `rustup` (the toolchain is pinned by
`rust-toolchain.toml`); the .NET SDK is only needed for `bindings/csharp`.

```bash
sh scripts/check.sh
```

That one command runs formatting, lints, tests, the documentation and
architecture checkers, and the C, C++ and (if a .NET SDK is present) C#
conformance programs. It does not stop at the first failure, and it skips the
.NET steps with a note when no SDK is installed.

[CONTRIBUTING.md](CONTRIBUTING.md) lists each command individually, and
[AGENTS.md](AGENTS.md) explains where a change belongs and what will fail the
build.

## Architecture at a glance

```
L5  host & bindings   moonln-host · moonln-abi (C) · C# binding · debugger · CLI
L4  services          capability providers · schedulers · tracing sinks
L3  execution         interpreter · AOT (Cranelift) · JIT (deferred)
L2  code & loading    MoIR · verifier · package loader
L1  core              values · heap · GC · handles · contexts
L0  abi types         POD layout · error codes · versions
```

* One runtime for every Moon framework; frameworks add libraries and
  capabilities, never executors.
* One C ABI as the universal boundary; Rust and C# surfaces sit on the same
  behaviour.
* Deny-by-default capabilities; no ambient authority.
* .NET is optional in both build and run time.

Read [the architecture specification](docs/01-architecture/architecture-specification.md)
for the full picture, or [the dependency model](docs/01-architecture/dependency-model.md)
for the diagrams.

## Key decisions

| Decision | Status |
| --- | --- |
| [ADR-0001](docs/03-decisions/ADR-0001-runtime-language-stack.md) — Rust primary, C for the ABI, C# for .NetMoon | Proposed |
| [ADR-0002](docs/03-decisions/ADR-0002-execution-model.md) — interpreter baseline + Cranelift AOT, JIT deferred | Proposed |
| [ADR-0003](docs/03-decisions/ADR-0003-memory-management.md) — precise non-moving tracing GC, handles across the ABI | Proposed |
| [ADR-0004](docs/03-decisions/ADR-0004-c-abi-boundary.md) — single C ABI as the stable boundary | Proposed |
| [ADR-0014](docs/03-decisions/ADR-0014-errors-and-diagnostics.md) — failures are values; traps are not exceptions; a panic poisons the Context | Proposed |
| [ADR-0015](docs/03-decisions/ADR-0015-language-bridge-scope.md) — C# is a binding, not a hub; no language is routed through another's runtime | Proposed |

Six decisions are waiting for the owner. The
[review sheet](docs/03-decisions/ADR-index.md#6-what-the-decision-owner-must-decide)
gives the question, the evidence and the consequence of refusal for each one.

The comparison behind ADR-0002 is in
[execution-model-comparison.md](docs/03-decisions/execution-model-comparison.md).

## Documentation

| Start here | |
| --- | --- |
| [Documentation index](docs/README.md) | Reading order and deliverable traceability |
| [Repository audit](docs/00-audit/repository-audit.md) | What exists today, and what does not |
| [Requirements and risks](docs/00-audit/requirements-and-risks.md) | Confirmed requirements, assumptions, open decisions, risk register |
| [Architecture specification](docs/01-architecture/architecture-specification.md) | The design |
| [Component boundaries](docs/01-architecture/component-boundaries.md) | Who owns what |
| [Repository structure](docs/01-architecture/repository-structure.md) | Proposed layout |
| [Interoperability](docs/02-interop/interoperability-design.md) | C ABI and .NetMoon |
| [Language bridges](docs/02-interop/language-bridges.md) | Which languages can call MoonLn, and how |
| [Error model](docs/02-interop/error-model.md) | Status codes, traps, diagnostics, what survives a failure |
| [Luna Script integration](docs/02-interop/luna-script-integration.md) | Native integration contract |
| [Luna Script bootstrap](docs/02-interop/luna-script-bootstrap.md) | What the runtime owes before the language can be built |
| [Derivatives](docs/02-interop/derivative-language-architecture.md) | Profiles, dialects, compatibility |
| [Implementation status](docs/00-audit/implementation-status.md) | What is built and tested, versus specified |
| [Engineering maturity](docs/08-maturity/maturity-assessment.md) | How mature each pillar is, what is borrowed from dotnet/runtime, the gap register and the validation matrix |
| [Glossary](docs/glossary.md) | Every term, with the document that defines it |
| [Roadmap](docs/04-roadmap/development-roadmap.md) | Phases, gates, exit criteria |
| [Brand](docs/05-brand/identity.md) | Logo system, palette, and the audit of the previous artwork |
| [Contributing](CONTRIBUTING.md) | How to propose a change, and the checks to run |
| [Security](SECURITY.md) | Reporting, scope, and the security model |
| [Organisation documentation](https://luna-productions.github.io/luna-docs/) | Company, divisions, and the status of every project |

## Contributing to the architecture

Architectural changes are made through ADRs
([process and template](docs/03-decisions/ADR-index.md#5-process)). A code change
that crosses a boundary described in
[component-boundaries.md](docs/01-architecture/component-boundaries.md) is an
architecture change and needs an ADR first.

Code that does not cross a boundary is welcome without an ADR: tests, bindings
that only wrap declared symbols, documentation and tooling. What is not accepted
is an implementation that decides an open question by accident — the six
Proposed ADRs are open questions, and `archcheck` fails the build when code
drifts from them.

## Licence

Apache License 2.0 — see [LICENSE](LICENSE).