# Execution Model Comparison

| Field | Value |
| --- | --- |
| Status | Analysis and recommendation. The decision it feeds is [ADR-0002](ADR-0002-execution-model.md), currently **Proposed** |
| Requirement | `C-16`, `C-17` — compare realistic alternatives before committing |
| Related | [Architecture spec §6–§7](../01-architecture/architecture-specification.md), [ADR-0003](ADR-0003-memory-management.md) |

## 1. What is actually being decided

Not "which engine is fastest". Four questions, in order of consequence:

1. **What ships in v0.1?** A runtime with no engine cannot be tested; an engine
   choice determines the entire Phase 2 code shape.
2. **What is the production path** for Moon PlayGame, MoonApp and Luna Script
   Core — interpreted or native?
3. **When is code compiled?** Build time, load time, or while running?
4. **What complexity budget** does the team accept, given that interpreter, AOT
   and JIT are three separate engineering efforts that must agree semantically?

The answers must serve four different workloads:

| Workload | Dominant need |
| --- | --- |
| MoonApp applications | Fast startup, modest footprint, predictable latency |
| Moon PlayGame | Sustained throughput, deterministic stepping, hot reload |
| Luna Script Core | Peak numerical performance |
| Luna Script Web | Small artifacts, sandboxing, browser compatibility |

No single engine optimises all four. That asymmetry is the core finding.

## 2. Criteria and weights

Weights encode the project's priorities (`C-22`), not a universal truth. They are
open to challenge; the *comparison* is the deliverable.

| # | Criterion | Weight | Why this weight |
| --- | --- | --- | --- |
| 1 | Startup latency | 15 | Applications and editors start constantly; a 300 ms warm-up is a product defect. |
| 2 | Steady-state throughput | 25 | Games and compute workloads spend most time here. |
| 3 | Peak performance | 15 | Luna Script Core is an explicit product goal. |
| 4 | Memory footprint | 10 | Embedding in apps and browsers; multiple Contexts per process. |
| 5 | Platform reach | 10 | Five tier-1 targets plus wasm (`C-22`). |
| 6 | Determinism and predictability | 10 | PlayGame replay, debugging, reproducible builds (`A-03`). |
| 7 | Implementation complexity (inverse) | 10 | A small team must maintain this for years (`A-07`). |
| 8 | Debuggability and tooling | 5 | Important, but built on top of the engine either way. |

Scale: 1 = poor, 5 = excellent. Complexity is scored as *simplicity* (5 = simple).

## 3. Options considered

| ID | Model | What it means concretely |
| --- | --- | --- |
| A | **Tree-walking interpreter** | Execute the AST directly; no bytecode. |
| B | **Bytecode interpreter** | Compile to a compact instruction stream; a dispatch loop executes it. Register-based assumed. |
| C | **Baseline JIT** | Fast, non-optimising code generation at run time (copy-and-patch / template JIT). |
| D | **Optimising JIT** | Tiered compilation: profile, recompile hot code with an optimiser, deoptimise on speculation failure. |
| E | **AOT via LLVM** | Compile to native code at build time with a mature optimiser. |
| F | **AOT via Cranelift** | Compile to native code at build time with a fast, Rust-native backend. |
| G | **Hybrid: interpreter baseline + AOT + optional JIT** | Interpreter always available; AOT for production; JIT as a later tier where measured. |
| H | **Transpile to C/Rust and compile** | Emit C or Rust source, invoke the system compiler. |

## 4. Scored comparison

| Criterion (weight) | A tree | B bytecode | C baseline JIT | D opt. JIT | E LLVM AOT | F Cranelift AOT | G hybrid | H transpile |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Startup (15) | 5 | 5 | 2 | 2 | 5 | 5 | 5 | 4 |
| Throughput (25) | 1 | 2 | 3 | 5 | 5 | 4 | 5 | 5 |
| Peak perf (15) | 1 | 2 | 3 | 5 | 5 | 4 | 5 | 5 |
| Footprint (10) | 4 | 4 | 3 | 2 | 4 | 4 | 4 | 4 |
| Platform reach (10) | 5 | 5 | 3 | 3 | 4 | 4 | 5 | 3 |
| Determinism (10) | 5 | 4 | 3 | 3 | 5 | 5 | 5 | 4 |
| Simplicity (10) | 5 | 4 | 2 | 1 | 3 | 4 | 2 | 2 |
| Debuggability (5) | 5 | 4 | 3 | 3 | 4 | 4 | 5 | 2 |
| **Weighted total /500** | **330** | **345** | **275** | **335** | **455** | **425** | **460** | **400** |
| **Share** | 66% | 69% | 55% | 67% | 91% | 85% | 92% | 80% |

Reading the table:

* **A (tree-walking)** is easy to build and useless for games. It is rejected as
  a production engine. It could be a throwaway experiment, but experiments must
  not ship (`C-23`).
* **B (bytecode interpreter)** is the cheapest credible baseline and the only
  engine that is trivially portable to every target, including browsers and
  constrained sandboxes. It is not enough on its own for PlayGame or Core.
* **C/D (JIT)** buy throughput at the cost of startup, memory, platform
  restrictions (W^X, iOS, some sandboxes) and a large complexity burden. D scores
  well on performance and poorly everywhere else.
* **E/F (AOT)** dominate on the criteria this project weights. LLVM gives the
  best peak code but a heavier build dependency and slower compile times;
  Cranelift compiles much faster, is written in Rust, integrates natively with
  the toolchain and can also target WebAssembly.
* **G (hybrid)** wins because it composes the two strengths: interpreter for
  startup/REPL/sandboxing, AOT for production. Its low simplicity score is the
  honest cost.
* **H (transpile to C/Rust)** reaches native performance with little runtime
  work, but depends on an external toolchain on every platform, produces poor
  debug information, makes incremental compilation and hot reload awkward, and
  ties the build to whichever C compiler the user has. It also makes stack maps
  and precise GC very hard to guarantee. Rejected as a primary path.

The margin between G and E is small (460 vs 455): the deciding argument is not
the score but **coverage** — an AOT-only runtime cannot execute a module on a
platform where ahead-of-time compilation is unavailable (browser sandbox, quick
REPL, untrusted dynamic plugin), and cannot be validated differentially.

## 5. Design implications of the chosen direction

### 5.1 Interpreter (baseline, Phase 2)

| Decision | Choice | Reason |
| --- | --- | --- |
| Instruction format | Register-based, fixed-width 32-bit opcodes with immediates | Fewer dispatches than a stack VM; maps cleanly to AOT; well-understood (Lua, Dalvik). |
| Dispatch | Computed dispatch where the compiler allows it, otherwise a `match` loop | Portability first; measure both. |
| Superinstructions | Selected at load time from a small, fixed set | Cheap 20–40% on real code without a JIT. |
| Inline caches | Monomorphic caches for capability calls and dynamic dispatch only | Keeps the baseline simple; polymorphism is rare in application code. |
| Safepoints | At calls, back-edges and explicit yields | Matches the GC contract. |

The interpreter is not a prototype: it is the reference semantics, the
differential-test oracle, and the engine for constrained targets. It must be
production quality, which is why "interpreter, then rewrite it later" is not a
plan.

### 5.2 AOT (production path, Phase 4)

| Decision | Choice | Reason |
| --- | --- | --- |
| First backend | Cranelift | Fast compile, Rust-native, no C++ build dependency, wasm output, acceptable code quality. |
| Second backend (optional) | LLVM | Peak performance for Luna Script Core, once the IR and runtime are stable. |
| Compilation unit | Module, with whole-program link-time optimisation as an option | Independent builds and caching; LTO for release builds. |
| Caching | Key = (MoIR hash, target triple, flags, runtime ABI hash) | Reproducible, shareable build artifacts. |
| Debug info | DWARF on tier-1 native targets; source maps for wasm | Tooling requirement. |
| Determinism | No time- or address-dependent optimisation; stable code layout for release builds | `A-03`. |

Two backends are a maintenance cost. Cranelift first is a deliberate trade: get
the whole pipeline correct on one backend before adding a second.

### 5.3 JIT (deferred, Phase 7, conditional)

Not in v0.1. The triggers that would justify it:

1. Measured steady-state gap of **≥ 2×** between AOT code and the best achievable
   specialised code on a real PlayGame/Core workload.
2. A product requirement that cannot be met without run-time specialisation
   (e.g. profile-guided devirtualisation in a hot loop).
3. Hot reload maturing to the point where dynamic code patching exists anyway,
   making the marginal cost of a JIT lower.

If enabled, the shape is **tiered with deoptimisation**, built on the AOT
backend, never a separate optimiser.

## 6. Validation plan (Phase 1 spikes)

Each spike is a small, disposable experiment with a pass criterion. The ADR stays
*Proposed* until these report.

| Spike | Hypothesis | Method | Pass criterion |
| --- | --- | --- | --- |
| S1 — Value representation | One representation is clearly best for this workload mix | Implement 3 candidates (NaN-boxed 64-bit, 16-byte tagged struct, tagged pointer) and run the same microbenchmarks | A candidate within 10% of the best on all three suites, with simpler FFI |
| S2 — Interpreter throughput | A register VM lands in the 5–15× native band | Implement ~40 opcodes and 5 benchmark kernels by hand | ≤ 15× slower than C on integer/pointer kernels; ≤ 25× on allocation-heavy |
| S3 — Cranelift AOT quality | Cranelift is within 1.5× of C | Compile the same kernels through a minimal MoIR subset | ≤ 1.5× C runtime; compile time ≤ 5 ms per 100 IR instructions |
| S4 — GC | A non-moving collector meets the pause target | Prototype mark-sweep + nursery over the S2 heap | p99 pause < 5 ms at 256 MB live; ≤ 2× throughput cost vs no GC |
| S5 — Startup/embedding | Empty Context creation is cheap | Build the minimal host + ABI path | < 2 ms empty Context; < 20 ms to load a 1 MB module |
| S6 — JIT break-even (conditional) | A copy-and-patch baseline JIT pays for its complexity | Measure warm-up and steady state on S2 kernels | Only run if a JIT trigger is met |

Spikes live on branches or in `spikes/` and are deleted or promoted; they never
become the product by accident.

## 7. Rejected alternatives and why

| Rejected | Reason |
| --- | --- |
| Tree-walking as the production engine | 10–100× slower than bytecode; no path to AOT parity. |
| JIT-first | Violates startup, footprint, determinism and platform constraints; complexity front-loaded before product validation. |
| AOT-only | Cannot run where compilation is impossible or undesirable; no differential oracle; poor REPL/tooling story. |
| Transpile to C/Rust | External toolchain dependency per platform, poor debug info, hostile to precise GC and incremental builds. |
| Embed an existing VM (Lua, Wasmtime, Mono, V8) | Would make MoonLn a shell around someone else's semantics, block Luna Script's native integration (`C-05`), and put the ecosystem's foundation outside its control. Wasm is still a *target*, not the runtime. |

The last row deserves emphasis: the project's requirement is a runtime that Luna
Script integrates with natively. Borrowing a VM would satisfy "it executes code"
and fail everything else.

## 8. Consequences for the architecture

* The **engine trait** in `moonln-host` is mandatory from Phase 2, even with one
  engine, so a second engine cannot force a refactor of the host API.
* The **interpreter and AOT must share** the verifier, the intrinsic catalogue,
  the object model and the GC interface. Any divergence is a bug, caught by the
  differential suite.
* **Feature flags**: `aot` (on by default for release builds), `jit` (off,
  reserved), `wasm-target` (off until `O-06`).
* **Benchmarks are part of the definition of done** for every engine phase; a
  phase without numbers does not close.
