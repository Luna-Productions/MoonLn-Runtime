# Architecture Decision Records

## 1. What an ADR is here

An ADR records a decision, the context that forced it, the alternatives that were
rejected and the consequences accepted. It is written for the engineer who joins
in three years and asks "why is it like this?".

Rules:

| Rule | Reason |
| --- | --- |
| ADRs are immutable once **Accepted**. | History must stay honest; a changed decision gets a new ADR that supersedes the old one. |
| Every ADR names its status and date. | A reader must know whether the decision is binding. |
| Every ADR lists rejected alternatives. | Prevents re-litigating settled questions and exposes weak reasoning. |
| Every ADR lists consequences, including negative ones. | A decision with no cost is a decision that was not analysed. |
| Every ADR states how it is enforced or validated. | A decision with no mechanism is an intention, not a decision. |

## 2. Status legend

| Status | Meaning |
| --- | --- |
| **Proposed** | Written for review. Not binding. Code may be written against it, but it can change. |
| **Accepted** | Approved by the decision owner. Binding. |
| **Rejected** | Considered and refused; kept so it is not proposed again without new evidence. |
| **Superseded by ADR-NNNN** | Replaced. Kept unchanged for history. |

**Current state: no ADR is Accepted.** All six are *Proposed* and require review
by the project owner (`C-21`, `C-25`).

## 3. Index

| ID | Title | Status | Decides | Gate |
| --- | --- | --- | --- | --- |
| [ADR-0001](ADR-0001-runtime-language-stack.md) | Runtime implementation language stack: Rust, C, C# | Proposed | Which language owns which responsibility; what each may not do | Phase 1 |
| [ADR-0002](ADR-0002-execution-model.md) | Execution model strategy | Proposed (spikes S1–S5) | Interpreter baseline, Cranelift AOT, JIT deferred | Phase 1 |
| [ADR-0003](ADR-0003-memory-management.md) | Memory management strategy | Proposed (spikes S1, S4) | Precise non-moving tracing GC; handle table; representation open | Phase 1 |
| [ADR-0004](ADR-0004-c-abi-boundary.md) | A single C ABI as the universal boundary | Proposed | C ABI as Tier 1; handles; versioning; error model | Phase 1 |
| [ADR-0014](ADR-0014-errors-and-diagnostics.md) | Errors, traps and diagnostics at the boundary | Proposed | Failure classes; fixed-size diagnostics; trap vs panic; context poisoning | Phase 2 |
| [ADR-0015](ADR-0015-language-bridge-scope.md) | Language bridge scope: C# is a binding, not a hub | Proposed | Thin P/Invoke binding; no language routed through another's runtime; no binding generator | Phase 1 |

## 4. Planned ADRs (not yet written)

These decisions are referenced by the documents above but do not have an ADR yet.
They are listed so that no decision is silently made in code review.

| Planned | Subject | Needs | Phase |
| --- | --- | --- | --- |
| ADR-0005 | Module and package container format | Fixtures + a written spec | 2 |
| ADR-0006 | Capability model and identifier scheme | Security review | 2 |
| ADR-0007 | Intrinsic catalogue governance | Joint runtime/language agreement | 2 |
| ADR-0008 | AOT backend: Cranelift-only vs Cranelift + LLVM | S3 results + Core requirements | 4 |
| ADR-0009 | Deterministic execution mode semantics | PlayGame requirements | 5 |
| ADR-0010 | Debugging protocol: custom vs DAP | Moon Tool requirements | 3 |
| ADR-0011 | Hot reload scope | PlayGame requirements | 5 |
| ADR-0012 | .NetMoon primary direction and packaging | .NetMoon requirements | 6 |
| ADR-0013 | Dependency and supply-chain policy | Security review | 1 |

Numbers 0005-0013 are reserved for the decisions above. New decisions that are
not already planned take the next free number (currently 0016).

## 5. Process

1. Open an issue describing the problem, not the solution.
2. Write the ADR from the template below on a branch; mark it **Proposed**.
3. Gather the spike results or evidence the ADR claims to rely on. An ADR that
   cites a measurement must link to it.
4. Review with the decision owner plus anyone who owns an affected boundary
   (language, tooling, .NetMoon, PlayGame).
5. On approval, set **Accepted** and the date; update any superseded ADR's status
   line — never its content.
6. Update the affected architecture documents in the same change.

## 6. Template

```markdown
# ADR-NNNN — Title

| Field | Value |
| --- | --- |
| Status | Proposed / Accepted / Rejected / Superseded by ADR-NNNN |
| Date | YYYY-MM-DD |
| Decision owners | ... |
| Related | requirement ids, documents |

## 1. Context
What forces a decision now? What constraints apply?

## 2. Decision
What is decided, precisely enough to implement.

## 3. Rationale
Why this option, in terms of the constraints — not in terms of popularity.

## 4. Consequences
Positive, negative and neutral. Negative consequences are mandatory.

## 5. Rejected alternatives
Each with the reason it lost.

## 6. Enforcement or validation
How the decision is checked: tests, lints, reviews, spikes.

## 7. Open questions
What this ADR deliberately does not settle.
```
