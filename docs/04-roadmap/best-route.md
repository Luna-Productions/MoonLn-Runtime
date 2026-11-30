# The best route from here

## 1. What this document is

A computed ordering, not a wish list. The
[development roadmap](development-roadmap.md) says what the phases are; the
[ADR index](../03-decisions/ADR-index.md) says which decisions are open; the
[gap register](../08-maturity/engineering-gaps.md) says what is wrong. This page
answers one question: **given all of that, what is the next thing to do, and what
must not be done before it?**

It uses the repository's own labels rather than inventing a vocabulary:
`[CONFIRMED]` for what the brief requires, `[RECOMMENDED]` for this repository's
judgement (reversible by a decision owner), `[OPEN]` for what nobody has decided.
They are defined once, in
[docs/README.md §Labels](../README.md#labels-used-throughout).

The ordering rule is the one that governs the whole repository: a step may start
only when everything it depends on is *settled*, not merely *started*. Building on
an unsettled decision produces work that is thrown away, and the throwaway cost is
larger here than usual, because the thing being built — a value representation, a
heap layout — is the foundation everything else is laid on.

## 2. Where the project actually is

`[CONFIRMED]` and working: an `i64`-only stack machine with a 12-byte container, a
verifier, a checked-arithmetic interpreter, a generation-checked handle table, a
nine-function C ABI, and four independent consumers — Rust, C, C++ and C#, plus
the `moonln` CLI. It is exercised by 176 C checks, 10 C++ checks, 138 C# checks and
the Rust suite; [implementation status](../00-audit/implementation-status.md) is
the single source of truth for every one of those counts. No document in this
repository claims a capability the build does not demonstrate.

**The ceiling:** every remaining Phase 2 deliverable needs a *value model* the
current one does not have. There is one type — `i64` — no heap, no objects, no
references. So:

| Deliverable | Blocked by |
| --- | --- |
| 2.1 heap and collector | `O-03` (representation), `O-04` (collector), ADR-0003 |
| 2.2 MoIR v1 with type descriptors | `O-03`: the encoding of a reference depends on it |
| 2.3 loader and container | ADR-0005, and nothing else — **not** blocked on the heap |
| 2.4 register machine with safepoints | `O-03`, `O-04`: a safepoint needs roots it can see |
| 2.5 host engine trait | 2.1–2.4 |
| 2.8 capability model | ADR-0006, and a call boundary that passes more than `i64` |
| 2.10 module format specification and fixtures | ADR-0005 — it is the document that records it |

Two of those — 2.3 and 2.10 — are blocked only by an *unwritten document*, not by
a technical unknown. That asymmetry is the most useful fact on this page: it means
one lane can move while the other waits for the owner.

## 3. The critical path

One serialised spine, one lane that can move in parallel, and one join:

```
spine  (blocked on owner):   ADR-0003 ─► O-03, O-04 ─► 2.1 heap + GC ─► 2.2 MoIR v1 ─► 2.4 VM ─► 2.5 host
lane A (blocked on a doc):   ADR-0005 ─► 2.3 loader ─► 2.10 fixtures
join:                        2.1 + 2.3 ─► 2.8 capability model
```

* **The spine is blocked on owner decisions, not on engineering.** ADR-0003 is the
  one that matters: `O-03` and `O-04` cannot be answered by an agent, and
  everything below them is speculative until they are. ADR-0002 governs the same
  spine from the other end: it decides that the register machine, not a JIT, is
  what replaces the stack interpreter.
* **Lane A is blocked on a document an agent can draft** — with fixtures — which
  the owner can approve in one reading. That is why it is the recommended first
  *engineering* move.
* **ADR-0004 is already load-bearing** while still `Proposed`: nine functions and
  four consumers depend on it. An accepted ADR that turns out to be wrong is a
  revision; a proposed ADR that turns out to be wrong is a rewrite of four
  bindings. `[RECOMMENDED]` accept ADR-0004 first, whatever else is decided.

## 4. The route, in five steps

Each step names what settles it, what it unlocks, what it costs, and what would
falsify the ordering. Effort is a class (S = days, M = weeks, L = months), not a
date: the roadmap's rule 5 forbids dates before the Phase 1 measurements exist.

### Step 1 — Settle the decisions that are already implemented (S, owner time only)

| ADR | Why it is first |
| --- | --- |
| ADR-0004 | Nine functions and four bindings already depend on it. Accepting changes nothing; refusing changes everything |
| ADR-0014 | Codes 0–12 are frozen in the header and used by every consumer |
| ADR-0015 | It constrains how bindings are written, and they are already written that way |
| ADR-0001 | Rust, C and C# are already in the roles it describes, and `archcheck` enforces the boundary |

`[CONFIRMED]` these are the owner's calls. An agent presents the evidence — the
[ADR index §6](../03-decisions/ADR-index.md#6-what-the-decision-owner-must-decide)
is that review sheet — and cannot make the call.

**Unlocks:** nothing directly, and that is the point. It converts four accidental
facts into four commitments, and removes the scenario where a binding is rewritten
because a `Proposed` decision was declined after four consumers existed.

**Falsified if** the owner declines one. Then the corresponding lane stops and
this page is revised, in that order.

### Step 2 — Close the evidence gaps for `O-03` and `O-04` (S)

`[OPEN]` Two gaps remain before ADR-0003 can be accepted honestly:

| Gap | Why it matters | What closes it |
| --- | --- | --- |
| No ARM64 or macOS measurement for the pointer-width assumption | NaN-boxing and pointer tagging both assume 48 usable address bits; Apple Silicon's pointer-authentication regime is where that assumption is weakest | Run spike S1 on `aarch64` and macOS; record the result in S1 |
| No short-lived-object workload for the collector | S4 measured pause time on a long-lived set — the case mark-sweep is *good* at. The case it is bad at, allocation-heavy churn, was not measured | Add a churn workload to S4 and measure both candidates |

`[RECOMMENDED]` do the ARM64 check first. It is cheap (a cross-target check plus
one S1 run), it can invalidate a representation choice before any heap code
exists, and unlike the churn workload it needs no new harness.

### Step 3 — Draft ADR-0005 and build the loader lane (M, parallel to step 4)

`[RECOMMENDED]` this is the first engineering work, because it is the only Phase 2
deliverable that does not depend on the value model.

| Work | Depends on | Gate |
| --- | --- | --- |
| ADR-0005: container format, manifest, versioning, integrity | Nothing but the MoIR v0 specification | Reviewed and accepted |
| `moonln-loader`: parse, validate, link pre-resolved input | ADR-0005 | Rejects every malformed container with a located error |
| Fixtures: one container per failure mode | The loader | Corpus extended; every rejection reachable |

The risk to manage is over-design: a container that anticipates hot reload,
capabilities and AOT will encode decisions that do not exist yet.
`[RECOMMENDED]` specify the container for what the loader must do now — one
module, no dependencies, no signatures — and record the deferred fields as
deferred, so a later ADR extends rather than replaces it.

### Step 4 — The value model, the heap and the register machine (L, the spine)

Sequenced by dependency, not by preference:

1. **Value representation** (`O-03` decided) — how `i64`, `f64`, reference, null
   and unit fit in one word or two, and what that means at the ABI.
2. **Heap and collector** (`O-04` decided) — allocation, roots, safepoints, and a
   stress harness with heap limits and forced collection.
3. **MoIR v1** — type descriptors, the reference-bearing opcodes, and the
   encode/decode/verify triple extended to match.
4. **Register machine** — replaces the stack interpreter; keeps the verifier and
   the trap model unchanged.

`[RECOMMENDED]` keep the stack interpreter until the register machine passes the
same corpus. It is the only oracle the new engine has, and deleting it in the
change that introduces its replacement removes the ability to find out which of
the two is wrong.

**Falsified if** the churn workload shows a moving collector is needed. Then the
collector work changes and the handle table's pinning story is re-opened — which
is precisely why that measurement belongs in step 2 and not here.

### Step 5 — Luna Script and .NetMoon, in that order (L, external dependency)

`[CONFIRMED]` Luna Script is the first-class language, other languages come
through .NetMoon, and a Luna Script application must not require .NET. Nothing in
this route changes that ordering.

The runtime's obligation to Luna Script is narrow and can be prepared before the
language exists:

| Obligation | Status | Needs |
| --- | --- | --- |
| A target the compiler can emit | MoIR v1 (step 4) | Step 4 |
| An intrinsic catalogue with agreed semantics | ADR-0007 planned | Joint runtime and language review |
| Diagnostics a compiler can map back to source | Implemented: `ir_offset` plus failure class | A debug-info format (ADR-0010 territory) |
| A derivative-compatible extension mechanism | Not started | `O-14`, `O-12`, `O-13` |

`[RECOMMENDED]` do not start .NetMoon services (Phase 6) before `O-10` is
answered. The binding that exists is a P/Invoke wrapper, which is the right shape
under every answer to `O-10`; anything beyond it — hosting, adapters, marshalling
of object graphs — presumes one of the three directions.

## 5. What not to do now

| Tempting | Why not | Revisit when |
| --- | --- | --- |
| AOT backend (Cranelift) | Codegen against a value representation that step 4 will change is throwaway work; S3 measured Cranelift's *capability*, not a stable target | Step 4's value model is fixed and the corpus passes on it |
| JIT | Deferred by ADR-0002, and its trigger is a measured interpreter shortfall on a real workload — which needs step 4 | Phase 4 exit, with a workload |
| WebAssembly target | `O-06` is unanswered, and the answer changes threading, GC and capability assumptions | `O-06` decided |
| Hot reload | `O-09` unanswered; state migration and code invalidation are the expensive half | Phase 5 |
| A package registry | `O-07` unanswered; the container format is not even specified | ADR-0005 accepted |
| A binding generator | ADR-0015 refuses it: a generator hides the ABI's cost and ownership rules behind an abstraction that drifts | A second hand-written binding proves the pattern is worth automating |
| Rewriting the .NET tests onto xunit | Needs a NuGet dependency, which changes the binding's supply-chain story (`G-23`) | A decision to allow NuGet under `bindings/` |
| A second benchmark path inside the CLI | `benches/harness` is the answer; a second measurement path is a second answer | Never — a standing rule, not a temporary state |

## 6. The two lanes

The spine is not the only work. Two lanes run beside it, and keeping them separate
is what stops "engineering maturity" from competing with "runtime capability" for
the same attention:

| Lane | Owns | Current items |
| --- | --- | --- |
| Decision and runtime | Steps 1–5 | The six Proposed ADRs; the `O-03`/`O-04` evidence; ADR-0005; the value model |
| Engineering maturity | Reliability, tooling, reproducibility, documentation consistency | The open gaps in the [register](../08-maturity/engineering-gaps.md): `G-14` fuzzing (evidence collected, deliberately not committed), `G-20` duplicated counts, `G-21` no release policy, `G-22` no runtime tracing, `G-23` hand-written .NET harness, `G-24` loader and capability model (blocked on step 3) |

A maturity item may be done at any time; it must not displace a spine item, and it
must never introduce a decision. The test is the one this repository already
applies to itself: **does the change make a claim that no document and no test
supports?** If yes, it is not maturity work.

## 7. The next three things, concretely

1. **Owner review of ADR-0004, ADR-0014, ADR-0015, ADR-0001** — the four that are
   already implemented. No code changes; the review sheet is
   [ADR index §6](../03-decisions/ADR-index.md#6-what-the-decision-owner-must-decide).
2. **The ARM64 measurement for S1** — the cheapest way to falsify a value
   representation before anyone builds one.
3. **ADR-0005, the container format, and the loader behind it** — the only Phase 2
   deliverable that is not waiting on a decision nobody has made.

Everything else in this repository can wait, and most of it should.

## 8. How this route is revised

This page is a computation, so it is re-run when an input changes:

| Input changed | Re-run because |
| --- | --- |
| An ADR is accepted or rejected | The spine's first link changes |
| A spike contradicts its conclusion | A step's premise is gone |
| A new consumer needs something the slice cannot express | The ceiling moved; re-check §2 |
| A phase exit criterion is met | The next phase's prerequisites become the route |

It is deliberately not revised when work merely *starts*. A step in progress
changes nothing about the ordering; a step that is settled changes all of it.

The one input that has changed since this page was written is the alignment brief
(`C-26`–`C-31`). It was re-run against it: the ordering below still holds, with one
change — the MoIR v1 specification moves ahead of the loader lane, because the
Luna Script compiler's first dependency is a stable IR target. The re-run is
[alignment audit §13](../00-audit/architectural-alignment-audit.md#13-migration-and-implementation-priorities).
