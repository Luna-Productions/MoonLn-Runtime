# ADR-0003 — Memory Management Strategy

| Field | Value |
| --- | --- |
| Status | **Proposed** — value representation conditional on spike S1, collector conditional on S4 |
| Date | 2026-11-29 |
| Decision owners | Runtime lead |
| Related | `C-22`, `A-02`, [architecture spec §6–§7](../01-architecture/architecture-specification.md), [ADR-0004](ADR-0004-c-abi-boundary.md) |

## 1. Context

The runtime executes code that may come from third parties. Memory errors in the
collector are not "a bug in a library"; they are arbitrary code execution in the
host process. At the same time, a collector that pauses for 50 ms is unusable for
a game, and one that moves objects unpredictably makes FFI and AOT stack maps
much harder.

Four things must be decided together because they constrain each other:

1. **Value representation** — how a reference is distinguished from an immediate.
2. **Allocation strategy** — how fast allocation is, and whether objects move.
3. **Collection algorithm** — how memory is reclaimed and what the pause profile is.
4. **FFI and code-generation contract** — safepoints, stack maps, pinning.

## 2. Decision

### 2.1 Collection

Adopt a **precise, tracing, non-moving collector** for v0.1:

| Property | Choice |
| --- | --- |
| Reachability | Precise tracing from stack maps, globals, handles and engine roots |
| Object movement | **None** in v0.1. Mark-region (Immix-style) allocation and reclamation with optional evacuation explicitly deferred |
| Generations | Single generation in v0.1; a nursery is a later, measured optimisation |
| Marking | Incremental, to bound pause time; concurrent marking only if S4 shows it is needed |
| Allocation | Bump allocation inside regions, so the fast path is a pointer increment |
| Reclamation | Sweep at region granularity, then reuse |
| Finalisation | **Not** used for resource management. Resources are capability handles with explicit release and deterministic drop |
| Weak references | Supported explicitly |
| Determinism | Deterministic mode disables incremental/concurrent steps; collection happens only at declared safepoints |

### 2.2 Representation

`[OPEN O-03]` Two candidates remain; the decision belongs to spike S1:

| Candidate | Strength | Weakness |
| --- | --- | --- |
| NaN-boxed 64-bit word | 8-byte values, unboxed integers, fast copies | Full-range `f64` must be boxed (or the language must accept restricted doubles); pointer must fit the low 48 bits; macOS arm64 pointer authentication complicates raw pointer use |
| 16-byte tagged struct (tag + payload) | Trivial to reason about; full `f64`; no pointer tricks | 2× memory for arrays of values; more register pressure; slower copies |

A third option — tagged pointers with a separate boxed-double path — is a variant
of the first and inherits its constraints.

The decision must respect these invariants, which are not negotiable:

* A reference is distinguishable from an immediate without a memory access.
* Every value is safe to present to the collector at a safepoint.
* The representation never appears in the ABI; hosts see handles and accessors.

### 2.3 FFI and code-generation contract

| Requirement | Consequence |
| --- | --- |
| Stack maps at every safepoint | The Luna Script front-end must emit them (`A-02`); AOT must preserve them |
| Write barriers on reference stores | IR makes barriers explicit; AOT may elide only with proof |
| Handles, not pointers, across the ABI | Foreign code cannot hold a raw reference |
| Pinning for bulk access | `moonln_object_pin` for the duration of a foreign call |
| Generation-checked handle table | Stale handles are diagnostics, not crashes |

Non-moving v0.1 makes the pinning story simple (pinning is a no-op for address
stability, but still records the foreign root). If evacuation is added later,
pinning becomes load-bearing — which is why the handle design exists from day
one.

## 3. Rationale

* **Non-moving first** decouples GC work from FFI work, AOT stack maps and hot
  reload. A moving collector can be adopted later behind the handle table; the
  reverse (retrofitting handles after raw pointers escaped) is impossible.
* **Precise** is required for non-moving sweep anyway (to avoid leaks), and it is
  the only basis for a future compacting collector.
* **Incremental rather than concurrent** keeps the barrier cost low and the
  implementation testable in Phase 2; concurrency is an optimisation with a high
  bug cost.
* **No finalisers** avoids the worst class of shutdown bugs and makes
  deterministic destruction possible, which matters for files, sockets and .NET
  handles.
* **Mark-region** gives bump-pointer allocation without requiring a copying
  collector, which is the combination this project needs.

## 4. Consequences

**Positive**

* FFI, AOT and debugging can be built without coordinating with a moving
  collector.
* Pause times can be bounded incrementally.
* Object identity is stable, which simplifies hashing, identity comparison and
  host-held references.

**Negative**

* No compaction in v0.1 → fragmentation is possible in long-lived heaps with
  mixed object sizes; region-based sweeping mitigates but does not eliminate it.
* Without generations, short-lived allocation costs a full mark phase; the
  nursery is a known follow-up, not a surprise.
* Mark-region is more complex than a simple mark-sweep; the S4 spike must prove
  the complexity is justified. Fallback: plain mark-sweep with segregated free
  lists.

## 5. Rejected alternatives

| Alternative | Reason |
| --- | --- |
| Reference counting / ARC | Cycles require a cycle collector anyway; atomic refcount traffic hurts throughput; FFI ownership becomes error-prone. |
| Ownership/borrowing for guest code | That is a *language* decision for Luna Script, not a runtime mechanism; the runtime must serve a language whose rules it does not define. |
| Conservative stack scanning | Cannot move objects later, may retain garbage, and interacts badly with precise AOT code. |
| Manual memory management | Unacceptable for untrusted modules. |
| Per-Context arena with no collection | Works only for short-lived, bounded workloads; MoonApp and servers are long-lived. |
| Copying/semispace collector first | Moves objects from day one, forcing pinning, handle discipline and AOT relocation support before they are needed. |

## 6. Validation

Spike S4 (see [execution-model-comparison §6](execution-model-comparison.md))
must demonstrate: p99 pause < 5 ms at 256 MB live heap, ≤ 2× throughput cost
versus no collection, correct behaviour under allocation stress and deep
recursion, and no leaks with weak references and pinned objects. Spike S1 decides
the representation. This ADR moves to **Accepted** only with both results
attached.

## 7. Interaction with other decisions

* **ADR-0002** requires the interpreter and AOT to produce identical
  reachability; this ADR defines what "reachable" means.
* **ADR-0004** depends on handles; this ADR is why handles exist.
* **Hot reload** (`O-09`) depends on stable object identity, which this ADR
  provides in v0.1 and which a future moving collector must preserve through the
  handle table.

## Phase 1 validation

Status unchanged: **Proposed**. The two spikes that this ADR depends on have run;
both narrow the decision without closing it.

| Claim in this ADR | Measurement | Verdict |
| --- | --- | --- |
| A 64-bit NaN-boxed value is the right representation | [S1](../06-spikes/S1-value-representation.md): 8 bytes versus 16, same decode cost, and a 13× slower bulk copy for the 16-byte form | Supported for values; object headers are a separate question |
| A non-moving collector is the right first choice | [S4](../06-spikes/S4-garbage-collection.md): pauses within 15% of compaction, allocation 18% slower, no object motion | Supported for v0.1 |
| Moving collection would invalidate handles and pointers | [S4](../06-spikes/S4-garbage-collection.md): compaction rewrites every surviving link and every root | Supported |

Two conditions entered the ADR as a result: the NaN encoder must canonicalize
NaN patterns, and the collector must be able to return spans to the operating
system. What is still missing: a workload with short-lived objects, and owner
approval.
