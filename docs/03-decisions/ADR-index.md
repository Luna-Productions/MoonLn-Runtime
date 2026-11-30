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

**Current state: no ADR is Accepted.** All ten are *Proposed* and require review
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
| [ADR-0016](ADR-0016-cross-context-handle-identity.md) | Cross-context handle identity | Proposed (spike S6) | Whether a handle names its context, and whether the 8-byte layout is widened | Phase 1 |
| [ADR-0017](ADR-0017-moir-evolution.md) | MoIR evolution: versioning, sections and declared features | Proposed | One version per incompatible change; a section table; declared feature bits; a partitioned opcode space; a generated schema | Phase 2, before v1 is frozen |
| [ADR-0018](ADR-0018-module-memory-models.md) | Module memory models: managed and linear | Proposed | Whether a module may declare a non-managed memory model, and how the two coexist in one Context | Phase 2, before v1 is frozen |
| [ADR-0019](ADR-0019-appmoon-boundary.md) | AppMoon boundary: negotiation is host-side | Proposed | That MoonLn provides handles and capability names only, and never a component model, discovery or negotiation | Phase 2 |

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
not already planned take the next free number (currently 0020).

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

## 6. What the decision owner must decide

Ten ADRs are **Proposed**. Each one blocks specific work, and none of them can be
accepted by an agent on the owner's behalf (`C-21`). This section is the review
sheet: the question, the evidence, and the consequence of refusal.

| ADR | The question | Evidence to weigh | If rejected |
| --- | --- | --- | --- |
| [ADR-0001](ADR-0001-runtime-language-stack.md) | Do you accept Rust as the primary implementation language, C confined to the ABI, and C# confined to .NET integration? | The two Phase 1 crates are Rust and std-only; `archcheck` already enforces the boundary | The runtime's implementation language is re-opened; every later decision that assumes Rust (AOT backend, GC) is re-opened with it |
| [ADR-0002](ADR-0002-execution-model.md) | Interpreter first, Cranelift AOT second, JIT deferred — is that the right order? | [S2](../06-spikes/S2-interpreter-throughput.md): interpreter 29–42× slower than C. [S3](../06-spikes/S3-cranelift.md): Cranelift within ~2× of C, compiles in <300 µs | Phase 3 has no engine to build; the language cannot run anywhere |
| [ADR-0003](ADR-0003-memory-management.md) | A precise, non-moving tracing collector with handles across the ABI? | [S1](../06-spikes/S1-value-representation.md) and [S4](../06-spikes/S4-garbage-collection.md): mark-sweep pauses within 15% of compaction and never moves an object | The value representation, the handle table and the ABI's pointer rules are re-opened |
| [ADR-0004](ADR-0004-c-abi-boundary.md) | Is a single C ABI the only universal boundary, with handles and version negotiation as specified? | Nine functions implemented and called from C, C++ and C#; 176 + 10 + 138 conformance checks pass | There is no shared boundary: every language would bind the Rust API and .NET would stop being optional |
| [ADR-0014](ADR-0014-errors-and-diagnostics.md) | Are failures values (status + diagnostic), is a trap distinct from a panic, and does a panic poison the Context? | `moonln_status_name` is implemented; codes 0–12 are frozen in the header | Error handling is invented per binding, and the four bindings will disagree |
| [ADR-0015](ADR-0015-language-bridge-scope.md) | Is C# a binding rather than a hub, with other languages binding the C ABI directly? | [S5 addendum](../../spikes/results/s5-dotnet.txt): 33 ms of .NET start-up against 0.78 ms for Rust; the `no-dotnet` job already builds the workspace without .NET | A hub would make .NET mandatory for every host, contradicting `D-01` |
| [ADR-0016](ADR-0016-cross-context-handle-identity.md) | Should a handle record the context that issued it, accepting a 16-byte handle and an ABI break now, rather than a 32-bit ceiling or the current undetected collision? | [S6](../06-spikes/S6-handle-representation-cost.md): the context check costs nothing measurable (0.87 ns against 0.88 ns), the hash-map alternative costs +6.9 ns, and `tests/context_identity.rs` executes the collision that exists today | The limitation becomes permanent for 1.x; the recorded fallback is a process-wide object serial in the existing field, with a 2³²-load ceiling |
| [ADR-0017](ADR-0017-moir-evolution.md) | Should MoIR gain a section table, declared feature bits and a partitioned opcode space, so that a newer module is rejected cleanly and a compiler has a machine-readable contract? | v0 rejects a non-zero `flags`, every unknown opcode and every trailing byte, so today there is no additive change: [alignment audit §5](../00-audit/architectural-alignment-audit.md#5-moir-capability-assessment) | Every addition becomes a version bump, compiler authors guess from prose, and a derivative's only route to a new operation is a private opcode |
| [ADR-0018](ADR-0018-module-memory-models.md) | May a module declare `linear` memory instead of the managed heap, so that a lower-level derivative exists without a fork? | `C-30`, `C-31`; [alignment audit §7](../00-audit/architectural-alignment-audit.md#7-derivative-language-requirements); [ADR-0003](ADR-0003-memory-management.md) covers only the managed model | Every derivative inherits a tracing heap it may not want, and a Rust/C++-flavoured language cannot target MoonLn without forking it |
| [ADR-0019](ADR-0019-appmoon-boundary.md) | Is AppMoon host-side, with MoonLn providing only handles and capability names? | `C-26`, `C-27`; At the baseline commit AppMoon appeared in no crate, symbol or document ([alignment audit §8](../00-audit/architectural-alignment-audit.md#8-appmoon-and-moonln-responsibility-boundaries)) | A component model, a discovery step or a negotiation call becomes core, and `C-27` is violated in the first AppMoon change |

### How to accept one

1. Read the ADR; the evidence links above are the short version.
2. Answer the question in §2 with a yes, a no, or a change.
3. Record the acceptance in **two** places, which `doccheck` then requires to
   agree:

   ```diff
   # 1. the ADR itself, line 5 of its header table
   # docs/03-decisions/ADR-0004-c-abi-boundary.md
   -| Status | **Proposed** |
   +| Status | **Accepted** 2026-11-29, Gustavo |

   # 2. the status column of its row in §3 of this file
   -| ... | C ABI as Tier 1; handles; versioning; error model | Proposed | Phase 1 |
   +| ... | C ABI as Tier 1; handles; versioning; error model | Accepted 2026-11-29 | Phase 1 |
   ```

   `doccheck` compares the first word of both cells and fails the build when they
   differ, so a half-recorded acceptance is an error, not a stale document. The
   date may be written in one place only; the state may not. `docs/README.md`
   deliberately carries no per-ADR status, so there is no third copy to drift.

4. Once an ADR is **Accepted** it is frozen: a changed decision is a new ADR that
   supersedes it, never an edit to the accepted text.
5. Open the next item in the list: accepting ADR-0003 without ADR-0001 is
   possible, but the reverse order leaves the GC design without a language.

### What acceptance unblocks

| Accepted | Unblocks |
| --- | --- |
| ADR-0001 | Phase 2 module skeleton |
| ADR-0002 | Interpreter work (Phase 3) |
| ADR-0003 | Heap and collector work (Phase 2) |
| ADR-0004 | Any further ABI function; every binding |
| ADR-0014 | `moonln_status_class`, diagnostics in the ABI |
| ADR-0015 | No new work; it constrains how bindings are written |
| ADR-0017 | The MoIR v1 specification, and any additive change to the format |
| ADR-0018 | The v1 memory instructions and the second conformance corpus |
| ADR-0019 | Nothing in the runtime; it keeps AppMoon out of it |

Accepting all six closes the Phase 1 exit criterion "ADR-0001…0004 reviewed; each
is either Accepted or explicitly revised". Nothing else in Phase 1 is outstanding:
the benchmark harness (roadmap 1.11) now exists in `benches/harness` with a
committed baseline, and ADR-0004 and ADR-0014 have working implementations behind
them. What is left is the review itself.

## 7. Template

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
