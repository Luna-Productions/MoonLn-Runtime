# Phased Development Roadmap

| Field | Value |
| --- | --- |
| Status | Proposal for review |
| Principle | Every phase ends in something demonstrable and testable. No phase ends in "scaffolding". |
| Related | [requirements-and-risks.md](../00-audit/requirements-and-risks.md), [ADR index](../03-decisions/ADR-index.md) |

## 1. Rules of the roadmap

1. **Decision-gated.** A phase starts only when the decisions it depends on are
   recorded (ADR accepted) and the previous phase's exit criteria are met.
2. **Vertical slices.** Each phase produces something that runs end to end, not a
   layer of untested plumbing.
3. **No placeholders.** A crate, symbol or file exists because a phase needs it
   and tests it (`C-23`).
4. **Numbers before claims.** Engine phases do not close without benchmark
   results; compatibility phases do not close without conformance results.
5. **No dates in this document.** Estimates require the Phase 1 measurements.
   Sizes are relative (S/M/L/XL) and are placeholders for scheduling, not
   commitments.

## 2. Phase overview

| Phase | Theme | Size | Depends on | Gate decision |
| --- | --- | --- | --- | --- |
| 0 | Audit and architectural baseline | S | — | **Complete** |
| 1 | Decision spikes, toolchain, CI, ABI skeleton | M | Phase 0 | ADR-0001…0004, `O-01`, `O-03`, `O-04`, `O-06`, `O-11` |
| 2 | Minimal executable runtime | L | Phase 1 | `O-05` (partially), module format, capability model |
| 3 | Luna Script end to end | L | Phase 2 + front-end | `O-08` |
| 4 | Ahead-of-time compilation | XL | Phase 3 | `O-08` (codegen), ADR-0008 |
| 5 | Runtime services, determinism, hot reload | L | Phase 4 | `O-09`, ADR-0009, ADR-0011 |
| 6 | .NetMoon | L | Phase 4 | `O-10`, ADR-0012 |
| 7 | JIT (conditional) | XL | Phase 4 + triggers | ADR-0002 reopened |
| 8 | Ecosystem enablement | M per framework | Phases 2–6 | per framework |

---

## Phase 0 — Audit and architectural baseline

**Status: complete.**

| Deliverable | Location |
| --- | --- |
| Repository audit | [00-audit/repository-audit.md](../00-audit/repository-audit.md) |
| Requirements, assumptions, risks, open decisions | [00-audit/requirements-and-risks.md](../00-audit/requirements-and-risks.md) |
| Architecture specification | [01-architecture/architecture-specification.md](../01-architecture/architecture-specification.md) |
| Component boundaries | [01-architecture/component-boundaries.md](../01-architecture/component-boundaries.md) |
| Dependency and integration model | [01-architecture/dependency-model.md](../01-architecture/dependency-model.md) |
| Repository structure | [01-architecture/repository-structure.md](../01-architecture/repository-structure.md) |
| Interoperability design | [02-interop/interoperability-design.md](../02-interop/interoperability-design.md) |
| Luna Script integration strategy | [02-interop/luna-script-integration.md](../02-interop/luna-script-integration.md) |
| Derivative language architecture | [02-interop/derivative-language-architecture.md](../02-interop/derivative-language-architecture.md) |
| Execution model comparison | [03-decisions/execution-model-comparison.md](../03-decisions/execution-model-comparison.md) |
| ADR-0001…0004 | [03-decisions/](../03-decisions/ADR-index.md) |
| Visual identity system | [05-brand/identity.md](../05-brand/identity.md), [assets/brand/](../../assets/brand/) |
| Error, trap and diagnostic model | [02-interop/error-model.md](../02-interop/error-model.md) |
| ADR-0014 (errors and diagnostics) | [03-decisions/ADR-0014](../03-decisions/ADR-0014-errors-and-diagnostics.md) |
| C ABI contract: types, status codes, version negotiation | [`ffi/include/moonln.h`](../../ffi/include/moonln.h), layout test in [`ffi/tests/abi_smoke.c`](../../ffi/tests/abi_smoke.c) |
| Repository policies | [`SECURITY.md`](../../SECURITY.md), [`CONTRIBUTING.md`](../../CONTRIBUTING.md) |
| Documentation integrity check | [tools/doccheck](../../tools/doccheck/) (Rust) |
| CI for documentation and the C header | [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) |

**Exit criteria met:** the repository's actual state is recorded without
invention; proposals are labelled as proposals; every brief deliverable has a
document.

**Not done, deliberately:** no runtime code. `C-25` forbids it before the
decisions are evaluated.

---

## Phase 1 — Decisions, toolchain, CI, ABI skeleton

**Goal:** replace assumptions with measurements and make the repository capable
of building and testing Rust, C and (separately) C#.

### Deliverables

| # | Deliverable | Notes |
| --- | --- | --- |
| 1.1 | `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml` | Fixes the toolchain gap (`R-10`) and pins the supply-chain policy |
| 1.2 | Workspace `Cargo.toml` with `moonln-abi-types` only | Real POD types + layout tests; nothing else |
| 1.3 | `tests/architecture/` dependency checks | **Implemented as `tools/archcheck`**, not as a test directory: the checks must read manifests and run `nm` on the built library, which an integration test cannot do without becoming a build script. Same rules, executable the same way. Written before there was anything to violate. |
| 1.4 | CI: fmt, clippy, test, doc, architecture tests, `no-dotnet` job | The .NET-free path is proven from the first commit. Documentation and header checks already run; the Rust jobs join them with the workspace |
| 1.5 | Spike S1 — value representation | Produces `O-03` decision |
| 1.6 | Spike S2 — register VM dispatch throughput | Produces `O-01` evidence |
| 1.7 | Spike S3 — Cranelift codegen quality | Informs ADR-0008 |
| 1.8 | Spike S4 — non-moving GC pause/throughput | Produces `O-04` decision |
| 1.9 | Spike S5 — startup and ABI round-trip cost | Informs the performance budgets |
| 1.10 | Implement `moonln_abi_version` and `moonln_status_name` in `moonln-abi`, plus a C program that calls them | The header contract already exists and is compiled by CI; this deliverable proves the ABI toolchain works end to end, not just at compile time |
| 1.11 | Benchmark harness skeleton with a recorded baseline | So later phases have a comparison point |

### Exit criteria

* ADR-0001…0004 reviewed; each is either **Accepted** or explicitly revised.
* `O-01`, `O-03`, `O-04`, `O-06`, `O-11` closed with a recorded decision.
* CI is green on the workspace and on the .NET-free job.
* Spike reports exist with numbers and a recommendation.
* The ABI header compiles from C with no warnings at `-Wall -Wextra -Werror`.

### Risks addressed

`R-10` (toolchain), `R-15` (premature commitment), `R-12` (supply chain).

### Explicitly not in this phase

Interpreter implementation, module format, any Luna Script work, any .NET code.

### Status at the end of Phase 1

| # | Deliverable | State |
| --- | --- | --- |
| 1.1 | Toolchain and policy files | Done. `rust-toolchain.toml` pins 1.100.1; CI asserts that the pinned compiler is the one in use |
| 1.2 | Workspace with `moonln-abi-types` | Done, plus `moonln-abi` (deliverable 1.10) |
| 1.3 | Architecture checks | Done as `tools/archcheck`: layers, cycles, external dependencies, .NET optionality, `unsafe` policy, header/library symbols |
| 1.4 | CI | `.github/workflows/ci.yml` with ten jobs, including the .NET-free build and the .NET binding. Green on GitHub. The first run failed the dependency-policy job for three reasons no local check covered, which is why `scripts/check.sh` now runs cargo-deny too |
| 1.5–1.9 | Spikes S1–S5 | Done, with raw output committed under `spikes/results/` and a report per spike |
| 1.10 | `moonln_abi_version`, `moonln_status_name`, C program | Done, and extended: nine functions, `ffi/tests/abi_call.c` runs 176 checks against the built library, the C++ variant 10, and the .NET binding 138 |
| 1.11 | Benchmark harness skeleton | Done. `benches/harness` measures context create/destroy, module load and module run, records a baseline in `benches/baseline.txt` and gates a 10% regression |

### Exit criteria, assessed

| Criterion | State |
| --- | --- |
| ADR-0001…0004 reviewed, accepted or revised | **Open.** Phase 1 appended validation evidence to ADR-0002, ADR-0003 and ADR-0004; all remain Proposed |
| `O-01`, `O-03`, `O-04`, `O-06`, `O-11` closed | **Open.** Three have measurements, two have nothing. Closing them is the project owner's decision, not the agent's |
| CI green on the workspace and on the .NET-free job | **Done.** All ten jobs pass on GitHub, including the .NET-free build and the .NET binding |
| Spike reports with numbers and a recommendation | Done, five reports |
| ABI header compiles from C with no warnings | Done, and the C and C++ programs link and call it |

The phase is complete as engineering work and **incomplete as a gate**: the two
decision rows need the project owner. Three of the five criteria are met and
verified; the two that remain are decisions, not tasks.

---

## Phase 2 — Minimal executable runtime

**Goal:** a module authored by hand — no compiler — executes correctly, traps
correctly, and can be driven from Rust, C and the CLI.

### Deliverables

| # | Deliverable | Notes |
| --- | --- | --- |
| 2.1 | `moonln-core`: values, heap, GC per ADR-0003, handle table, Context lifecycle | With GC stress harness |
| 2.2 | `moonln-code`: MoIR in memory, binary encode/decode, verifier, type descriptors | Verifier is mandatory |
| 2.3 | `moonln-loader`: container parse, link, instantiate; manifest validation | Pre-resolved input only |
| 2.4 | `moonln-vm`: register interpreter with safepoints, traps, superinstructions | Production quality, not a stub |
| 2.5 | `moonln-host`: engine trait, Runtime/Context builders, call API | Composition root |
| 2.6 | `moonln-abi`: full C facade + `moonln.h` | With `catch_unwind` everywhere |
| 2.7 | `moonln-cli`: `run`, `verify`, `inspect` | CI tool |
| 2.8 | Capability model v0 with one provider (`time`) and one (`fs.read`) | Proves deny-by-default |
| 2.9 | `tests/abi` C conformance + symbol surface test | Every documented code reachable |
| 2.10 | Module format spec (ADR-0005) and fixtures | `tests/corpus/` |
| 2.11 | Benchmarks: startup, call, dispatch, GC | Compared to Phase 1 baseline |

### Progress

| # | State |
| --- | --- |
| 2.1 | Partly done. Context lifecycle and the handle table exist in `moonln-core`; values beyond `i64`, the heap and the collector do not, and are gated on `O-03`/`O-04` |
| 2.2 | Partly done. MoIR v0 encode/decode and the verifier exist in `moonln-core` ([MoIR v0](../02-interop/moir-v0.md)); type descriptors and the v1 instruction set do not |
| 2.3 | Not started |
| 2.4 | Partly done. A stack interpreter with traps and a step budget runs v0; safepoints and superinstructions belong to the register machine that replaces it |
| 2.5 | Not started. `moonln-core` is usable directly, but there is no engine trait or builder API |
| 2.6 | Partly done. Nine functions, all wrapped in `catch_unwind`, all documented with their error codes and thread-safety class |
| 2.7 | Done for `run`, `verify` and `inspect`, with stable exit codes and process-level tests. No `bench` subcommand: the harness is `benches/harness`, and a second measurement path would be a second answer |
| 2.8 | Not started |
| 2.9 | Partly done. `archcheck` compares header, library and the reviewed baseline (`ffi/abi-symbols.txt`); the C conformance program covers every code the slice can reach; a 26-file corpus exists in `crates/moonln-core/tests/corpus/` with the expected outcome per file |
| 2.10 | Not started (ADR-0005 reserved) |
| 2.11 | Partly done. Startup, load and dispatch are measured with a committed baseline; GC benchmarks wait for the collector |

Read this table as "what is left", not as a score: the phase is defined by its exit
criteria below, and three of the five are still open.

This page states the phases; it does not order the work inside them. The ordering,
including which deliverables are blocked on which decision and which lane can move
while the spine waits, is [the best route](best-route.md).

The *engineering* work that does not depend on a runtime decision — test depth,
tooling, reproducibility, documentation consistency — is tracked separately in
[maturity-roadmap.md](../08-maturity/maturity-roadmap.md), so that this table stays a
statement about runtime capability.

### Exit criteria

* A hand-written module computes something non-trivial and returns correct
  results from Rust, C and the CLI.
* Every trap type is triggered by a fixture and reported with a location.
* GC stress suite passes with heap limits and forced collection.
* `moonln.h` symbol surface matches the reviewed list; layout tests pass on all
  tier-1 targets.
* Startup and load times are within the budgets in
  [architecture spec §15](../01-architecture/architecture-specification.md), or
  the budgets are revised in an ADR.

### Risks addressed

`R-02` (ABI), `R-03` (GC/FFI), `R-13` (unsafe creep), `R-01` (fragmentation —
the first real alternative to "roll your own VM" now exists).

---

## Phase 3 — Luna Script end to end

**Goal:** real Luna Script programs run, are debuggable, and pass the language
conformance suite.

### Prerequisites

The Luna Script front-end emits MoIR. If it does not yet, this phase cannot start
in its intended form; the fallback is to extend the hand-written fixture corpus,
which is useful but not the goal.

### Deliverables

| # | Deliverable | Notes |
| --- | --- | --- |
| 3.1 | Intrinsic catalogue v1, published machine-readably, enforced by the verifier | Joint with the language project |
| 3.2 | Front-end integration: compile → verify → run, in one command | Probably driven by Moon Tool |
| 3.3 | Source maps and trap locations pointing at Luna source | Required for usability |
| 3.4 | `moonln-debug`: inspection protocol, breakpoints, stepping | ADR-0010 |
| 3.5 | Language conformance runner | Runs the language project's suite in CI |
| 3.6 | C++ RAII wrapper (`moonln.hpp`), if a consumer needs it | Optional |
| 3.7 | Error/trap mapping agreed with the language (values vs exceptions) | `O-05` resolution |
| 3.8 | Performance report: interpreter vs baseline | Feeds Phase 4 priorities |

### Exit criteria

* "Hello world" and a multi-module program compile and run through the real
  pipeline.
* Conformance suite green on the interpreter, or every failure triaged with an
  owner.
* A breakpoint in Luna source shows correct stack and locals.
* No Luna-specific knowledge exists in `moonln-core` or the verifier.

### Risks addressed

`R-14` (ownership ambiguity), `R-11` (doc drift as the IR evolves).

---

## Phase 4 — Ahead-of-time compilation

**Goal:** production builds are native, match the interpreter exactly, and meet
the performance targets.

### Deliverables

| # | Deliverable | Notes |
| --- | --- | --- |
| 4.1 | Cranelift backend: integer/float/control flow/calls/bounds checks | ADR-0008 |
| 4.2 | Stack maps and unwind tables emitted for precise GC | The hardest part of this phase |
| 4.3 | DWARF debug info | Debuggable native builds |
| 4.4 | Compilation cache keyed by (IR hash, target, flags, ABI hash) | Developer experience |
| 4.5 | Differential suite: interpreter vs AOT over the whole corpus, including traps and GC stress | Non-negotiable gate |
| 4.6 | WebAssembly output behind a feature flag | Feeds `O-06` |
| 4.7 | Cross-compilation for all tier-1 targets | CI matrix |
| 4.8 | Benchmark: AOT vs C on the kernel suite | Publishes real numbers |
| 4.9 | Optional LLVM backend evaluation (spike, not commitment) | Informs ADR-0008 |

### Exit criteria

* Differential suite green, including error paths and GC stress.
* AOT within the agreed factor of C on the kernel suite, or the target is revised
  in an ADR.
* Debug info produces usable stack traces and source lines.
* Incremental rebuild of a changed module does not recompile the world.

### Risks addressed

`R-06` (performance), `R-04` (codegen safety foundations).

---

## Phase 5 — Services, determinism, hot reload

**Goal:** the runtime is safe to expose to untrusted code and usable for games
that must replay deterministically and reload code.

### Deliverables

| # | Deliverable | Notes |
| --- | --- | --- |
| 5.1 | Capability providers: time, filesystem, network (opt-in), threads | Each with quotas and denial tests |
| 5.2 | Quota enforcement: heap, instructions, stack depth, wall clock | Fault-injection tests |
| 5.3 | Deterministic scheduler and deterministic GC mode | ADR-0009 |
| 5.4 | Replay validation: identical state across runs and across engines | PlayGame acceptance |
| 5.5 | Hot reload, level 1 (function replacement) | ADR-0011 |
| 5.6 | Tracing/metrics sinks, zero-cost when disabled | Observability |
| 5.7 | Process-isolation guidance and a reference supervisor | For multi-tenant hosting |
| 5.8 | Security review of the capability surface | External if possible |

### Exit criteria

* A module without the `fs.read` grant cannot read a file, and the failure is a
  catchable error.
* A module exceeding its instruction budget is stopped without harming the host.
* A recorded deterministic session replays identically.
* Function-level hot reload works in a running session without corrupting state.

### Risks addressed

`R-05` (partially), `R-09` (hot reload), `R-07` (determinism/wasm divergence).

---

## Phase 6 — .NetMoon

**Goal:** .NET interop works in both directions, and its absence remains
invisible to everyone who does not use it.

### Deliverables

| # | Deliverable | Notes |
| --- | --- | --- |
| 6.1 | `bindings/csharp`: SafeHandle wrappers, marshalling, error mapping | Over the C ABI only. **Sliced early in Phase 1**: the binding exists for the implemented functions (138 conformance checks) because it was the cheapest way to prove that a second language can consume the ABI and that .NET stays optional ([ADR-0015](../03-decisions/ADR-0015-language-bridge-scope.md)). The SafeHandle work stays here, in Phase 6, because it needs contexts. |
| 6.2 | Direction A: .NET hosts a Context | Depends on `O-10` |
| 6.3 | Direction B: guest calls .NET via `dotnet.host` | Lazy load through `hostfxr`/`nethost` |
| 6.4 | Managed object handle table and GC interaction | No raw managed pointers in Rust |
| 6.5 | Async bridging protocol (start/poll/complete or host loop) | No blocking of runtime threads |
| 6.6 | `no-dotnet` CI job extended to run the full suite *and* assert that a pure Luna program loads no .NET assembly | Proves `C-08` |
| 6.7 | Packaging decision (NuGet, NativeAOT compatibility) | ADR-0012 |

### Exit criteria

* A Luna Script program uses a .NET library through .NetMoon and the same program
  runs unchanged on a machine with no .NET when the capability is not requested.
* Managed exceptions surface as defined errors; no exception crosses the ABI.
* Leak checks pass across repeated load/unload cycles.

### Risks addressed

`R-05` (closed), `R-03` (GC interop).

---

## Phase 7 — JIT (conditional)

**Goal:** close a measured performance gap, if one exists.

**Entry gate:** one of the triggers in
[ADR-0002 §5](../03-decisions/ADR-0002-execution-model.md) is met, with data.

Scope if entered: tiered compilation with deoptimisation, built on the AOT
backend; W^X memory; verified IR only; on-stack replacement for long-running
loops; code cache with invalidation for hot reload.

Exit criteria: differential suite green with JIT enabled and disabled; no
security regression; the measured gap is closed; the complexity cost is
documented and accepted.

If the gate is not met, this phase does not happen — and that is a success, not a
gap.

---

## Phase 8 — Ecosystem enablement

**Goal:** Moon Tool, Moon PlayGame, MoonApp and .NetMoon consume MoonLn through
its published contracts, and no framework grows its own engine.

| Workstream | Deliverable | Owner |
| --- | --- | --- |
| Moon Tool | Build/run/debug integration over `moonln-cli` and `moonln-debug`; package resolution feeding a resolved set to the loader | Moon Tool |
| Moon PlayGame | Frame scheduler, deterministic mode, asset and input capabilities, hot reload workflow | PlayGame |
| MoonApp | Application lifecycle, window and UI capabilities, packaging | MoonApp |
| .NetMoon | Published binding, docs, migration guide | .NetMoon |
| Luna Script | Compiler releases pinned to MoIR versions; conformance reports published | Luna Script |

**Exit criteria:** each framework's CI runs against a released runtime; the
architecture test that forbids a second engine is enforced in each framework
repository; the migration guide exists for anything that previously embedded its
own execution loop.

### Risks addressed

`R-01` (fragmentation, finally closed), `R-08` (derivative fragmentation).

---

## Definition of done — runtime v0.1

v0.1 is the release at the end of Phase 4. It is done when:

1. A Luna Script program compiles to MoIR, verifies, and runs both interpreted
   and AOT-compiled, with identical observable behaviour.
2. The C ABI is documented, version-negotiated, and covered by C conformance
   tests and a symbol-surface test.
3. GC is precise, non-moving, stress-tested, and its pause budget is measured.
4. Capabilities are deny-by-default with at least time and filesystem providers.
5. The runtime builds and passes tests on Linux, macOS and Windows tier-1
   targets, and the .NET-free CI job is green.
6. Benchmarks are published with a regression gate.
7. Every architectural decision referenced in the code has an accepted ADR.
8. No placeholder code, no `todo!()` in shipped paths, no undocumented exported
   symbol.

## What could change this roadmap

| Event | Effect |
| --- | --- |
| `O-06` decides the browser target is critical | Wasm output moves from Phase 4.6 to Phase 3; scheduler work is pulled forward. |
| Luna Script front-end is delayed | Phase 3 slips; Phase 4 can partially proceed with the fixture corpus. |
| PlayGame requires hot reload earlier | Phase 5.5 moves before Phase 6. |
| JIT trigger met early | Phase 7 inserted after Phase 4; Phase 6 shifts. |
| Team smaller than assumed (`A-07`) | Cut Phase 4.9 (LLVM) and Phase 7 entirely; keep interpreter + Cranelift. |
| The alignment brief fixes Luna Script's target level (`C-29`) | The managed heap and rich objects become 1.0 requirements rather than later work, so Phase 2's value model and collector are scheduled, not optional. The re-computed ordering is [alignment audit §13](../00-audit/architectural-alignment-audit.md#13-migration-and-implementation-priorities). |
| A derivative needs a non-managed memory model (`C-30`, `O-16`) | MoIR v1 gains a second memory model before it is frozen ([ADR-0018](../03-decisions/ADR-0018-module-memory-models.md)); the memory conformance corpus doubles. |
| AppMoon starts before the runtime is stable | Nothing in the runtime changes: it consumes the ABI ([ADR-0019](../03-decisions/ADR-0019-appmoon-boundary.md)). |
