# MoonLn Documentation

This directory holds the architectural baseline of MoonLn. It is written to be
read in order the first time, and used as a reference afterwards.

Two entry points matter more than the rest:

* if you are **reviewing a decision**, read
  [§6 of the ADR index](03-decisions/ADR-index.md#6-what-the-decision-owner-must-decide):
  it lists the six decisions waiting for the owner, with the question each one
  answers and what changes if it is rejected;
* if a **term is unfamiliar**, read the [glossary](glossary.md);
* if you are **about to write code**, read [the best route](04-roadmap/best-route.md)
  first: it says which work is unblocked and which is waiting on a decision that
  nobody has made yet.

## Reading order

| # | Document | What it answers |
| --- | --- | --- |
| 1 | [Repository audit](00-audit/repository-audit.md) | What did the repository contain before any of this work? A historical snapshot of the first commit, not a description of today. |
| 2 | [Requirements, assumptions, risks](00-audit/requirements-and-risks.md) | What is confirmed, what is proposed, what is undecided, what could go wrong? |
| 2a | [Architectural alignment audit](00-audit/architectural-alignment-audit.md) | Does the runtime as built support the confirmed Luna Script, derivative and AppMoon direction, and where exactly are the gaps? |
| 3 | [Architecture specification](01-architecture/architecture-specification.md) | What is MoonLn, what is it not, and how is it built? |
| 4 | [Component boundaries](01-architecture/component-boundaries.md) | Which component owns which responsibility? |
| 5 | [Dependency and integration model](01-architecture/dependency-model.md) | What may depend on what, and how do products embed the runtime? |
| 6 | [Repository structure](01-architecture/repository-structure.md) | Where does the code go? |
| 7 | [Interoperability design](02-interop/interoperability-design.md) | How do C, C# and other languages talk to the runtime? |
| 8 | [Error, trap and diagnostic model](02-interop/error-model.md) | What does each status code mean, who fixes it, and is the Context still usable? |
| 9 | [Luna Script integration](02-interop/luna-script-integration.md) | What does first-class integration mean, concretely? |
| 10 | [Luna Script bootstrap](02-interop/luna-script-bootstrap.md) | What does the runtime owe before the language can be built, and what can start today? |
| 11 | [Language bridges](02-interop/language-bridges.md) | Which languages have a bridge, which have a recipe, and why C# is not a hub? |
| 12 | [Derivative language architecture](02-interop/derivative-language-architecture.md) | How can third parties specialise Luna Script without fragmenting the runtime? |
| 12a | [MoIR v0](02-interop/moir-v0.md) | What exactly does the runtime execute today: image layout, instruction set, verifier rules and limits? |
| 12b | [MoIR v0 conformance vectors](02-interop/moir-v0-conformance.md) | Which byte images and outcomes can a front-end test against today? |
| 13 | [Execution model comparison](03-decisions/execution-model-comparison.md) | Why interpreter + AOT, and why not JIT first? |
| 14 | [ADR index](03-decisions/ADR-index.md) | The decisions, their status and the process |
| 15 | [Implementation status](00-audit/implementation-status.md) | What is actually built and tested today, as opposed to specified? |
| 15a | [Framework requirements](07-consumers/framework-requirements.md) | What do Moon Tool, Moon PlayGame, MoonApp, .NetMoon and Luna Script need from the runtime, and in which order? |
| 16 | [Spike reports](06-spikes/README.md) | What did the six experiments measure, and what did they conclude? |
| 17 | [Roadmap](04-roadmap/development-roadmap.md) | What happens in which order, and what proves each phase is done? |
| 17a | [Best route](04-roadmap/best-route.md) | Given the open decisions, the open gaps and the phase exit criteria, what is the next thing to do — and what must not be done before it? |
| 18 | [Engineering maturity](08-maturity/maturity-assessment.md) | How mature is MoonLn's engineering per pillar, what does it borrow from dotnet/runtime, which gaps are open, and what evidence closes each one? |
| 19 | [Visual identity](05-brand/identity.md) | What is the logo system, and what was wrong with the previous artwork? |
| — | [Glossary](glossary.md) | What does this word mean, and which document defines it? Reference, not reading order. |

## Document status

| Document | Status | Contains |
| --- | --- | --- |
| Repository audit | Final for this commit | Verified facts only |
| Requirements and risks | Living | Confirmed requirements, recommendations, open decisions, assumptions, risks |
| Architectural alignment audit | Living | Evidence-based verdict per objective, MoIR capability assessment, gap register with owners, compatibility matrix, proposed ADRs |
| Architecture specification | Draft for review | Proposal |
| Component boundaries | Draft for review | Proposal |
| Dependency model | Draft for review | Proposal |
| Repository structure | Draft for review | Proposal |
| Interoperability design | Draft for review | Proposal |
| Error, trap and diagnostic model | Draft for review | Proposal + code semantics for the ABI |
| Luna Script integration | Draft for review | Proposal + contract requirements |
| Luna Script bootstrap | Living | Prerequisite checklist + what is unblocked |
| Language bridges | Living | What each bridge is, and what is deliberately absent |
| Derivative architecture | Draft for review | Proposal + governance |
| Execution model comparison | Analysis | Measurements pending (Phase 1 spikes) |
| ADRs (0001–0004, 0014, 0015) | Not repeated here | Status and evidence live in the [ADR index](03-decisions/ADR-index.md#3-index); this table deliberately holds no second copy to drift |
| Implementation status | Living | Verified state of the code, re-checked each phase |
| Spike reports | Measured | Raw results plus limitations and recommendations |
| Roadmap | Draft for review | Proposal |
| Engineering maturity | Living | Assessment with evidence, .NET comparison, gap register, maturity roadmap, validation matrix |
| Best route | Living | A computed ordering with its inputs named; revised when an input changes |
| Visual identity | Draft for review | Proposal + audit of the supplied artwork |
| Glossary | Living | Short definitions, each pointing at the document that owns it |

## Labels used throughout

| Label | Meaning |
| --- | --- |
| `[CONFIRMED]` | Stated in the project brief; a constraint. |
| `[DERIVED]` | A consequence of a confirmed requirement. |
| `[RECOMMENDED]` | A proposal from these documents; not binding until its ADR is accepted. |
| `[OPEN]` | Undecided, with a decision criterion and a phase in which it closes. |
| `[ASSUMPTION]` | Believed true but unverified; invalidating it forces a design review. |

Full definitions and the identifier scheme (`C-*`, `D-*`, `P-*`, `O-*`, `A-*`,
`R-*`) are in
[requirements-and-risks.md](00-audit/requirements-and-risks.md).

## Deliverable traceability

The project brief asked for ten artefacts. Each maps to exactly one document:

| Brief deliverable | Document |
| --- | --- |
| Architecture specification | [01-architecture/architecture-specification.md](01-architecture/architecture-specification.md) |
| Runtime component boundaries and responsibilities | [01-architecture/component-boundaries.md](01-architecture/component-boundaries.md) |
| Dependency and integration diagram | [01-architecture/dependency-model.md](01-architecture/dependency-model.md) |
| Proposed repository and module structure | [01-architecture/repository-structure.md](01-architecture/repository-structure.md) |
| Language interoperability design | [02-interop/interoperability-design.md](02-interop/interoperability-design.md) |
| Luna Script integration strategy | [02-interop/luna-script-integration.md](02-interop/luna-script-integration.md) |
| Derivative language architecture | [02-interop/derivative-language-architecture.md](02-interop/derivative-language-architecture.md) |
| Comparison of execution models | [03-decisions/execution-model-comparison.md](03-decisions/execution-model-comparison.md) |
| Technology decision record (Rust / C / C#) | [03-decisions/ADR-0001-runtime-language-stack.md](03-decisions/ADR-0001-runtime-language-stack.md) |
| Phased development roadmap | [04-roadmap/development-roadmap.md](04-roadmap/development-roadmap.md) |
| Best route from the current state | [04-roadmap/best-route.md](04-roadmap/best-route.md) |
| Architectural alignment audit (Luna Script, derivatives, AppMoon) | [00-audit/architectural-alignment-audit.md](00-audit/architectural-alignment-audit.md) |

Plus one artefact the brief required as a precondition:

| Precondition | Document |
| --- | --- |
| Repository audit | [00-audit/repository-audit.md](00-audit/repository-audit.md) |

## Supporting artefacts

Documents describe the contract; these files make parts of it checkable.

| Artefact | Purpose |
| --- | --- |
| [`ffi/include/moonln.h`](../ffi/include/moonln.h) | Tier-1 C ABI: status codes, POD types, version negotiation, context and module operations. Every declared function is implemented in `crates/moonln-abi`. |
| [`ffi/tests/abi_smoke.c`](../ffi/tests/abi_smoke.c) | Compile-time contract test: struct sizes, field offsets, code values, C++ compatibility. |
| [`ffi/tests/abi_call.c`](../ffi/tests/abi_call.c) | Link-time conformance test: builds MoIR images by hand, loads and runs them, and checks every status the slice can produce (176 checks). |
| [`benches/harness`](../benches/harness/) | Benchmark harness with a committed baseline and a regression gate. |
| [`crates/moonln-cli`](../crates/moonln-cli/) | The `moonln` command: `run`, `verify` and `inspect`, with stable exit codes. |
| [`tools/doccheck`](../tools/doccheck/) | Documentation integrity checker: Rust crate, standard library only. Links, anchors, tables, fences, requirement ids, reachability, ADR coverage. |
| [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) | Runs both of the above, plus formatting, clippy, tests, architecture rules, the C/C++ link tests, the .NET-free build and the dependency policy, on every push and pull request. |
| [`assets/brand/`](../assets/brand/) | Logo system and preview gallery. |
| [`SECURITY.md`](../SECURITY.md) | Vulnerability reporting, scope, security model. |
| [`CONTRIBUTING.md`](../CONTRIBUTING.md) | How to propose a change, and which checks to run. |

## What this documentation does not contain

* Any claim that the runtime exists.
* Any Luna Script language specification (owned by the language project).
* Any measured performance number. All figures are labelled targets awaiting the
  Phase 1 spikes.
* Any accepted decision. All ADRs are **Proposed** until the project owner signs
  off.

## Changing these documents

* Architecture documents are living; edit them with the design.
* ADRs are immutable once accepted; supersede them with a new ADR.
* If a change affects a confirmed requirement, update
  [requirements-and-risks.md](00-audit/requirements-and-risks.md) in the same
  change and note the reason.

## Validating this documentation

A dependency-free checker enforces the mechanical properties a reviewer should
not have to verify by eye. It is a Rust crate with no dependencies, so it builds
with the same toolchain as the runtime:

```bash
cargo run --quiet --manifest-path tools/doccheck/Cargo.toml
```

It fails on a broken relative link or heading anchor, a table with inconsistent
columns, an unbalanced code fence, a requirement identifier (`C-*`, `D-*`,
`P-*`, `O-*`, `A-*`, `R-*`) that is referenced but not defined in
[requirements-and-risks.md](00-audit/requirements-and-risks.md), a document that
is not reachable from this index, and an ADR that is missing from the
[ADR index](03-decisions/ADR-index.md).

This exists because documentation is treated as part of the product
(principle P10, constraint D-08): a specification that points at a document that
no longer exists is a defect, and defects should be caught by a machine rather
than by a reader.
