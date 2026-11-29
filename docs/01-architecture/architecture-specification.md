# MoonLn Architecture Specification

| Field | Value |
| --- | --- |
| Status | Draft for review — no decision in this document is accepted by a human yet |
| Version | 0.1 (architecture baseline) |
| Scope | The MoonLn runtime only |
| Labels | `[CONFIRMED]`, `[DERIVED]`, `[RECOMMENDED]`, `[OPEN]`, `[ASSUMPTION]` as defined in [requirements-and-risks.md](../00-audit/requirements-and-risks.md) |

---

## 1. Purpose

MoonLn is the execution foundation of the Moon ecosystem. It loads compiled
programs, manages their memory, schedules their work, mediates their access to
the outside world, and exposes one stable interface to every host that embeds
it — Rust, C, C# through .NetMoon, and the frameworks built on top (Moon Tool,
Moon PlayGame, MoonApp).

Two properties define the project more than any feature list:

1. **Singularity.** There is one runtime. Frameworks extend it; they do not
   replace it. `[CONFIRMED C-02]`
2. **Neutrality.** The runtime serves Luna Script first-class, but is not
   defined by Luna Script. `[CONFIRMED C-05, C-06]`

## 2. Scope

### 2.1 In scope

* Value and object representation, memory management, and garbage collection.
* Loading, verification and linking of compiled modules.
* Execution engines (interpreter, ahead-of-time compiler, optionally JIT).
* Runtime services behind a capability model (time, I/O, filesystem, network,
  threading, process).
* The stable C ABI and the native Rust host API.
* The .NetMoon bridge (as an optional, separately loaded component).
* Debugging, profiling and tracing hooks.
* Cross-platform execution and target profiles.
* Conformance, benchmark and stress infrastructure for the above.

### 2.2 Out of scope (owned elsewhere)

| Concern | Owner | Why it is not here |
| --- | --- | --- |
| Luna Script lexing, parsing, type checking, name resolution | Luna Script compiler repository | The runtime must not depend on source text. `[DERIVED D-03]` |
| Luna Script standard library semantics | Luna Script project | A language library, layered on runtime capabilities. |
| Package registry, dependency fetching, publishing | Moon Tool | The runtime consumes a *resolved* module set; it never fetches. |
| Scene graph, assets, input, rendering | Moon PlayGame | Framework concerns. |
| UI, application lifecycle, packaging | MoonApp | Framework concerns. |
| The .NET runtime itself | Microsoft | .NetMoon integrates with it; MoonLn never reimplements it. |
| IDE and editor integration | Moon Tool | Consumes the debug/profiling hooks defined here. |

If a proposal in this document would pull any of the above into the runtime
core, the proposal is wrong.

## 3. Design principles

Each principle is written with what it *forbids*, because a principle that
forbids nothing does not constrain design.

| # | Principle | What it forbids |
| --- | --- | --- |
| P1 | **One runtime, many hosts.** Every consumer embeds the same runtime through the same contract. | A second interpreter, a "lightweight" VM inside a framework, or a private copy of the GC. |
| P2 | **The core is small and policy-free.** Memory, values, scheduling primitives, verification. | Framework concepts (scenes, windows, HTTP clients) in `moonln-core`. |
| P3 | **Stable at the edge, fluid inside.** Only the C ABI and the module format are long-term contracts. | Rust types, trait objects or generic signatures crossing a foreign boundary. |
| P4 | **Deny by default.** No ambient authority; capabilities are granted explicitly. | Implicit filesystem/env/network access, "just this once" back doors. |
| P5 | **Fail predictably.** Every fault becomes a defined, inspectable error at a defined boundary. | Process aborts, undefined behaviour, or unwinding across FFI. |
| P6 | **Measure before committing.** Decisions that are expensive to reverse require a spike. | Choosing JIT/GC/IR shapes by preference or popularity. `[CONFIRMED C-16]` |
| P7 | **Optional means absent.** .NET is optional, so the default build and default CI contain no .NET. | Link-time references to .NET from core crates. `[DERIVED D-01]` |
| P8 | **Determinism is a feature, not a by-product.** | Hash-order-dependent behaviour, nondeterministic scheduling on the deterministic path. |
| P9 | **Memory safety by construction.** `unsafe` is an audited exception. | Untracked `unsafe`, silent `transmute`, pointer arithmetic in safe-looking code. |
| P10 | **Documentation is part of the interface.** An undocumented boundary does not exist. | Merging a public API change without its specification update. |

## 4. System context

```mermaid
flowchart TB
    dev["Developer"] -->|"source"| luna["Luna Script compiler<br/>(separate repository)"]
    dev -->|"commands"| tool["Moon Tool<br/>(separate repository)"]
    luna -->|"verified modules"| moonln
    tool -->|"build / run / debug"| moonln
    subgraph moonln["MoonLn runtime (this repository)"]
        core["Core: values, heap, GC,<br/>scheduler, capabilities"]
        engines["Execution engines"]
        svc["Runtime services"]
        abi["C ABI + Rust host API"]
        core --- engines --- svc --- abi
    end
    moonln -->|"C ABI"| netmoon[".NetMoon<br/>(optional bridge)"]
    netmoon -->|"interop"| dotnet[".NET runtime"]
    moonln -->|"host API"| playgame["Moon PlayGame"]
    moonln -->|"host API"| moonapp["MoonApp"]
    moonln -->|"capability calls"| os["Operating system /<br/>browser / WASI"]
    playgame --> games["Games"]
    moonapp --> apps["Applications"]
```

Trust boundaries worth naming explicitly:

* **Compiled module → runtime.** Modules are untrusted input to the verifier.
* **Guest code → host.** Only capability-mediated calls cross this line.
* **Runtime → .NET.** A capability, not a foundation. `[CONFIRMED C-08]`

## 5. Layered structure

| Layer | Contents | May depend on |
| --- | --- | --- |
| **L5 Host & bindings** | `moonln-host`, `moonln-abi` (C facade), `bindings/csharp`, `moonln-cli`, `moonln-debug` | L0–L4 |
| **L4 Services** | `moonln-services`: capability providers, task scheduler implementations, tracing sinks | L0–L3 |
| **L3 Execution** | `moonln-vm` (interpreter), `moonln-aot`, `moonln-jit` (deferred) | L0–L2 |
| **L2 Code & loading** | `moonln-code` (IR, verifier, metadata), `moonln-loader` (packages, linking) | L0–L1 |
| **L1 Core** | `moonln-core`: values, heap, GC, thread attachment, safepoints, error model, capability handles | — (std only) |
| **L0 ABI primitives** | `moonln-abi-types`: POD types, handle encoding, error codes shared by all layers | — (std only) |
| **L6 Ecosystem** | Luna Script compiler, Moon Tool, Moon PlayGame, .NetMoon, MoonApp | Public contracts only |

Dependency direction is strictly downward and acyclic. Details and the
forbidden-dependency matrix are in
[component-boundaries.md](component-boundaries.md) and
[dependency-model.md](dependency-model.md).

`moonln-core` depends on **nothing but the Rust standard library**. This is the
single most important structural rule: it makes the core testable in isolation,
portable to new targets, and impossible to entangle with .NET or a framework.

## 6. Runtime object model

### 6.1 Instances

| Concept | Responsibility | Isolation |
| --- | --- | --- |
| **Runtime** | Process-wide services: host capability providers, tracing sinks, engine caches, thread pool. Created once per process. | Shared by design. |
| **Context** | One isolated world: its own heap, module graph, globals, capability grants, scheduler instance. | Heaps never reference each other. |
| **Thread attachment** | A host OS thread enters a Context for a bounded period. | A thread is attached to at most one Context at a time. |
| **Task** | A schedulable unit of guest execution inside a Context. | Cooperative; shares the Context heap. |

`[RECOMMENDED]` Multiple Contexts per Runtime is the normal shape: MoonApp can host
several documents in one process, and PlayGame a simulation world plus an editor
world, without cross-contamination. A single Runtime per process is the expected
deployment; the ABI does not forbid more than one (that keeps tests and
multi-tenant hosts simple), but nothing in the design should depend on it.

### 6.2 Values

`[OPEN O-03]` The concrete representation is not decided. The constraints that
any candidate must satisfy:

* Primitive values must be unboxed on the hot path.
* References must be distinguishable from immediates without a memory access.
* A reference must be safe to hand to the GC at any safepoint.
* Full-range IEEE-754 `f64` must be representable (this is the main pressure
  against NaN-boxing, which typically forces boxing of doubles).
* The representation must not leak into the ABI; hosts see handles and
  accessor functions.

Candidate representations and their trade-offs are compared in
[ADR-0003](../03-decisions/ADR-0003-memory-management.md). The object kinds below are
representation-independent:

| Kind | Notes |
| --- | --- |
| `null`, `unit`, `bool` | Immediates. |
| Integer (at least 64-bit) | Checked, wrapping and saturating operations are distinct primitives; the language decides which is default. |
| Float (32/64) | IEEE-754, no trapping modes; NaN payload preservation is a decision for the language spec. |
| `string` | Immutable UTF-8 sequence. Not a `Vec<char>`. |
| `bytes` | Mutable byte buffer, distinct from `string`. |
| `array`, `tuple`/`record`, `map` | Heap-allocated, layout described by a type descriptor. |
| `function`, `closure` | Code pointer plus environment; callable through the engine's call protocol. |
| `handle` | Opaque reference to a host resource (file, socket, .NET object). |
| `type descriptor` | Runtime metadata for reflection, verification and GC layout. |
| `module` | Loaded unit with code, metadata and dependencies. |

### 6.3 Handles

A handle is a 64-bit value composed of a slot index and a generation counter.
It resolves through a per-Context table. Handles are the **only** way a foreign
caller names a runtime object. A stale handle resolves to a defined error, never
to freed memory. This is what makes non-moving-but-compacting GC and host-held
references compatible.

## 7. Memory management contract

`[RECOMMENDED P-04]` Precise, tracing, generational-capable GC. v0.1 targets a
non-moving collector; region-based or compacting designs are evaluated by spike
before being adopted.

The contract between the engine and the collector:

| Requirement | Meaning |
| --- | --- |
| **Safepoints** | The GC may only inspect a thread at declared safepoints: function entry, call return, loop back-edge, explicit yield. |
| **Stack maps** | Every safepoint has a compiler-generated map of live references. `[ASSUMPTION A-02]` |
| **Write barriers** | Stores of references into heap objects go through a barrier (cheap for non-moving generational designs; required for concurrent marking). |
| **No raw pointers in guest-visible memory** | Guest code never stores a host pointer. |
| **Pinning** | A host may pin an object for the duration of a foreign call; pinned objects are never moved. |
| **Weak references** | Supported explicitly; finalizers are discouraged and, if added, run outside guest-visible ordering guarantees. |
| **Stress modes** | GC-on-every-allocation and heap-limit modes must exist for testing from Phase 2. |

Deterministic mode (`[ASSUMPTION A-03]`) disables concurrent and background
collection; the collector runs only at explicit safepoints, in a defined order.

## 8. Concurrency and scheduling

The runtime distinguishes **parallelism** (OS threads executing guest code) from
**concurrency** (guest tasks interleaving on a thread).

* `moonln-core` provides thread attachment, safepoints, and the primitives a
  scheduler needs (task creation, yield points, parking).
* `moonln-services` provides scheduler implementations: a work-stealing
  multi-threaded scheduler, a single-threaded deterministic scheduler, and a
  frame-synchronised scheduler for games.
* Guest-visible concurrency (channels, mutexes, structured scopes) is a
  language/library concern built on these primitives. `[OPEN O-05]`

`[RECOMMENDED]` Structured concurrency: a task cannot outlive its scope, and
Context destruction cancels and joins all tasks. Unstructured detached tasks
are the main source of shutdown bugs in runtimes and are not offered.

## 9. Module and package model

### 9.1 Units

| Unit | Definition |
| --- | --- |
| **Module** | One compiled, verified unit: code, type descriptors, globals, imports, exports, debug info, manifest. |
| **Package** | A set of modules plus resources, distributed as one container. |
| **Program** | A resolved, content-addressed set of packages with a declared entry point. |

### 9.2 Manifest (proposal — formalised in Phase 2)

| Field | Purpose |
| --- | --- |
| `name`, `version` | Identity. |
| `ir_version` | Bytecode/IR format version. |
| `abi_hash` | Hash of the runtime ABI surface the module was compiled against. |
| `luna_edition`, `profile`, `dialect` | Language-level compatibility. `[OPEN O-05]` See [derivative architecture](../02-interop/derivative-language-architecture.md). |
| `dependencies` | Content hashes, not version ranges. |
| `capabilities` | What the module *requests*. Grants happen at Context creation, never at load time. |
| `entry_points` | Callable exports and their signatures. |
| `debug` | Whether debug info is present and its format. |

### 9.3 Loading pipeline

```
package → container parse → module decode → verify → link (resolve imports)
        → instantiate (allocate globals, apply capabilities) → execute
```

Verification is mandatory and non-skippable, including for AOT-compiled code:
AOT output carries the same IR-level guarantees, and the verifier runs before
compilation, not after.

Resolution is *offline*: the loader receives a fully resolved set with content
hashes. Fetching, version solving and publishing belong to Moon Tool. `[DERIVED]`
This keeps the runtime free of network policy and makes deployments reproducible.

## 10. Capabilities and services

`[RECOMMENDED P-05]` Every side effect is a capability call. A Context is created
with an explicit grant set; a module may request capabilities but cannot grant
them.

| Layer | Example identifiers (illustrative, not final) |
| --- | --- |
| Time | `time.clock.monotonic`, `time.clock.wall` |
| Filesystem | `fs.read:/data`, `fs.write:/data/cache` |
| Network | `net.connect:tcp`, `net.listen:127.0.0.1` |
| Process | `process.spawn` |
| Host bridges | `dotnet.host`, `playgame.input`, `moonapp.window` |

Rules:

1. Capability identifiers are namespaced strings with versioned semantics.
2. A capability provider is registered by the host before the Context starts.
3. Quotas are attached to grants (bytes, operations, wall-clock, instruction
   budget), not to the process.
4. Denial is an ordinary, catchable error with a stable code — not an abort.
5. Introspection must be available: a Context lists its grants and remaining
   quotas.

Frameworks register their own capability namespaces; they do not get privileged
access to the core.

## 11. ABI and versioning policy

| Tier | Surface | Stability promise |
| --- | --- | --- |
| **1 — Stable** | C ABI (`moonln.h`), module container format, IR version | Additive within a major version; breaking change requires a major bump and a documented migration. |
| **2 — Evolving** | Rust host API (`moonln-host`), C# binding surface | Semver; pre-1.0 minor releases may break with a changelog entry. |
| **3 — Internal** | Everything else, including `moonln-core` internals | No promise; not exported. |

Version negotiation happens once, at initialization: the host calls
`moonln_abi_version()` and passes the size of every struct it fills, so a newer
runtime can detect an older host and vice versa. Mismatches produce a diagnostic,
never silent misbehaviour. Details in
[ADR-0004](../03-decisions/ADR-0004-c-abi-boundary.md).

## 12. Safety and isolation

| Level | Mechanism | Use case |
| --- | --- | --- |
| **Language safety** | Rust in all runtime code; verified IR; bounds/type/overflow checks with defined errors | Default. |
| **Fault containment** | Traps become errors; `catch_unwind` at every ABI entry; no unwinding across FFI; no `abort` on guest faults | Default. |
| **Resource isolation** | Per-Context heap quota, instruction budget, stack depth limit, wall-clock deadline, capability quotas | Untrusted plugins, multi-tenant hosting. |
| **Address-space isolation** | One process per tenant, using the runtime's cheap startup | Strongest requirement; recommended for public multi-tenant services. |
| **Code-generation safety** | W^X memory, verified IR only, no guest-controlled data executed as code | If/when JIT is enabled. |

`unsafe` policy `[RECOMMENDED P-09]`:

* `moonln-core`, `moonln-code`, `moonln-loader`, `moonln-vm` — `#![forbid(unsafe_code)]`
  unless a specific, reviewed exception is granted.
* `moonln-abi`, `moonln-aot`, `moonln-jit`, GC internals — `unsafe` permitted,
  each block carrying a `// SAFETY:` comment naming the invariant it relies on.
* CI runs Miri over the unsafe crates' test suites and fuzzes the verifier and
  the module decoder.

## 13. Targets and portability

| Tier | Targets | Commitment |
| --- | --- | --- |
| 1 | Linux x86_64, Linux aarch64, Windows x86_64, macOS aarch64 | Full test suite in CI. |
| 2 | macOS x86_64, Windows aarch64, `wasm32-wasip1`, browser `wasm32` | Build + smoke tests in CI; full suite on release. |
| 3 | Android, iOS | Build only, community/partner driven. |

Portability rules:

* The module format declares endianness and alignment; little-endian is the only
  endianness required to work in v1.
* No target-specific code outside `moonln-core`'s platform module and the ABI
  layer.
* The browser target is a **target profile**, not a fork: threads become
  optional, wall-clock and filesystem capabilities are absent or virtualised,
  and the scheduler falls back to a single-threaded mode. `[OPEN O-06]` decides
  whether this profile is on the critical path.

## 14. Observability

| Facility | Purpose | Consumers |
| --- | --- | --- |
| Structured tracing (spans/events) | Load, link, compile, GC, capability calls | Moon Tool, production diagnostics |
| Metrics (counters/histograms) | Throughput, pause times, heap size, JIT tiers | Operators, benchmarks |
| Debug info (DWARF for AOT, IR source maps for interpreted code) | Symbolisation and stepping | `moonln-debug`, Moon Tool |
| Inspection protocol | Breakpoints, stack inspection, value access | Debugger UI `[OPEN O-08]` |
| Crash reporting | Faulting module, IR offset, mapped source location | All hosts |

All of these must be **off by default and zero-cost when disabled**; a tracing
hook that costs 3% in the interpreter is not acceptable for a game runtime.

## 15. Non-functional targets (proposed, unvalidated)

These are **targets to calibrate in Phase 1**, not measured results. Stating them
is useful because they drive design; presenting them as achieved would violate
`C-19`.

| Metric | Target | Note |
| --- | --- | --- |
| Empty Context creation | < 2 ms | Excludes host service setup. |
| 1 MB module load + verify | < 20 ms | Warm filesystem cache. |
| Interpreter vs native (integer/pointer kernels) | 5–15× slower | Typical range for a well-built register VM; must be measured. |
| AOT vs C (same kernel) | 1.0–1.5× slower | LLVM/Cranelift achievable range; must be measured. |
| GC pause p99, 256 MB live heap | < 5 ms | Non-moving incremental collector. |
| C ABI call overhead (no arguments) | < 50 ns | Coarse-grained boundary calls only. |
| Baseline Context footprint | < 4 MB | Excludes loaded modules and guest heap. |

If a target proves unreachable, the response is to revise the target in an ADR —
not to quietly move the benchmark.

## 16. Testing and conformance

| Level | Content |
| --- | --- |
| Unit | Every crate; property-based tests for IR transformations and GC invariants. |
| Differential | Same module executed by interpreter and AOT must produce identical observable results, including error cases. |
| Fuzzing | Module decoder, verifier, IR optimizer, C ABI argument validation. |
| GC stress | Allocation-heavy, deep-recursion, weak-reference and pinning scenarios. |
| ABI conformance | A C test program and a C# test program exercise every exported symbol and every documented error code. |
| Language conformance | The Luna Script specification suite, executed by the runtime; owned by the language project, run here. |
| Performance | Benchmark suite with regression gates per phase. |
| Fault injection | Service failures, truncated modules, hostile manifests. |

## 17. Glossary

| Term | Meaning |
| --- | --- |
| **MoIR** | The Moon intermediate representation: the contract between the Luna Script compiler and the runtime. |
| **Module** | One verified compiled unit. |
| **Context** | An isolated execution world with its own heap and capabilities. |
| **Capability** | An explicit, revocable grant of a side effect. |
| **Safepoint** | A program point where the GC may inspect a thread. |
| **Handle** | A generation-checked reference to a runtime object, safe to hold across the ABI. |
| **Tier** | A stability classification (1 stable, 2 evolving, 3 internal). |
