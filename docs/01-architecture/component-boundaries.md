# Component Boundaries and Responsibilities

This document defines every component of MoonLn, what it owns, what it must not
own, and what it is allowed to depend on. It is the reference for code review:
a pull request that crosses a boundary described here is an architecture change,
not a feature.

## 1. Boundary rules

| # | Rule | Rationale | Enforcement |
| --- | --- | --- | --- |
| B1 | Dependencies point downward through the layers only. No cycles, ever. | Cycles destroy independent testing and make the core unextractable. | Cargo graph check in CI; see [dependency-model §6](dependency-model.md). |
| B2 | `moonln-core` depends only on the Rust standard library. | Keeps the core portable, testable and free of policy. | Forbidden-dependency list per crate. |
| B3 | No crate below L5 may know about .NET, a framework, or a host application. | Prevents the runtime from becoming an application. | Name/import checks; review. |
| B4 | Only `moonln-abi` (the public boundary) and `moonln-netmoon` (the optional .NET bridge) may export `extern "C"` symbols; FFI glue lives only there. | One boundary to audit, plus one explicitly optional bridge. | `#![forbid(unsafe_code)]` elsewhere; exported-symbol audit. |
| B5 | Guest code reaches the host only through capabilities declared in the manifest. | Deny-by-default security. | Manifest check at instantiation; no ambient API. |
| B6 | Execution engines are interchangeable behind one internal engine trait. | Allows interpreter/AOT/JIT substitution and differential testing. | Engine trait is the only entry point used by the host. |
| B7 | Verification is mandatory and cannot be disabled by configuration. | Untrusted modules. | No "unsafe skip verification" flag exists. |
| B8 | Every public type crossing a boundary has a stability tier. | Prevents accidental contracts. | Tier table in [architecture spec §11](architecture-specification.md). |

## 2. Component catalogue

Phase refers to the [roadmap](../04-roadmap/development-roadmap.md). "Stability"
uses the tier model from the architecture specification.

### 2.1 `moonln-abi-types` — L0

| | |
| --- | --- |
| **Responsibility** | POD types shared by every layer: error codes, handle encoding, version struct, slice/string descriptors, capability identifiers, opcode-independent metadata structs. No logic beyond trivial constructors. |
| **Must not** | Contain allocation, I/O, threads, or any behaviour that can fail in a non-trivial way. |
| **Depends on** | Nothing. |
| **Stability** | Tier 1 (its layout is part of the C ABI). |
| **Phase** | 2 |

Rationale for a separate crate: the C header, the Rust core and the C# binding
must agree on layout, and a dedicated crate with `#[repr(C)]` types and layout
tests is the only way to keep that agreement checkable.

### 2.2 `moonln-core` — L1

| | |
| --- | --- |
| **Responsibility** | Value representation, heap, object headers, GC (collector + barriers + safepoint machinery), thread attachment, handle table, error/trap model, type descriptors, Context lifecycle, capability handle resolution primitives. |
| **Must not** | Parse modules, know about files, spawn processes, format output, or reference any engine. |
| **Depends on** | `moonln-abi-types`, Rust `std`. |
| **Stability** | Tier 3 (internal), except the parts re-exported by the host API. |
| **Phase** | 2 |

**Current state (deliberate deviation).** Until the instruction set grows past v0,
`moonln-core` also contains what §2.3 and §2.5 assign to `moonln-code` and
`moonln-vm`: the MoIR v0 decoder, the verifier and the interpreter. Three crates
for eight opcodes would be three boundaries to re-cut the moment `O-03` lands, and
a boundary known to move is worse than one drawn late. What keeps this honest in
the meantime: the three are separate modules (`moir`, `verify`, `interp`) with no
shared mutable state and no dependency on the Context beyond the types they are
given, so splitting them out later is a file move, not a redesign. The split is a
Phase 2 deliverable, gated on MoIR v1.

### 2.3 `moonln-code` — L2

| | |
| --- | --- |
| **Responsibility** | The MoIR definition (in-memory), its binary encoding/decoding, the verifier, type descriptors, metadata tables, source maps. |
| **Must not** | Execute code, allocate guest objects, or perform I/O. |
| **Depends on** | `moonln-abi-types`, `moonln-core` (only for value/type descriptor definitions). |
| **Stability** | Tier 1 for the wire format; Tier 3 for in-memory structures. |
| **Phase** | 2 — not yet a crate: the v0 decoder and verifier live in `moonln-core` (§2.2) |

The wire format is Tier 1 because every Luna Script build depends on it. It is
versioned explicitly (`ir_version`) and never silently reinterpreted.

### 2.4 `moonln-loader` — L2

| | |
| --- | --- |
| **Responsibility** | Container parsing, module discovery, dependency resolution over a *pre-resolved* set, linking, instantiation order, manifest validation, capability request validation. |
| **Must not** | Fetch from a network, solve version ranges, or write to disk. |
| **Depends on** | `moonln-core`, `moonln-code`. |
| **Stability** | Tier 2. |
| **Phase** | 2 |

### 2.5 `moonln-vm` — L3

| | |
| --- | --- |
| **Responsibility** | The baseline interpreter: dispatch loop, call protocol, safepoint emission, inline caches (optional), trap handling, engine instrumentation hooks. |
| **Must not** | Contain a second value representation, allocate outside the core heap, or implement its own GC. |
| **Depends on** | `moonln-core`, `moonln-code`. |
| **Stability** | Tier 3. |
| **Phase** | 2 — not yet a crate: the v0 interpreter lives in `moonln-core` (§2.2) |

### 2.6 `moonln-aot` — L3

| | |
| --- | --- |
| **Responsibility** | Ahead-of-time compilation of verified MoIR to native code and to WebAssembly, object emission, stack maps, unwind tables, debug info. |
| **Must not** | Run unverified IR; emit code that skips barriers or safepoints. |
| **Depends on** | `moonln-code`, `moonln-core` (layout/ABI descriptors), a codegen backend. |
| **Stability** | Tier 3. |
| **Phase** | 4 |

Backend choice (LLVM vs Cranelift) is an ADR, not an implementation detail; see
[execution-model-comparison §6](../03-decisions/execution-model-comparison.md).

### 2.7 `moonln-jit` — L3 (deferred)

| | |
| --- | --- |
| **Responsibility** | Tiered compilation of hot functions, on-stack replacement, deoptimisation, code cache management. |
| **Must not** | Exist in v0.1. |
| **Depends on** | `moonln-vm` (profiling), `moonln-aot` (codegen). |
| **Stability** | Tier 3. |
| **Phase** | 7, conditional on measured demand |

### 2.8 `moonln-services` — L4

| | |
| --- | --- |
| **Responsibility** | Capability provider implementations (time, filesystem, network, process, threads), scheduler implementations, tracing sinks, clock abstraction, deterministic-mode plumbing. |
| **Must not** | Be required by `moonln-core`; assume a specific host OS beyond the standard library plus reviewed crates. |
| **Depends on** | `moonln-core`, `moonln-abi-types`. |
| **Stability** | Tier 2. |
| **Phase** | 5 |

### 2.9 `moonln-host` — L5

| | |
| --- | --- |
| **Responsibility** | The native Rust embedding API: `Runtime` and `Context` builders, module loading, function invocation, handle access, capability registration, tracing configuration. The composition root where the layers are wired together. |
| **Must not** | Be depended on by lower layers. |
| **Depends on** | All L1–L4 crates; `moonln-jit` only behind a feature flag. |
| **Stability** | Tier 2. |
| **Phase** | 2 |

### 2.10 `moonln-abi` — L5

| | |
| --- | --- |
| **Responsibility** | The C ABI: exported symbols, argument validation, `catch_unwind` at every entry point, handle marshalling, error-to-code translation, ABI version negotiation. Ships `moonln.h`. |
| **Must not** | Contain runtime logic that the Rust host API cannot also reach. The C surface is a facade, never a second implementation. |
| **Depends on** | `moonln-host`, `moonln-abi-types`. |
| **Stability** | Tier 1. |
| **Phase** | 2 |

### 2.11 `bindings/csharp` — L5 (managed wrapper)

| | |
| --- | --- |
| **Responsibility** | Managed wrapper over the C ABI. **Exists in Phase 1 as a slice**: `Load` with a host-side major check, `Version`, `StatusName`, typed load/mismatch/status exceptions, `netstandard2.0` + `net8.0`, no NuGet dependency. The rest — safe handle types, `IDisposable` lifetimes, delegate marshalling, async adapters — arrives with the contexts it wraps. |
| **Must not** | Be referenced by any Rust crate; re-implement runtime semantics (error classification, value model, execution); grow a package dependency. |
| **Depends on** | The C ABI only. |
| **Stability** | Tier 2. |
| **Phase** | 1 (slice), 6 (complete) |
| **Enforced by** | `tools/archcheck` (declared entry points, explicit `EntryPoint`, no `PackageReference`); `bindings/csharp/MoonLn.Runtime.Tests`, 138 checks |

### 2.12 `moonln-netmoon` — L5 (optional bridge)

| | |
| --- | --- |
| **Responsibility** | The in-process bridge that lets a Context call .NET and lets .NET host a Context: runtime discovery, load/unload, object wrapping, GC interaction, threading rules. |
| **Must not** | Be linked statically into the runtime core; be present in default builds. |
| **Depends on** | `moonln-host`, `moonln-abi-types`, `bindings/csharp`. |
| **Stability** | Tier 2. |
| **Phase** | 6 |

### 2.13 `moonln-debug` — L5

| | |
| --- | --- |
| **Responsibility** | Inspection protocol server, breakpoints, stepping, stack/value access, DWARF/source-map resolution. |
| **Must not** | Change execution semantics when attached (no observer effect beyond timing). |
| **Depends on** | `moonln-host`, `moonln-code`. |
| **Stability** | Tier 2. |
| **Phase** | 3 |

### 2.14 `moonln-cli` — L5

| | |
| --- | --- |
| **Responsibility** | A thin executable for running and inspecting a module set: `run`, `verify`, `inspect`, `bench`. Intended for CI and for Moon Tool to shell out to; not a user-facing product. |
| **Must not** | Become a package manager or build system. |
| **Depends on** | `moonln-host`. |
| **Stability** | Tier 3. |
| **Phase** | 2 |

### 2.15 `tests/conformance` and `benches/`

Not crates but first-class components: the language conformance runner, ABI
conformance programs in C and C#, GC stress suites, differential interpreter/AOT
harness, and the benchmark corpus. They are the evidence for every performance
or compatibility claim.

## 3. Cross-cutting concerns and where they live

| Concern | Owner | Rule |
| --- | --- | --- |
| Error model | `moonln-core` | One trap/error taxonomy; ABI maps it to stable codes; no error type leaks a Rust type. |
| Tracing | `moonln-core` emits, `moonln-services` sinks | Zero-cost when disabled. |
| Versioning | `moonln-abi-types` + `moonln-code` | One place defines version numbers and negotiation. |
| Threading | `moonln-core` primitives, `moonln-services` schedulers | Core never spawns threads implicitly. |
| Allocation policy | `moonln-core` | No engine or service allocates guest memory directly. |
| Determinism | `moonln-core` + `moonln-services` | Deterministic mode is a property of the Context, enforced by the scheduler and collector. |
| Unsafe code | `moonln-abi`, `moonln-aot`, `moonln-jit`, GC internals | Allow-list per crate, `// SAFETY:` required. |

## 4. Ownership split with other projects

Ambiguity here is a named risk (`R-14`). The split is:

| Artifact | Owner | Interface |
| --- | --- | --- |
| Luna Script grammar, type system, semantics | Luna Script compiler | Language specification |
| MoIR *producer* (lowering from Luna Script) | Luna Script compiler | MoIR versioned format |
| MoIR *definition, encoding, verifier* | MoonLn (`moonln-code`) | Jointly reviewed; changes require both leads |
| Luna Script standard library | Luna Script project | Uses runtime intrinsics and capabilities only |
| Module container format | MoonLn | Spec document + fixtures |
| Package resolution, registry, publishing | Moon Tool | Consumes the container format |
| Debugger UI | Moon Tool | Uses `moonln-debug` protocol |
| Framework capability namespaces (input, windows, scenes) | Moon PlayGame / MoonApp | Registered through the host API |
| .NET type mapping policy | .NetMoon | Built on the C ABI |

`[RECOMMENDED]` MoIR changes require a two-party review (runtime + language), and
the verifier is the arbiter: a producer that emits unverifiable IR is at fault
regardless of intent.

## 5. Extension points (what the outside may legitimately add)

| Extension | Mechanism | Who |
| --- | --- | --- |
| New capability provider | Host registers a provider under a namespaced id | Frameworks, .NetMoon |
| New intrinsic | IR-level, versioned, added to the verifier's allow-list | Runtime + language jointly |
| New engine | Implements the internal engine trait | Runtime team only (not a public plugin API in v1) |
| New scheduler | Implements the scheduler trait | `moonln-services`, frameworks with a custom loop |
| New host language | C ABI consumer | .NetMoon, future bindings |
| New dialect/profile | Front-end passes + manifest fields | Community, see [derivative architecture](../02-interop/derivative-language-architecture.md) |

Note the deliberate omission: **there is no public plugin API for execution
engines in v1.** Engine plugins would let third parties reintroduce a second
runtime by the back door (`R-01`).

## 6. Architecture tests

Boundaries that are not tested decay. Phase 2 must add:

1. **Dependency direction test** — parse the workspace graph, fail on cycles or
   upward edges.
2. **Core purity test** — `moonln-core`'s dependency closure contains no crate
   outside an allow-list.
3. **.NET-free build test** — build and run the default feature set on a machine
   image without any .NET runtime installed.
4. **Symbol surface test** — diff the exported C symbols against the reviewed
   list; any addition fails until `moonln.h` and the changelog are updated.
5. **`unsafe` audit test** — count `unsafe` blocks per crate against the
   allow-list.
6. **Layout test** — assert `size_of`/`align_of`/`offset_of` for every
   `#[repr(C)]` type in `moonln-abi-types` on every tier-1 target.
