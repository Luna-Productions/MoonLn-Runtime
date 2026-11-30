# Glossary

Terms used throughout this documentation set, with the document that owns each
definition. When a term appears in a specification and is defined here, this page
is the short answer and the link is the authority.

Entries are grouped by subject, not alphabetically, so a reader can learn a
cluster of related terms at once.

## 1. The runtime and its boundary

| Term | Meaning | Owner |
| --- | --- | --- |
| **Runtime** | The program that loads compiled modules, owns their memory, schedules their work and mediates their access to the outside world. MoonLn is one runtime for the whole ecosystem. | [Architecture specification](01-architecture/architecture-specification.md) |
| **Host** | The program that embeds MoonLn: Moon Tool, Moon PlayGame, MoonApp, a CLI, a server. The host owns the process; the runtime is a library inside it. | [Dependency model](01-architecture/dependency-model.md) |
| **Guest** | Code the runtime executes: a module produced by a Luna Script compiler or by another language's front-end. | [Architecture specification](01-architecture/architecture-specification.md) |
| **Tier-1 ABI** | The C ABI in `ffi/include/moonln.h`. The only boundary every language shares, and the only one with a stability promise. | [ADR-0004](03-decisions/ADR-0004-c-abi-boundary.md) |
| **Tier-2 API** | The idiomatic Rust API used by Rust hosts. It is not a wrapper over the C ABI; both sit on the same implementation. | [Interoperability design](02-interop/interoperability-design.md) |
| **Context** | The runtime object that holds a handle table and module instances; a heap and capabilities are planned. One per isolated execution environment. Exists in `moonln-core` and is reachable as an opaque `moonln_context_t`. | [Component boundaries](01-architecture/component-boundaries.md) |
| **Handle** | An opaque, generation-checked integer that a host holds in place of a pointer. Handles are the only way a host refers to runtime objects. | [ADR-0003](03-decisions/ADR-0003-memory-management.md) |

## 2. Execution and code

| Term | Meaning | Owner |
| --- | --- | --- |
| **Module** | A verified, self-describing unit of code and data that the runtime can load. Produced by a compiler, never by a host. | [Interoperability design](02-interop/interoperability-design.md) |
| **MoIR** | Moon Intermediate Representation. The format MoonLn's verifier accepts. Version 0 is specified and implemented; the version with references and type descriptors is open (`O-03`). | [MoIR v0](02-interop/moir-v0.md) |
| **Verifier** | The component that decides whether a module may run. It is the arbiter between the runtime and every language: if it rejects, the compiler is at fault. | [Luna Script integration](02-interop/luna-script-integration.md) |
| **Interpreter** | The baseline execution engine. Slow, portable, always available; the reference for correctness. | [ADR-0002](03-decisions/ADR-0002-execution-model.md) |
| **AOT** | Ahead-of-time compilation: MoIR is compiled to native code before execution, by Cranelift. | [ADR-0002](03-decisions/ADR-0002-execution-model.md) |
| **JIT** | Just-in-time compilation at run time. Deferred until a measured need appears. | [Execution model comparison](03-decisions/execution-model-comparison.md) |
| **Intrinsic** | An operation the runtime provides to guest code under a stable name, with a signature the runtime versions. The standard library is built on intrinsics; the runtime does not ship the library. | [Luna Script integration](02-interop/luna-script-integration.md) |
| **Capability** | An explicit, deny-by-default permission a module must declare and the host must grant before it can reach a resource such as the file system or a clock. | [Architecture specification](01-architecture/architecture-specification.md) |

## 3. Values and memory

| Term | Meaning | Owner |
| --- | --- | --- |
| **Value representation** | How a single guest value is encoded in a machine word. The choice is between NaN-boxing, a 16-byte tagged struct and a tagged pointer. | [S1 report](06-spikes/S1-value-representation.md) |
| **NaN-boxing** | Encoding a 64-bit value so that doubles pass through untouched and everything else hides in the NaN payload. 8 bytes per value. | [S1 report](06-spikes/S1-value-representation.md) |
| **Non-moving collector** | A garbage collector that never relocates an object, so a raw pointer into a buffer stays valid. Costs compaction and adds fragmentation. | [ADR-0003](03-decisions/ADR-0003-memory-management.md) |
| **Mark-sweep** | The candidate collector strategy: mark reachable objects, sweep the rest. Pauses are close to a copying collector's on small heaps. | [S4 report](06-spikes/S4-garbage-collection.md) |

## 4. Failure

| Term | Meaning | Owner |
| --- | --- | --- |
| **Status code** | A `moonln_status_t` value returned by every ABI function. The numeric values are frozen and append-only. | [Error model](02-interop/error-model.md) |
| **Failure class** | Who is expected to fix a failure: host, guest, environment or runtime. It decides whether retrying is meaningful. | [Error model](02-interop/error-model.md) |
| **Trap** | A guest fault detected by the runtime. Deterministic: the same module and inputs trap again. It is recorded in the diagnostic and does not poison the Context: the guest's data failed, the runtime did not. | [Error model](02-interop/error-model.md) |
| **Panic** | An implementation defect inside the runtime. It is caught at the ABI boundary and reported as a status, never unwound into the host. | [ADR-0014](03-decisions/ADR-0014-errors-and-diagnostics.md) |
| **Poisoned context** | A Context that cannot be reused after a contained panic, because the runtime's own state is suspect. The host must destroy it; there is no reset. A trap does not poison. | [Error model](02-interop/error-model.md) |
| **Diagnostic** | A fixed-size, copyable record carrying a code, a class and a bounded message, so a failure crosses the boundary without allocation. | [ADR-0014](03-decisions/ADR-0014-errors-and-diagnostics.md) |

## 5. Languages

| Term | Meaning | Owner |
| --- | --- | --- |
| **Luna Script** | The primary language of the ecosystem. It is a separate project, not part of this repository, and it targets MoonLn through MoIR. | [Luna Script bootstrap](02-interop/luna-script-bootstrap.md) |
| **Derivative** | A specialised language in the Luna family. A *Luna-compatible* derivative (Luna Script Web, Luna Script Core) preserves the base syntax and identity; an *independent language* targets MoIR without claiming Luna source compatibility. Neither has to be built by Luna Productions. | [Derivative architecture](02-interop/derivative-language-architecture.md) |
| **Independent language** | A specialised language that targets MoIR and the stock runtime but makes no Luna source-compatibility claim; it may sit at a different abstraction level or memory model. Compatibility with MoonLn is desirable, not maximal. | [Derivative architecture](02-interop/derivative-language-architecture.md) |
| **Conformance level** | The declared degree to which a derivative keeps the core language's behaviour. Levels are the governance mechanism for derivatives. | [Derivative architecture](02-interop/derivative-language-architecture.md) |
| **Binding** | A thin library that exposes the Tier-1 ABI to one language. A binding wraps; it does not implement runtime semantics. | [Language bridges](02-interop/language-bridges.md) |
| **.NetMoon** | The .NET interoperability project: .NET-facing runtime services, in both directions. It is not the same thing as the .NET binding, and it is not required by Luna Script. | [Interoperability design](02-interop/interoperability-design.md) |

## 6. Ecosystem pillars

| Term | Meaning | Owner |
| --- | --- | --- |
| **MoonLn** | The central runtime: loads, verifies and executes modules, and mediates access to the outside world. Every framework uses it; none implements a second one. | [Architecture specification](01-architecture/architecture-specification.md) |
| **Moon Tool** | The development tools framework: formatters, linters, editors, debuggers, packaging. It consumes the runtime's contracts and never implements its own verifier. | [Framework requirements](07-consumers/framework-requirements.md) |
| **Moon PlayGame** | The game development framework: scenes, assets, input, rendering, deterministic simulation. | [Framework requirements](07-consumers/framework-requirements.md) |
| **MoonApp** | The application development framework: UI, application lifecycle, packaging. It is **not** AppMoon. | [Framework requirements](07-consumers/framework-requirements.md) |
| **.NetMoon** | The .NET interoperability and integration layer. Optional: a Luna Script application never requires it. | [Interoperability design](02-interop/interoperability-design.md) |
| **AppMoon** | A separate pillar that negotiates interoperability contracts between frameworks and libraries (for example MoonWeb and React), preserving each framework's autonomy. It consumes MoonLn's public contracts and must not become a runtime dependency. It is **not** MoonApp. | [ADR-0019](03-decisions/ADR-0019-appmoon-boundary.md) |

## 7. Process

| Term | Meaning | Owner |
| --- | --- | --- |
| **ADR** | Architecture Decision Record: a decision, its context, the rejected alternatives and its consequences. Immutable once Accepted. | [ADR index](03-decisions/ADR-index.md) |
| **Spike** | A time-boxed experiment that answers one question with a number, kept in `spikes/` and excluded from the workspace build. | [Spike reports](06-spikes/README.md) |
| **Conformance program** | A program that links the real library and asserts its behaviour, used as the shared oracle for every language. | [Language bridges](02-interop/language-bridges.md) |
| **Layer (L0–L5)** | The dependency strata of the runtime: L0 ABI types, L1 core, L2 code and loading, L3 execution, L4 services, L5 hosts and bindings. Dependencies point downwards only. | [Dependency model](01-architecture/dependency-model.md) |
| **`[CONFIRMED]` / `[RECOMMENDED]` / `[OPEN]`** | Provenance labels: stated by the project brief, proposed by these documents, or undecided with a criterion for closing. | [Requirements and risks](00-audit/requirements-and-risks.md) |
