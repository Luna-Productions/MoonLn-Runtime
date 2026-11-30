# Requirements, Assumptions, Open Decisions and Risks

This register is the single source of truth for *what is fixed*, *what is
proposed* and *what is still undecided*. Every architecture document in this
repository uses the same labels.

| Label | Meaning | Change control |
| --- | --- | --- |
| **[CONFIRMED]** | Stated directly by the project brief. Treated as a constraint. | Only the project owner can change it. |
| **[DERIVED]** | A logical consequence of confirmed requirements. Not negotiable while the confirmed requirement stands. | Reviewed with the requirement it derives from. |
| **[RECOMMENDED]** | A technical proposal from this document set. Not yet binding. | Accepted when the matching ADR is accepted. |
| **[OPEN]** | Undecided. Has an owner, a decision criterion and a blocking phase. | Closed by an ADR. |
| **[ASSUMPTION]** | Believed true but unverified. Invalidating it forces a re-review of the dependent design. | Reviewed at each phase gate. |

---

## 1. Confirmed requirements

| ID | Requirement | Source in brief |
| --- | --- | --- |
| `C-01` | MoonLn is the central runtime of the Moon ecosystem. | §1 |
| `C-02` | All Moon frameworks use MoonLn as their underlying runtime instead of implementing independent runtimes. | §1 |
| `C-03` | MoonLn provides a reliable execution foundation that frameworks and languages build upon. | §1 |
| `C-04` | The ecosystem identities are MoonLn (runtime), Moon Tool (development tooling), Moon PlayGame (games), .NetMoon (.NET interoperability), MoonApp (applications). They must be preserved. | §1 |
| `C-05` | Luna Script is the primary language of the ecosystem and receives first-class, deep, native integration with MoonLn. | §2 |
| `C-06` | Luna Script is designed to exploit MoonLn capabilities; MoonLn must not be designed exclusively around Luna Script. | §2 |
| `C-07` | Other languages reach MoonLn through .NetMoon and its interoperability infrastructure. | §2 |
| `C-08` | A Luna Script application must not require the .NET runtime merely because .NetMoon exists. | §2 |
| `C-09` | Luna Script must be able to become a language family: community and third parties may create derivatives that preserve the original syntax and identity. | §3 |
| `C-10` | Derivative support must be provided through language extensions, compiler integration, specialised APIs, libraries and compatibility mechanisms. | §3 |
| `C-11` | Derivatives need not be developed or maintained by Luna Productions. | §3 |
| `C-12` | Rust is the primary implementation language of the runtime. | §4 |
| `C-13` | C is used for stable native ABI, low-level interfaces and external native library compatibility; it must not become a second primary implementation language. | §4 |
| `C-14` | C# is used primarily for .NetMoon integration, .NET-facing adapters and complementary tooling; .NET stays optional for applications that do not need .NetMoon. | §4 |
| `C-15` | C++ may be used for external libraries or specific integrations when technically justified; it is not the default implementation language. | §4 |
| `C-16` | Fundamental architectural decisions must be researched and compared before implementation, not chosen by popularity. | §5 |
| `C-17` | The comparison must cover execution models, memory management, module/package systems, native interoperability, isolation and safety, cross-platform execution, and compiler/toolchain integration. | §5 |
| `C-18` | Existing repository content must be audited before substantial change; useful work preserved; obsolete or duplicated structures identified. | §6 |
| `C-19` | Existing functionality and proposed functionality must be clearly separated; unimplemented features must not be described as existing. | §6 |
| `C-20` | The deliverable set is the architecture specification, component boundaries, dependency/integration diagram, repository structure, interoperability design, Luna Script strategy, derivative architecture, execution-model comparison, technology decision record and phased roadmap. | §7 |
| `C-21` | Confirmed requirements, recommendations and unresolved decisions must be distinguishable in the output. | §7 |
| `C-22` | Engineering priorities: module boundaries, separation of responsibilities, performance, memory safety, cross-platform support, testability, documentation, extensibility, stable interfaces, maintainability. | §8 |
| `C-23` | No placeholder implementations to make the repository look complete. | §8 |
| `C-24` | No destructive changes and no pushes without explicit authorisation. | §8 |
| `C-25` | The runtime implementation must not begin until the fundamental architectural decisions are evaluated and documented. | Final objective |
| `C-26` | AppMoon is a separate pillar for negotiating interoperability between frameworks and libraries: each side presents its components, APIs, properties, events and capabilities, and a contract is established. It preserves each framework's identity and autonomy, and the developer makes the final decision. | Alignment brief §1 |
| `C-27` | AppMoon must not automatically become a dependency of the MoonLn Runtime, and MoonLn must not independently select, replace or discover frameworks on the developer's behalf. | Alignment brief §1 |
| `C-28` | Luna Script's compiler is implemented entirely in Rust and its back end generates MoIR as its output. | Alignment brief §1 |
| `C-29` | Luna Script targets a high-level programming model comparable to C# or Kotlin. | Alignment brief §1 |
| `C-30` | Derivatives are specialised languages that need not share Luna Script's abstraction level or memory model, may prioritise compatibility with external ecosystems, and for which MoonLn compatibility is desirable but not required to be maximal. | Alignment brief §1 |
| `C-31` | MoonLn must not impose Luna Script's language semantics or memory model on all derivatives. | Alignment brief §1 |

## 2. Derived constraints

These are not new wishes; they are consequences that the design must satisfy.

| ID | Constraint | Derives from | Consequence in the design |
| --- | --- | --- | --- |
| `D-01` | The runtime core must not depend on .NET at build time or run time. | `C-08`, `C-14` | .NetMoon is a separately loaded capability module; the default build and default CI path exclude it. Enforced in [dependency-model §7](../01-architecture/dependency-model.md). |
| `D-02` | Every external consumer talks to MoonLn through one stable boundary. | `C-03`, `C-07`, `C-13` | A single C ABI (`moonln.h`) is the universal boundary; Rust and C# APIs are layered on it ([ADR-0004](../03-decisions/ADR-0004-c-abi-boundary.md)). |
| `D-03` | The runtime must not contain Luna Script parsing, type checking or standard-library semantics. | `C-05`, `C-06` | The language front-end is owned by the Luna Script project; the runtime consumes verified IR ([luna-script-integration §2](../02-interop/luna-script-integration.md)). |
| `D-04` | Frameworks may add libraries and services but must not add executors. | `C-02` | "Runtime ownership rule" plus an architecture test that rejects a second VM dependency. |
| `D-05` | Derivatives must not fork the runtime or the IR semantics. | `C-09`, `C-10` | Extensions are expressed as front-end passes, capability modules and profiles; the ABI and IR stay singular ([derivative architecture](../02-interop/derivative-language-architecture.md)). |
| `D-06` | Rust has no stable ABI, therefore no Rust type may cross a foreign boundary. | `C-12`, `C-13` | `#[repr(C)]` POD types, opaque handles, explicit ownership rules. |
| `D-07` | Runtime decisions must be reversible until validated. | `C-16`, `C-25` | Spikes precede commitment; ADRs stay *Proposed* until measured. |
| `D-08` | Documentation is part of the product, not an afterthought. | `C-22` | Docs are versioned with the code and reviewed in the same change. |

## 3. Recommendations (proposals, not yet binding)

| ID | Recommendation | Rationale | Document |
| --- | --- | --- | --- |
| `P-01` | Layered architecture: ABI → core → code/loader → execution engines → services → host, with a strict acyclic dependency rule. | Keeps the core small, testable and independent of policy. | [Component boundaries](../01-architecture/component-boundaries.md) |
| `P-02` | Hybrid execution: a bytecode interpreter as the always-available baseline, AOT as the production path, JIT deferred behind measured demand. | Deterministic startup, small footprint, sandboxing, cross-platform reach; JIT only where it pays. | [Execution models](../03-decisions/execution-model-comparison.md) |
| `P-03` | A single C ABI as the universal boundary; Rust and C# surfaces are adapters over it. | Only C gives a stable contract across Rust versions, compilers and languages. | [ADR-0004](../03-decisions/ADR-0004-c-abi-boundary.md) |
| `P-04` | Precise tracing GC with a non-moving main heap initially; compaction/region-based collector evaluated by spike. | Stable addresses simplify FFI, JIT and hot reload; moving collectors are an optimisation, not a prerequisite. | [ADR-0003](../03-decisions/ADR-0003-memory-management.md) |
| `P-05` | Capability-based security with no ambient authority; quotas and fuel metering as a runtime service. | Required for untrusted modules, community derivatives and plugin ecosystems. | [Architecture spec §10](../01-architecture/architecture-specification.md) |
| `P-06` | Content-addressed, versioned module packages with an ABI hash in the manifest. | Reproducible builds, safe caching, clear incompatibility errors. | [Architecture spec §9](../01-architecture/architecture-specification.md) |
| `P-07` | .NetMoon as an in-process, capability-gated bridge supporting both hosting directions. | Serves `C-07` without violating `C-08`. | [Interoperability design §6](../02-interop/interoperability-design.md) |
| `P-08` | Derivatives defined by a versioned language profile plus compiler plugins; a shared conformance suite defines compatibility. | Lets third parties extend without fragmenting the runtime. | [Derivative architecture](../02-interop/derivative-language-architecture.md) |
| `P-09` | `unsafe` Rust confined to designated FFI/engine crates, each with documented invariants, Miri and fuzzing in CI. | Memory safety is a stated priority and must be enforced, not assumed. | [Architecture spec §12](../01-architecture/architecture-specification.md) |
| `P-10` | Monorepo for the runtime and its bindings; frameworks stay in their own repositories. | Atomic cross-cutting changes; frameworks keep independent release cadence. | [Repository structure](../01-architecture/repository-structure.md) |
| `P-11` | The C header is a checked-in, human-reviewed contract that CI compiles as C11 and C++17; generator output is diffed against it, never treated as the contract. | A generator cannot be reviewed for intent, and a header nobody compiles drifts silently. | [ADR-0004](../03-decisions/ADR-0004-c-abi-boundary.md), [`ffi/include/moonln.h`](../../ffi/include/moonln.h) |

## 4. Open decisions

Each open decision has a decision criterion and a phase in which it must close.
"No decision yet" is a valid state; an *unrecorded* decision is not.

| ID | Question | Criterion for choosing | Must close by | Owner |
| --- | --- | --- | --- | --- |
| `O-01` | Which execution model(s) ship in v0.1? | Measured startup, throughput and footprint on the Phase 1 benchmark suite; complexity budget. | Phase 1 gate | Runtime lead |
| `O-02` | Do any existing Moon repositories already embed an interpreter or runtime? | Repository inspection; if yes, migration plan before new runtime work. | Phase 1 gate | Project owner |
| `O-03` | Value representation: NaN-boxed 64-bit word vs 16-byte tagged struct vs pointer-tagged. | Benchmark + FFI complexity + ARM64/macOS pointer constraints. | Phase 1 gate | Runtime lead |
| `O-04` | GC algorithm for v0.1: non-moving mark-sweep, mark-region (Immix-style), or semispace nursery + mark-compact. | Pause-time and throughput measurements; FFI pinning cost. | Phase 1 gate | Runtime lead |
| `O-05` | Does Luna Script require a managed object model beyond primitives (classes, traits, closures, generics) and how are they lowered? | Luna Script language specification (external dependency). | Phase 2 gate | Luna Script lead |
| `O-06` | Does Luna Script Web target the browser (WebAssembly) or server-side web services — or both? | Product decision; wasm changes threading, GC and capability assumptions. | Phase 1 gate | Project owner |
| `O-07` | Package distribution: central registry vs Git-based vs both. | Trust model, reproducibility, effort. | Phase 3 gate | Moon Tool lead |
| `O-08` | Debugger protocol: custom inspector vs Debug Adapter Protocol vs both. | Tooling effort vs ecosystem integration. | Phase 3 gate | Tooling lead |
| `O-09` | Hot reload scope: function-level replacement only, or state-migrating module replacement? | Complexity vs game/app iteration needs. | Phase 4 gate | PlayGame lead |
| `O-10` | Which interop direction is primary for .NetMoon: .NET hosting MoonLn, MoonLn loading .NET, or symmetric? | Concrete framework requirements (MoonApp, PlayGame editor tooling). | Phase 5 gate | .NetMoon lead |
| `O-11` | Minimum supported targets and tiering (Linux/macOS/Windows x86_64+aarch64, wasm32). | CI cost vs user base. | Phase 1 gate | Runtime lead |
| `O-12` | Naming and trademark policy for community derivatives ("Luna Script" vs derived names). | Legal/brand review. | Phase 6 gate | Luna Productions |
| `O-13` | Derivative registry: operated by Luna Productions, or a static Git-hosted list? | Operational cost vs control over naming and compatibility claims. | Phase 6 gate | Luna Productions |
| `O-14` | May a dialect add syntax, or only restrict and annotate the base language? | Determines the compiler plugin API surface and how much tooling must support. | Phase 6 gate | Luna Script lead |
| `O-15` | Do traps carry a guest stack trace through the ABI, or does the host symbolise from `ir_offset` and debug info? | A trace is far easier to read; copying frames on the failure path costs time and memory exactly when the process is already failing. | Phase 3 gate | Runtime lead |
| `O-16` | Does MoonLn support modules that do not use the managed heap — a declared `linear` memory with no collector obligations? | Derivative requirements (`C-30`, `C-31`) against verification cost and a doubled memory-test matrix. | Before MoIR v1 is frozen | Runtime lead |
| `O-17` | Is MoIR extended by declared feature bits and sections within a version, or strictly one version per change? | Whether an older runtime can reject a newer module cleanly, and whether compiler authors get a machine-readable contract. | Before MoIR v1 is frozen | Runtime lead |
| `O-18` | Does AppMoon need any primitive from MoonLn beyond handles and capability names, and where does AppMoon live? | The three primitives already designed either suffice or they do not; anything more makes the runtime a component model. | Before AppMoon work starts | Project owner |

### 4.1 Evidence collected in Phase 1

None of these decisions is closed. Closing one requires the project owner; the
architecture keeps them open until then. What Phase 1 changed is that three of
them now have measurements behind them, and two are known to be untouched.

| ID | Evidence | What is still missing |
| --- | --- | --- |
| `O-01` | [S2](../06-spikes/S2-interpreter-throughput.md): the interpreter is 29–42× slower than optimized C; `match` dispatch is 1.8–2.5× faster than a function-pointer table. [S3](../06-spikes/S3-cranelift.md): Cranelift compiles a function in under 300 µs and generates code 2× off C on a vectorizable loop. | A representative workload rather than arithmetic kernels, and owner approval of ADR-0002. |
| `O-03` | [S1](../06-spikes/S1-value-representation.md): NaN-boxing and tagged pointers are indistinguishable in decode and copy; the 16-byte form doubles memory and was 13× slower in a bulk copy loop. | A pointer-width check on ARM64 and macOS, and owner approval of ADR-0003. |
| `O-04` | [S4](../06-spikes/S4-garbage-collection.md): mark-sweep allocates 18% slower but pauses within 15% and never moves objects; compaction's worst pause was 62% higher. | A workload with short-lived objects, an incremental marking design, and owner approval of ADR-0003. |
| `O-06` | Nothing. No WebAssembly spike was run. | A product decision from the project owner. |
| `O-11` | Only x86-64 Linux has been built; CI runs `ubuntu-latest` only. | Cross-target CI, and a decision on whether wasm32 is tier 1. |
| `O-02` | Nothing. The other Moon repositories are not reachable from this environment. | Inspection of Moon Tool, Moon PlayGame, MoonApp and .NetMoon. |

## 5. Assumptions to validate

| ID | Assumption | If false |
| --- | --- | --- |
| `A-01` | Luna Script compiles to a MoonLn-owned intermediate representation rather than the runtime executing source directly. | The IR contract and the compiler/runtime split must be redesigned; the runtime would need a parser, violating `D-03`. |
| `A-02` | Luna Script is a statically structured language whose functions have known stack maps at safepoints. | Precise GC becomes much harder; a shadow-stack or conservative fallback is needed. |
| `A-03` | Games and applications need deterministic execution modes (fixed-step simulation, reproducible replays). | Determinism machinery can be dropped from the critical path, reducing scope. |
| `A-04` | Some MoonLn deployments must run untrusted third-party code (community derivatives, plugins). | Capability sandboxing could be simplified, but it is cheap insurance and stays. |
| `A-05` | The Moon ecosystem's other frameworks can be adapted to a host API without changing their public contracts. | Migration cost rises; a compatibility layer may be required. |
| `A-06` | C ABI performance overhead is acceptable at the module boundary (calls are coarse-grained, not per-value). | Requires batched/bulk interfaces or a native binding layer for hot paths. |
| `A-07` | A single small team can maintain interpreter + AOT + bindings if JIT is deferred. | Scope must be cut further (e.g., AOT-only after Phase 4). |

`A-01` is no longer an assumption: the owner confirmed it in the alignment brief
(`C-28`). It stays listed so the record of what was assumed, and when it stopped
being an assumption, is preserved.

## 6. Risk register

Likelihood (L) and impact (I) are rated Low / Medium / High.

| ID | Risk | L | I | Mitigation | Phase |
| --- | --- | --- | --- | --- | --- |
| `R-01` | **Runtime fragmentation**: a framework ships its own interpreter "temporarily" and it becomes permanent. | High | High | `D-04` ownership rule; architecture test that fails on duplicate engine dependencies; public deprecation policy. | 1–8 |
| `R-02` | **ABI instability** makes bindings churn and breaks ecosystem trust. | Medium | High | Versioned C ABI, struct-size fields, ABI hash in modules, compatibility tests in CI, semver policy. | 2 |
| `R-03` | **GC + FFI complexity**: moving collector invalidates pointers held by C/.NET. | High | High | Non-moving heap first (`P-04`); handle table with generation checks; pinning API; no raw pointers across boundary. | 2–3 |
| `R-04` | **JIT security and complexity** consume the roadmap. | Medium | High | JIT deferred (`P-02`); if enabled, W^X memory, verified IR only, no data-as-code. | 7 |
| `R-05` | **.NET optionality regression**: a "convenient" reference pulls .NET into the core. | Medium | High | Forbidden-dependency list; CI job that builds and runs the runtime with .NET absent; .NetMoon behind a dynamic load. | 1–6 |
| `R-06` | **Performance targets unmet** because the interpreter baseline is too slow for PlayGame. | Medium | High | AOT is on the critical path, not an afterthought; benchmark suite from Phase 1; per-phase perf budgets. | 1–4 |
| `R-07` | **Wasm divergence**: browser target forces different threading/GC semantics and splits the codebase. | Medium | Medium | `O-06` decided early; capability and scheduler abstractions kept target-neutral; wasm as a target profile, not a fork. | 1–4 |
| `R-08` | **Derivative fragmentation**: dialects diverge semantically, breaking shared libraries. | Medium | Medium | Versioned profiles, conformance levels, shared test suite, no runtime-level dialect branching (`D-05`). | 6 |
| `R-09` | **Hot reload is underestimated** (state migration, GC roots, code invalidation). | High | Medium | Scoped explicitly as `O-09`; function-level replacement first; state migration as separate decision. | 4 |
| `R-10` | **Toolchain/CI gap**: no Rust or .NET toolchain available yet; no CI exists. | High | Medium | Pin `rust-toolchain.toml`, add CI in Phase 1 before any merge of runtime code. | 1 |
| `R-11` | **Documentation drift**: specs describe an architecture the code no longer implements. | Medium | Medium | Docs reviewed with the code; ADRs immutable once accepted (superseded, never edited); roadmap gates require doc updates. | all |
| `R-12` | **Supply-chain risk** in Rust/C# dependencies and third-party packages. | Medium | High | Minimal dependency policy, `cargo-deny`/audit in CI, pinned lockfiles, no post-install scripts, review of any new dependency. | 1–8 |
| `R-13` | **Unsafe code creep** in the name of performance. | Medium | High | `unsafe` allow-list per crate, safety comments with invariants, Miri + fuzzing, review requirement. | 2–7 |
| `R-14` | **Ownership ambiguity** between this repository and the Luna Script compiler (IR ownership, stdlib). | High | Medium | Explicit split in [luna-script-integration §2](../02-interop/luna-script-integration.md); joint review of IR changes. | 1–3 |
| `R-15` | **Premature commitment** to an execution model, locking out better options. | Medium | High | `C-25` gate; spikes before commitment; ADRs kept *Proposed* until measured. | 1 |
| `R-16` | **AppMoon scope creep** into the runtime: a component model, a discovery step or a negotiation call appears in core. | Medium | High | [ADR-0019](../03-decisions/ADR-0019-appmoon-boundary.md); `archcheck` forbidden dependency; `C-27`. | 2–8 |
| `R-17` | **Two memory models** double the verification and conformance surface. | Medium | Medium | One interpreter dispatch loop; per-model corpora; the collector never scans linear memory ([ADR-0018](../03-decisions/ADR-0018-module-memory-models.md)). | 2–4 |
| `R-18` | **Luna Script's target level** (C#/Kotlin) makes a managed heap and rich objects mandatory for 1.0, pulling Phase 2 scope forward. | High | High | Explicit v1 feature floor ([alignment audit §6](../00-audit/architectural-alignment-audit.md#6-luna-script-integration-requirements)); milestone slicing; the GC is scheduled, not deferred. | 2–3 |
| `R-19` | **MoonApp/AppMoon name collision** causes two pillars to be documented or packaged as one. | Medium | Medium | Distinct glossary entries; `C-26` names AppMoon separately from `C-04`; a naming decision is recorded in `O-18`. | 1 |

## 7. Requirement traceability to deliverables

| Brief deliverable | Document |
| --- | --- |
| Architecture specification | [architecture-specification.md](../01-architecture/architecture-specification.md) |
| Component boundaries and responsibilities | [component-boundaries.md](../01-architecture/component-boundaries.md) |
| Dependency and integration diagram | [dependency-model.md](../01-architecture/dependency-model.md) |
| Repository and module structure | [repository-structure.md](../01-architecture/repository-structure.md) |
| Language interoperability design | [interoperability-design.md](../02-interop/interoperability-design.md) |
| Luna Script integration strategy | [luna-script-integration.md](../02-interop/luna-script-integration.md) |
| Derivative language architecture | [derivative-language-architecture.md](../02-interop/derivative-language-architecture.md) |
| Execution model comparison | [execution-model-comparison.md](../03-decisions/execution-model-comparison.md) |
| Technology decision record (Rust/C/C#) | [ADR-0001](../03-decisions/ADR-0001-runtime-language-stack.md) |
| Phased development roadmap | [development-roadmap.md](../04-roadmap/development-roadmap.md) |
| Repository audit | [repository-audit.md](repository-audit.md) |
| Architectural alignment audit (Luna Script, derivatives, AppMoon) | [architectural-alignment-audit.md](architectural-alignment-audit.md) |
