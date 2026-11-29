# ADR-0002 — Execution Model Strategy

| Field | Value |
| --- | --- |
| Status | **Proposed** — conditional on Phase 1 spikes S1–S5 |
| Date | 2026-11-29 |
| Decision owners | Runtime lead |
| Supersedes | — |
| Related | `C-16`, `C-17`, [execution-model-comparison.md](execution-model-comparison.md), [ADR-0001](ADR-0001-runtime-language-stack.md) |

## 1. Context

Four workloads with different dominant needs (application startup, game
throughput and determinism, numerical peak performance, browser sandboxing) must
share one runtime. The comparison in
[execution-model-comparison.md](execution-model-comparison.md) scores eight
models against weighted criteria; the hybrid model scores highest (460/500), with
LLVM AOT close behind (455/500).

## 2. Decision

Adopt a **staged hybrid execution model**:

| Stage | Engine | Status |
| --- | --- | --- |
| v0.1 (Phase 2) | **Bytecode interpreter** (register-based), production quality | Committed |
| Production (Phase 4) | **AOT compiler, Cranelift backend** | Committed |
| Optional (later) | AOT via LLVM for peak-performance builds | Proposed, conditional on Luna Script Core requirements |
| Deferred (Phase 7) | **Tiered JIT with deoptimisation** | Not committed; gated by triggers |

Supporting decisions:

1. **One engine trait** in `moonln-host` from the first commit, so engines are
   substitutable and differentially testable.
2. **The interpreter is the semantic reference.** AOT must match it exactly,
   including trap behaviour, and the differential suite is the arbiter.
3. **No tree-walking interpreter** in the product, at any stage.
4. **No transpilation to C/Rust.**
5. **WebAssembly is a target, not a runtime.** `O-06` decides whether it is on
   the critical path.

## 3. Rationale

* **Startup and footprint** (MoonApp, editors, tests, server tenants) are
  satisfied by both the interpreter and AOT, and by neither JIT-first model.
* **Throughput** (PlayGame, Core) requires native code; AOT delivers it without
  warm-up and with deterministic code layout.
* **Reach** (browser, sandboxed hosts) requires an engine that needs no code
  generation at run time; only the interpreter provides that.
* **Validation**: two independent engines make differential testing possible,
  which is the strongest available defence against miscompilation and GC bugs.
* **Complexity sequencing**: interpreter → AOT → (maybe) JIT front-loads the
  work that every target needs and defers the work that only some targets need.
* **Reversibility**: if the interpreter proves too slow for a workload, AOT
  already exists; if AOT proves too slow for a workload, the JIT decision is made
  with data, not hope.

## 4. Consequences

**Positive**

* Every tier-1 and tier-2 target has a working engine from Phase 2.
* Startup and determinism are design defaults rather than optimisations.
* The complexity of JIT is not paid until justified.

**Negative**

* Two engines to maintain forever; divergence risk, mitigated by the
  differential suite.
* The interpreter must be fast enough to be a credible fallback, which is real
  engineering (superinstructions, inline caches), not a stub.
* AOT compile time becomes a developer-experience concern (Moon Tool build
  loops) and needs caching.

**Neutral**

* The engine trait adds one indirection at entry points only; it must not appear
  in inner loops.

## 5. Triggers that would reopen this ADR

Any one of:

1. Measured steady-state gap ≥ 2× between AOT output and achievable specialised
   code on a real workload.
2. A product requirement for run-time specialisation that AOT cannot express.
3. Hot reload requiring dynamic code patching, which lowers the marginal cost of
   a JIT.

Absent these, JIT work is out of scope regardless of its appeal.

## 6. Validation

Spikes S1–S5 (and S6 only if a trigger is met) are defined in
[execution-model-comparison.md §6](execution-model-comparison.md). This ADR moves
to **Accepted** only when their results are attached and the project owner signs
off. Until then, code may be written against it, but the decision is not final.

## 7. Rejected alternatives

| Alternative | Reason |
| --- | --- |
| JIT-first | Startup, footprint, determinism and platform restrictions; complexity before validation. |
| AOT-only | No engine for browser/sandbox/REPL; no differential oracle. |
| Interpreter-only | Fails PlayGame and Luna Script Core performance goals. |
| Transpile to C/Rust | Toolchain dependency, poor debug info, hostile to precise GC. |
| Embed an existing VM | Cedes semantics and native integration (`C-05`); not a MoonLn runtime. |

## Phase 1 validation

Status unchanged: **Proposed**. Phase 1 produced the measurements this decision
asked for, and they support the interpreter-first order without closing the
decision.

| Claim in this ADR | Measurement | Verdict |
| --- | --- | --- |
| The interpreter is a correct baseline but far slower than native | [S2](../06-spikes/S2-interpreter-throughput.md): 29–42× slower than `cc -O2` on three arithmetic kernels | Supported |
| Dispatch strategy is worth choosing deliberately | [S2](../06-spikes/S2-interpreter-throughput.md): `match` is 1.8–2.5× faster than a function-pointer table | Supported, and it changes the implementation |
| AOT is the throughput path, not a first release requirement | [S3](../06-spikes/S3-cranelift.md): Cranelift compiles in under 300 µs, code 2× off C on a vectorizable loop | Supported, with the caveat that a larger function must be measured before ADR-0008 |

What is still missing before acceptance: a representative workload (calls,
objects, allocation) rather than pure arithmetic, and the project owner's
approval.
