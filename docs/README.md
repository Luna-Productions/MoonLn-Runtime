# MoonLn Documentation

This directory holds the architectural baseline of MoonLn. It is written to be
read in order the first time, and used as a reference afterwards.

## Reading order

| # | Document | What it answers |
| --- | --- | --- |
| 1 | [Repository audit](00-audit/repository-audit.md) | What exists in this repository today? (Spoiler: a licence and a title.) |
| 2 | [Requirements, assumptions, risks](00-audit/requirements-and-risks.md) | What is confirmed, what is proposed, what is undecided, what could go wrong? |
| 3 | [Architecture specification](01-architecture/architecture-specification.md) | What is MoonLn, what is it not, and how is it built? |
| 4 | [Component boundaries](01-architecture/component-boundaries.md) | Which component owns which responsibility? |
| 5 | [Dependency and integration model](01-architecture/dependency-model.md) | What may depend on what, and how do products embed the runtime? |
| 6 | [Repository structure](01-architecture/repository-structure.md) | Where does the code go? |
| 7 | [Interoperability design](02-interop/interoperability-design.md) | How do C, C# and other languages talk to the runtime? |
| 8 | [Luna Script integration](02-interop/luna-script-integration.md) | What does first-class integration mean, concretely? |
| 9 | [Derivative language architecture](02-interop/derivative-language-architecture.md) | How can third parties specialise Luna Script without fragmenting the runtime? |
| 10 | [Execution model comparison](03-decisions/execution-model-comparison.md) | Why interpreter + AOT, and why not JIT first? |
| 11 | [ADR index](03-decisions/ADR-index.md) | The decisions, their status and the process |
| 12 | [Roadmap](04-roadmap/development-roadmap.md) | What happens in which order, and what proves each phase is done? |
| 13 | [Visual identity](05-brand/identity.md) | What is the logo system, and what was wrong with the previous artwork? |

## Document status

| Document | Status | Contains |
| --- | --- | --- |
| Repository audit | Final for this commit | Verified facts only |
| Requirements and risks | Living | Confirmed requirements, recommendations, open decisions, assumptions, risks |
| Architecture specification | Draft for review | Proposal |
| Component boundaries | Draft for review | Proposal |
| Dependency model | Draft for review | Proposal |
| Repository structure | Draft for review | Proposal |
| Interoperability design | Draft for review | Proposal |
| Luna Script integration | Draft for review | Proposal + contract requirements |
| Derivative architecture | Draft for review | Proposal + governance |
| Execution model comparison | Analysis | Measurements pending (Phase 1 spikes) |
| ADR-0001 … ADR-0004 | **Proposed** | None accepted yet |
| Roadmap | Draft for review | Proposal |
| Visual identity | Draft for review | Proposal + audit of the supplied artwork |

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

Plus one artefact the brief required as a precondition:

| Precondition | Document |
| --- | --- |
| Repository audit | [00-audit/repository-audit.md](00-audit/repository-audit.md) |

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
not have to verify by eye:

```bash
python3 tools/check_docs.py
```

It fails on a broken relative link or heading anchor, a table with inconsistent
columns, an unbalanced code fence, and a requirement identifier (`C-*`, `D-*`,
`P-*`, `O-*`, `A-*`, `R-*`) that is referenced but not defined in
[requirements-and-risks.md](00-audit/requirements-and-risks.md).

This exists because documentation is treated as part of the product
(principle P10, constraint D-08): a specification that points at a document that
no longer exists is a defect, and defects should be caught by a machine rather
than by a reader.
