# ADR-0001 — Runtime Implementation Language Stack: Rust, C, C#

| Field | Value |
| --- | --- |
| Status | **Proposed** (awaiting review by the project owner) |
| Date | 2026-11-29 |
| Decision owners | Runtime lead, Luna Productions |
| Supersedes | — |
| Related | `C-12`–`C-15`, [architecture spec](../01-architecture/architecture-specification.md), [ADR-0004](ADR-0004-c-abi-boundary.md) |

## 1. Context

The runtime is long-term infrastructure with contradictory pressures: peak
performance for Luna Script Core, memory safety for a platform that will run
third-party code, a stable ABI for a polyglot ecosystem, and optional .NET
integration without .NET becoming a foundation.

The brief fixes the intent (`C-12`–`C-15`) but not the boundaries. This ADR
records the boundaries: what each language is *for*, and — more importantly —
what each language is *not allowed* to do.

## 2. Decision

| Language | Role | Scope |
| --- | --- | --- |
| **Rust** | Primary implementation language | All runtime crates: core, IR, verifier, loader, interpreter, AOT/JIT driver, services, host API, ABI facade. |
| **C** | Stable native boundary | The public header `moonln.h`; the ABI surface itself; conformance programs; a header-only C++ convenience wrapper. No runtime logic. |
| **C#** | .NET integration | `bindings/csharp` and `moonln-netmoon`; .NET-facing adapters; complementary tooling. Never in the default build. |
| **C++** | Exceptional use only | Third-party native libraries with no viable Rust binding; integration shims. Not a runtime implementation language. |

### 2.1 Rust

**Allowed**

* Every runtime crate, including `unsafe`-bearing ones (`moonln-abi`,
  `moonln-aot`, `moonln-jit`, GC internals) under the safety policy.
* Code generation through Cranelift/LLVM Rust APIs.
* Tests, benchmarks, fuzzing harnesses, CLI.

**Forbidden**

* A Rust type in any exported signature (no stable ABI — `D-06`).
* Any dependency that pulls in .NET, a GUI toolkit, a framework, or a network
  stack into the core.
* Unbounded third-party dependencies: each new dependency requires a recorded
  justification (licence, maintenance, `unsafe` content, size).

**Why Rust rather than C or C++**

| Alternative | Why rejected as primary |
| --- | --- |
| C | Memory safety would rest on discipline alone; a runtime that executes untrusted modules cannot afford use-after-free in its collector. Also no generics/pattern matching, which triples the cost of IR work. |
| C++ | Better than C, but the same class of memory-safety failure; heavier toolchain; weaker cross-platform build story; exception/RTTI policies conflict with embedding constraints; ABI churn across standard libraries. |
| C# / .NET | Directly violates `C-08`; startup and footprint unsuitable for an embeddable runtime; native interop would be inverted. |
| Go | GC and runtime are not embeddable without bringing Go's scheduler and runtime along; cgo boundary costs; no control over object layout. |
| Zig | Promising, but ecosystem maturity, tooling and long-term support are not yet sufficient for a decade-scale foundation. |

Rust is the only mainstream language that combines memory safety, C-compatible
FFI, zero-cost abstraction, deterministic destruction and a mature cross-platform
toolchain without a mandatory runtime.

### 2.2 C

**Allowed**

* The header is the product: declarations, error codes, layout structs.
* Test programs written in C that consume the ABI exactly as an external user
  would.
* Optional header-only C++ wrapper (`moonln.hpp`) built on the C ABI.

**Forbidden**

* Implementing runtime behaviour in C "for speed" — this is the specific failure
  mode `C-13` warns about.
* A second object model, allocator or error-handling convention.
* C headers that expose Rust-specific constructs (`bool` sizes, bitfields,
  anonymous unions with implementation-defined layout).

### 2.3 C#

**Allowed**

* Safe managed wrappers over the C ABI (`SafeHandle`, marshalling, error
  translation).
* The .NetMoon bridge in both directions.
* Tooling that is naturally .NET-hosted (for example a debugger front-end).

**Forbidden**

* Any reference from a Rust crate to a C# assembly.
* Any .NET type in the runtime's own object model.
* Making .NET a prerequisite for Luna Script execution (`C-08`).
* Implementing execution semantics in C# (a second VM).

### 2.4 C++

Permitted only when a required native library has no usable Rust binding, and
then behind a narrow `extern "C"` shim in its own crate. Must not appear in the
core, the IR, the engines or the host API.

## 3. Consequences

**Positive**

* One memory-safe language across the runtime; one build system (Cargo) for the
  bulk of the code.
* The ABI boundary is explicit and small, which is what makes bindings cheap.
* .NET optionality is structural, not a policy promise.
* Luna Script can integrate natively without the runtime becoming a
  Luna-specific program.

**Negative**

* Rust's compile times and borrow-checker friction on graph-shaped data (the
  loader, the IR) will cost engineering time; expect arena/indices patterns.
* Two extra toolchains in CI (C compiler, .NET SDK) — but only the C one on the
  default path.
* Hiring and contributor pool is narrower than C++/C#.
* Writing an interpreter and a code generator in Rust is more verbose than in C
  in places; the safety payoff is judged worth it.

**Neutral**

* The AOT backend (Cranelift or LLVM) is itself C++-derived. This is acceptable:
  it is a build-time dependency of the compiler, not part of the runtime's
  trusted computing base for executing verified IR.

## 4. Enforcement

| Rule | Mechanism |
| --- | --- |
| No .NET in the default build | CI job with no .NET installed; forbidden-dependency check |
| No Rust types across the ABI | `moonln-abi` review checklist; `#[repr(C)]` layout tests |
| `unsafe` allow-list | Workspace lint configuration plus a per-crate audit test |
| C does not implement behaviour | Review; the C tree contains headers and tests only |
| Dependency justification | `deny.toml` plus a documented entry per new dependency |

## 5. Rejected alternatives

| Alternative | Outcome |
| --- | --- |
| C core with Rust tooling | Rejected: memory-safety exposure in the collector and verifier. |
| C++ core with a C ABI | Rejected: safety, toolchain complexity, ABI stability across standard libraries. |
| C# core | Rejected: violates `C-08`; unsuitable startup/footprint for embedding. |
| Mixed Rust/C core ("C where it matters") | Rejected: creates two object models and an unmaintainable seam; `C-13` forbids C as a second primary language. |
| Multiple equal implementation languages | Rejected: doubles review surface for no functional gain. |

## 6. Open questions this ADR does not settle

* `O-01` execution model (see [ADR-0002](ADR-0002-execution-model.md)).
* `O-03` value representation and `O-04` collector algorithm (see
  [ADR-0003](ADR-0003-memory-management.md)).
* AOT backend ordering: Cranelift first, LLVM optional — proposed in
  [ADR-0002](ADR-0002-execution-model.md), not decided here.
* Whether .NetMoon's C# surface should ship as a NuGet package before 1.0.
