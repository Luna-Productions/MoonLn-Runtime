# Architectural Alignment Audit — Luna Script, Derivatives, AppMoon

| Field | Value |
| --- | --- |
| Status | Audit for owner decision — no code, IR, ABI or format was changed |
| Date | 2026-11-30 |
| Baseline | `38bb240`, CI run `46509167749` green (12/12 jobs) |
| Scope | Does the runtime, as built today, support the confirmed direction in the alignment brief? |
| Related | `C-05`, `C-06`, `C-09`, `C-26`–`C-31`, `O-03`, `O-04`, `O-05`, [requirements](requirements-and-risks.md), [MoIR v0](../02-interop/moir-v0.md), [Luna Script integration](../02-interop/luna-script-integration.md), [derivative architecture](../02-interop/derivative-language-architecture.md) |

## 1. Verdict in one paragraph

MoonLn is **architecturally ready to be Luna Script's runtime and not yet ready to
run Luna Script**. The contract boundary that matters — one versioned IR, one C ABI,
handles, diagnostics, a verifier that is the arbiter — exists, is enforced by tests
and is neutral enough that a compiler written in another language can target it
today. What does not exist is the *execution surface*: MoIR v0 has eight `i64`
opcodes, no control flow, no calls, no memory, no heap and no imports, so a
C#/Kotlin-level language cannot be lowered to it. That gap is not a defect in the
architecture; it is the deliberate scope of v0, and every document in the repository
already says so. The audit's real finding is narrower and more useful: **three
decisions that the current documents leave implicit must be settled before MoIR v1
is frozen**, because they cannot be retrofitted without breaking the module format.
They are the IR evolution mechanism ([ADR-0017](../03-decisions/ADR-0017-moir-evolution.md)),
the module-level memory model ([ADR-0018](../03-decisions/ADR-0018-module-memory-models.md))
and the AppMoon boundary ([ADR-0019](../03-decisions/ADR-0019-appmoon-boundary.md)).
For the second half of the question — an optional integration target for
specialised derivative languages — the answer is **yes for the contract and no for
the semantics**: any language may already emit MoIR and be judged by the same
verifier, but a derivative that does not want a managed heap has nothing to target,
because the runtime has never had a memory model at all. That is the one place where
the brief's "must not impose Luna Script's memory model" meets an empty design, and
it is why ADR-0018 is a precondition rather than a detail.

A fourth finding is administrative: before this audit AppMoon existed in no
requirement, glossary entry or architecture document, and its name is one letter
from MoonApp. That part is fixed here — the register now names it (`C-26`, `C-27`),
the glossary distinguishes it from MoonApp, and ADR-0019 records the boundary — but
the naming decision itself belongs to the owner (`O-18`).

## 2. Evidence base

Every claim below was checked against the code in this commit, not recalled. Where a
document and the code disagree, the code wins and the document is corrected in the
same change.

| Checked | Method |
| --- | --- |
| Instruction set, encoding, limits | `crates/moonln-core/src/moir.rs` read in full; [MoIR v0](../02-interop/moir-v0.md) cross-read |
| Verification rules | `crates/moonln-core/src/verify.rs`; five rules, `MAX_STACK` 256 |
| Execution | `crates/moonln-core/src/interp.rs`; checked arithmetic, step budget `1 048 576` |
| Isolation and lifetime | `crates/moonln-core/src/context.rs`, `handles.rs`; generation-checked table, `Send`+`Sync`, poisoning |
| ABI surface | `ffi/include/moonln.h`; nine functions, 13 status codes, 5 failure classes |
| Which status codes are reachable | `grep` over `crates/` for each `Status::` constructor in non-test code |
| Compiler-facing crates | `crates/*/Cargo.toml`; `moonln-code` and `moonln-vm` are planned in [component boundaries §2.3–2.5](../01-architecture/component-boundaries.md) but are not crates |
| Documents | [requirements](requirements-and-risks.md), [architecture spec](../01-architecture/architecture-specification.md), [bootstrap](../02-interop/luna-script-bootstrap.md), [derivatives](../02-interop/derivative-language-architecture.md), [ADRs](../03-decisions/ADR-index.md) |

The assessment rests on reading and grepping the code at this commit; the suite was
green at that commit and CI is the record. The documents written from it were then
validated by running `doccheck`, `archcheck` and `cargo test --locked --workspace`
(264 tests, all green), so a stale count or a broken link in this audit would have
failed the change. Nothing in this document depends on a test that does not exist.

## 3. The runtime as implemented

| Property | Value today | Source |
| --- | --- | --- |
| Instruction set | 8 opcodes: `const`, `add`, `sub`, `mul`, `div`, `dup`, `drop`, `ret` | `moir.rs` |
| Value types | `i64` only. No bool, float, string, array, record, reference or unit | `moir.rs` |
| Control flow | None. A module is a straight line ending in one `ret` | `verify.rs` rule 4 |
| Calls | None. No frames, no call stack, no entry-point parameters | `interp.rs` |
| Memory | None. No heap, no linear memory, no load/store, no allocation | `moir.rs` |
| Aggregates | None | `moir.rs` |
| Imports/exports | None. One module, self-contained, no linking | `moir.rs` |
| Container | 12-byte header, no section table, `flags` must be 0 | `moir.rs` |
| Metadata | None. No type descriptors, source map, symbol table or manifest | `moir.rs` |
| Verification | 5 rules, single forward pass, stack depth ≤ 256 | `verify.rs` |
| Traps | Overflow, division by zero, `i64::MIN / -1`; never undefined behaviour | `interp.rs` |
| Budget | 1 048 576 steps, unreachable for a verified v0 module | `interp.rs` |
| Isolation | Per-Context handle table, generation-checked, poison on panic | `context.rs` |
| Concurrency | `Context` is `Send + Sync`; no in-Context tasks or scheduler | `context.rs`, `tests/threading.rs` |
| ABI | 9 functions: version, status name/class, context create/destroy, module load/unload/run, diagnostic | `moonln.h` |
| Status codes | 13 declared; **7 reachable** (`OK`, `INVALID_ARGUMENT`, `VERIFY`, `TRAP`, `BUDGET_EXCEEDED`, `STALE_HANDLE`, `PANIC`) | `grep` over `crates/` |
| Status codes declared but never emitted | `ABI_MISMATCH`, `OUT_OF_MEMORY`, `MISSING_DEP`, `CAPABILITY_DENIED`, `UNKNOWN_CAPABILITY`, `CANCELLED` | same |
| Conformance | 16 published MoIR vectors; 176 C, 10 C++, 138 C# checks; 264 Rust tests | [conformance](../02-interop/moir-v0-conformance.md), CI |

The last row of that table is the most important one for this audit. Six status
codes exist for mechanisms that do not: dependencies, capabilities and
cancellation. They are frozen ahead of the mechanism, which is the right order for
an ABI, but no document may claim the mechanism exists.

## 4. Assessment against the eight audit objectives

| # | Objective | Verdict | What exists | What is missing |
| --- | --- | --- | --- | --- |
| 1 | Native Luna Script execution | **Not supported yet, by design** | A verifier, an interpreter, a stable ABI and a published conformance suite a compiler can target today | Everything a C#/Kotlin-level language needs: control flow, calls, types, heap, objects, exceptions, imports (`AL-01`–`AL-06`, `AL-18`) |
| 2 | Extensible language backends | **Supported in principle, unproven in practice** | MoIR is the only execution format; the verifier is the single arbiter; a back end in any language can emit bytes | No second back end has ever been written; no machine-readable IR schema; no feature negotiation (`AL-09`, `AL-10`) |
| 3 | Multiple language frontends | **Supported** | The boundary is bytes plus the C ABI; four independent consumers exist (Rust, C, C++, C#); no language-specific symbol in the ABI | Nothing structural. A front end for another language is unblocked at the v0 level and blocked at the v1 level by objective 1 |
| 4 | Different language abstraction levels | **Not supported** | The runtime imposes no language semantics on v0 — it has almost none to impose | No memory model choice, so a lower-level derivative cannot be expressed without the managed model that does not exist yet (`AL-11`, `O-16`) |
| 5 | External interoperability | **Partly supported** | Handles as the only way to name an object; a C ABI; a .NET binding; capability namespacing designed but not implemented | No object, string or callback surface in the ABI; no host calls; no foreign-handle story beyond modules (`AL-07`, `AL-13`) |
| 6 | Stable runtime contracts | **Supported for what exists** | Tier-1 C ABI, version negotiation, frozen codes, ABI-hash-in-manifest designed, symbol-surface test, 324 conformance checks across three languages | No release or semver policy for the crates (`G-21`); the IR is Tier 1 but has one version and no evolution policy (`AL-09`) |
| 7 | Future framework integration | **Partially designed, not built** | Layered architecture, capability model designed, host API designed, per-framework requirements written | Capabilities, scheduler, loader and host API do not exist; AppMoon does not appear anywhere (`AL-06`, `AL-14`, `AL-17`) |
| 8 | MoIR extensibility and versioning | **Versioning: sound. Extensibility: absent** | A version field and the stated rule that v1 is a new version, never a reinterpretation | No section table, no feature bits, no reserved space, no machine-readable schema, no per-version conformance corpus (`AL-09`, `AL-10`) |

The distinction between objectives 2 and 3 matters for the brief's claim that
derivatives "may prioritize compatibility with external ecosystems". A front end is
already free: nothing in the runtime knows or cares which language produced a
module. What a derivative *cannot* do today is express a program the runtime can
execute, and that is objective 1's problem, not a multi-frontend problem.

## 5. MoIR capability assessment

### 5.1 What a compiler can emit today

A compiler can emit exactly what [MoIR v0](../02-interop/moir-v0.md) defines, and
the 16 published vectors tell it whether it and the runtime agree. In practice that
means: a straight-line sequence of `i64` arithmetic with a single result. There is
no branching, so no conditional; no loop, so no iteration; no call, so no
functions; no memory, so no data structures; no import, so no libraries.

### 5.2 What Luna Script needs, mapped to a change owner

The brief fixes Luna Script's target level: "a high-level programming model
comparable to C# or Kotlin" (`C-29`). That sentence is a feature floor. Each row
below is a capability that floor implies, the MoIR construct it needs, and who owns
the change.

| Capability | MoIR construct needed | MoonLn runtime | MoIR spec | Luna Script compiler |
| --- | --- | --- | --- | --- |
| Booleans, sized integers, floats | Typed values; `f64` is already required by the architecture spec §6.2 | Implement | Define in v1 | Lower and type-check |
| Strings, bytes, arrays, records | Heap references plus type descriptors | Heap, GC, intrinsics | Reference type + descriptor section | Layout selection |
| Classes, interfaces, closures | Indirect calls, vtables, environment objects | Call protocol | `call_indirect`, type metadata | Vtable/closure lowering, monomorphisation |
| `if`, loops, `switch` | Branches, blocks, join verification | Interpreter blocks | Structured control flow or jumps | Lowering |
| Functions, recursion, entry point with arguments | Call/return, frames, argument passing | Call stack, stack maps | Call ops, signature table | Calling-convention conformance |
| Exceptions or result errors | `throw`/`catch` or a result convention | Unwinding with stack maps | Trap/exception ops | Mapping language errors |
| Modules and libraries | Imports, exports, symbol table | Loader, linker | Import/export sections | Module boundaries |
| Printing, files, time | Host calls through capabilities | Capability dispatch | Call op with capability id | Intrinsic emission |
| Debuggable traps | Source maps | Diagnostic plumbing | Debug section | Emit mapping |
| Async/threads | Tasks, safepoints | Scheduler | Task ops | Lowering |

The ownership column is the audit's answer to "whose gap is it": **the runtime owns
the mechanism, the IR spec owns the vocabulary, the compiler owns the mapping**.
Only two of those three can be changed by this repository.

### 5.3 Which proposed capabilities require a runtime change

| Capability | Runtime change? | Why |
| --- | --- | --- |
| Types beyond `i64` | Yes — representation, decode, verify, execute | Every layer assumes one word |
| Control flow | Yes — verifier gains join analysis; interpreter gains blocks | Rule 4 ("`ret` last") is what makes the current verifier a single pass |
| Calls | Yes — a call stack, frames, and stack maps at safepoints | The interpreter has no stack and no re-entry |
| Heap and GC | Yes — the largest single piece of work in the project | Nothing exists |
| Imports and linking | Yes — a loader and a linker; the runtime has neither | `MISSING_DEP` is declared and never emitted |
| Host calls | Yes — capability dispatch plus a call surface that passes more than `i64` | `CAPABILITY_DENIED` is declared and never emitted |
| Source maps | Yes, but small — carry bytes and expose them in diagnostics | Diagnostics carry an offset and a message only |
| Feature negotiation | No execution change; a loader and verifier change | `flags` must be 0 today |
| Machine-readable schema | No runtime change | It is a published artefact |

### 5.4 Can the current design support specialised derivatives?

Yes for the *contract*, no for the *semantics*, and the difference is the memory
model. The contract is already neutral: a module is bytes, the verifier is the
arbiter, and nothing in the ABI or the IR mentions Luna Script. A derivative with
its own syntax, its own type system and its own standard library can target MoIR
without asking permission, exactly as `C-11` requires.

What it cannot do is choose not to have a garbage-collected heap, because MoIR v0
has no heap at all and MoIR v1 will have whatever the first implementation gives it.
If v1 is specified as "managed only", a lower-level derivative — one that wants
linear memory, manual lifetimes or Rust-flavoured ownership — has three bad
options: emulate the GC, fork the runtime, or leave. `D-05` forbids the second and
the brief forbids the third in spirit (`C-30`, `C-31`). That is why the memory-model
decision is an audit finding rather than a later detail: it changes what a valid v1
module is, and it is cheap now and expensive after the format ships.

## 6. Luna Script integration requirements

The existing [integration strategy](../02-interop/luna-script-integration.md) and
[bootstrap checklist](../02-interop/luna-script-bootstrap.md) remain correct. The
brief changes four things, all of which reduce ambiguity rather than scope.

| Brief statement | Effect on the existing documents |
| --- | --- |
| "Its compiler will be implemented entirely in Rust" | Confirms `A-01` and `D-03`: the runtime consumes IR and never source. It also means the compiler is a *Rust program* that may want to depend on a Rust IR crate. None is published: the encoder and verifier live in `moonln-core`, which the [ABI policy](../01-architecture/architecture-specification.md#11-abi-and-versioning-policy) classes as Tier 3, internal. The planned `moonln-code` crate (component boundaries §2.3) is the right home, and it does not exist (`AL-20`) |
| "Its backend will generate MoIR accepted by MoonLn" | Fixes the backend target: no alternative IR, no source interpreter, no "temporary" private format. The published vectors are the acceptance test, and they are executable today |
| "The highest compatibility with MoonLn" | Already the meaning of "first-class" in integration §1: intrinsics instead of FFI, native layout, stack maps, source maps. Nothing new is required *structurally*; all of it is unimplemented |
| "A high-level programming model comparable to C# or Kotlin" | Narrows `O-05`: a managed object model is required, so the GC is on the critical path for Luna Script 1.0 and cannot be deferred past Phase 2 without delaying the language. It does not close `O-05`, which is about which constructs exist |

Dependency-ordered requirement list for the runtime, with the change owner of each:

| # | Requirement | Owner | Blocked by |
| --- | --- | --- | --- |
| L1 | A typed MoIR v1: `bool`, `i32`/`i64`, `f64`, references, unit | MoIR spec + runtime | `O-03`, `ADR-0003` |
| L2 | Structured control flow with join verification | MoIR spec + runtime | v1 layout |
| L3 | Calls, frames, an entry point that takes arguments, stack maps | MoIR spec + runtime | `O-03`, `O-04` |
| L4 | Managed heap and precise non-moving GC | Runtime | `O-04`, `ADR-0003` |
| L5 | Type descriptors with GC layout, emitted by the compiler | MoIR spec + compiler | `O-03`, `O-05` |
| L6 | Intrinsic catalogue v0 (allocation, strings, bounds checks, panic) | Runtime + compiler | `ADR-0007` |
| L7 | Import/export sections, loader and linker | MoIR spec + runtime | `ADR-0005` |
| L8 | Manifest: edition, profile, dialect, capabilities, ABI hash | Runtime + compiler | `ADR-0005`, `ADR-0006` |
| L9 | Source maps carried from IR offset to file/line/column | MoIR spec + compiler | `ADR-0010` |
| L10 | Capability calls and grants | Runtime | `ADR-0006` |
| L11 | Deterministic mode | Runtime | `ADR-0009` |
| L12 | AOT parity with the interpreter | Runtime | `ADR-0008`, L1–L4 |

`L1`–`L3` are the minimum for "the compiler can emit a program with a function and a
loop". `L4`–`L6` are the minimum for "a Luna Script program does something
observable". Nothing above `L3` can be specified honestly before `O-03` and `O-04`
are decided, which is the same conclusion the [best route](../04-roadmap/best-route.md#3-the-critical-path)
already reaches from a different direction.

## 7. Derivative language requirements

The brief widens the definition of a derivative in a way the existing document does
not yet carry. [Derivative architecture](../02-interop/derivative-language-architecture.md)
assumes a derivative is a *specialisation of Luna Script* and defines Luna
compatibility as five testable dimensions. The brief adds a second kind: a
specialised language that may sit at a **different abstraction level**, may
prioritise **compatibility with an external ecosystem**, and for which **MoonLn
compatibility is desirable but not maximal** (`C-30`).

### 7.1 Two classes, two contracts

| Class | Definition | Compatibility contract | Runtime impact |
| --- | --- | --- | --- |
| **A — Luna-compatible** | Profile or dialect of Luna Script: source-compatible for the base subset | All five dimensions in derivative §2: source, IR, runtime, capability, behaviour | None beyond the extension points E1–E6 |
| **B — Independent language** | A language that targets MoIR but does not claim Luna source compatibility; may be lower-level, may be dynamic, may mirror Rust, C++, C# or JavaScript | IR + runtime + capability dimensions only. Its own source and behaviour specs are its own | Must be able to *declare* its memory model and required features; no runtime branching on language identity |

Class B is what the brief makes explicit and what the current document leaves
implicit ("a fork is simply another language"). The distinction is not cosmetic: it
decides whether the runtime may assume a managed heap, which is `AL-11`.

### 7.2 What each class needs from MoonLn

| Need | Class A | Class B | State today |
| --- | --- | --- | --- |
| Standard MoIR, no private opcodes | Required | Required | Supported by policy; unenforceable until v1 has a schema |
| Stock runtime ABI | Required | Required | Supported |
| Shared capability namespacing | Required | Required | Designed, not implemented |
| Declared memory model | Managed (inherited) | **Chosen per module** | Absent |
| Declared feature set | Required | Required | Absent |
| Language identity in the manifest | Required | Required | Absent |
| Luna base conformance suite | Required | Not applicable | Runtime half published |
| Own conformance suite | Optional | Required | Not a runtime artefact |

### 7.3 The constraint the brief adds to the runtime

"Do not impose Luna Script's language semantics or memory model on all
derivatives" (`C-31`) is a design constraint on MoIR v1, not a documentation note.
Three consequences follow, and each is a decision:

1. **No language-specific opcode may ever enter the core set.** The verifier must
   not know what "class", "trait" or "ownership" means; those are lowered.
2. **The memory model must be declared, not assumed.** A module either uses the
   managed heap or a linear memory, and the verifier enforces that its operations
   match its declaration.
3. **Compatibility claims are metadata, not runtime behaviour.** The runtime must
   never branch on `dialect == "x"`; derivative architecture §8 already forbids it,
   and Class B makes the rule load-bearing.

## 8. AppMoon and MoonLn responsibility boundaries

### 8.1 What AppMoon is

AppMoon is a separate pillar whose job is to negotiate interoperability contracts
between frameworks and libraries — the brief's example is MoonWeb and React: each
side presents its components, APIs, properties, events and capabilities, and
AppMoon establishes the contract. It must preserve each framework's identity and
autonomy, and the developer makes the final decision.

### 8.2 What that means for MoonLn

| Rule | Consequence in this repository |
| --- | --- |
| AppMoon is not a MoonLn component | No crate, no module, no feature flag, no `moonapp.*` or `appmoon.*` symbol in the ABI |
| AppMoon must not become a runtime dependency | `archcheck` gains a forbidden-dependency rule when AppMoon has a crate name; until then the rule is documented |
| MoonLn must not select, replace or discover frameworks | No registry, no discovery API, no framework enumeration in the ABI or the loader |
| The developer decides | MoonLn may refuse a call it was not granted; it may not choose a provider |

### 8.3 What MoonLn owes AppMoon

Three things, all of which already exist or are already designed, and nothing more:

| Obligation | State |
| --- | --- |
| Opaque host handles, so a foreign object can be passed between participants without the runtime understanding it | Designed (architecture spec §6.2, §6.3); the ABI has handles for modules only (`AL-13`) |
| Capability namespacing, so a framework can expose and consume services under a stable name | Designed (§10); not implemented |
| A stable ABI to sit on | Implemented |

Any descriptor format — components, properties, events, capability manifests —
belongs to AppMoon. If MoonLn defined one, MoonLn would be a component model, which
contradicts neutrality (`C-06`) and the boundary in §8.2.

### 8.4 The naming problem

The repository has **MoonApp** (the application framework) and the brief adds
**AppMoon** (the interop pillar). They are different things with the same two words
in the other order. At the baseline commit AppMoon appeared in no document, no
glossary entry and no requirement; this change records it in the register, the
glossary and ADR-0019, which is the documentation half of the fix. Left unrecorded,
this is how a reader concludes they are the same pillar, and how a package name gets
chosen twice (`AL-14`, `R-19`).

## 9. Compatibility matrix

Legend: `●` implemented and tested, `◐` designed or specified with no
implementation, `○` absent and not even designed, `–` not that consumer's concern.
A cell describes what the *runtime* provides the consumer, not the consumer's own
maturity, and a `◐` means "a document states the contract" — never "code exists".

| Runtime capability | Luna Script | Derivative A | Derivative B | .NetMoon | Moon Tool | PlayGame | MoonApp | AppMoon |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Load and verify a module | ● | ● | ● | ● | ● | ● | ● | – |
| Run a module, read one `i64` | ● | ● | ● | ● | ● | ● | ● | – |
| Entry point with parameters | ○ | ○ | ○ | ○ | – | ○ | ○ | – |
| Control flow | ○ | ○ | ○ | – | – | ○ | ○ | – |
| Calls and frames | ○ | ○ | ○ | – | – | ○ | ○ | – |
| Types beyond `i64` | ○ | ○ | ○ | ○ | ○ | ○ | ○ | – |
| Strings, arrays, records | ○ | ○ | ○ | ○ | – | ○ | ○ | – |
| Managed heap and GC | ○ | ○ | – | ○ | – | ○ | ○ | – |
| Linear memory, no GC | – | – | ○ | – | – | ○ | – | – |
| Exceptions or trap propagation to guest | ○ | ○ | ○ | ○ | – | ○ | ○ | – |
| Imports, exports, linking | ○ | ○ | ○ | ○ | ◐ | ○ | ○ | – |
| Manifest and capability declarations | ○ | ○ | ○ | ○ | ◐ | ○ | ○ | – |
| Host calls through capabilities | ○ | ○ | ○ | ○ | – | ○ | ○ | ◐ |
| Object and foreign handles in the ABI | ○ | ○ | ○ | ○ | – | ○ | – | ◐ |
| Source maps and debug info | ○ | ○ | ○ | – | ○ | – | – | – |
| Deterministic mode | ○ | ○ | ○ | – | – | ○ | ○ | – |
| Tasks and scheduler | ○ | ○ | ○ | – | – | ○ | ○ | – |
| AOT | ○ | ○ | ○ | – | – | ○ | ○ | – |
| Stable ABI with version negotiation | ● | ● | ● | ● | ● | ● | ● | ● |
| Diagnostics with an IR offset | ● | ● | ● | ● | ● | ● | ● | – |
| Step budget and poisoning | ● | ● | ● | ● | – | ● | ● | – |

Two rows are worth reading twice. **"Object and foreign handles" is `◐` for
AppMoon and `○` for everything else**: the handle model is designed as the only way
to name an object, but the ABI exposes handles for modules only, so the one consumer
that most needs foreign handles has a design and no implementation. **"Host calls"
is `◐` for AppMoon** because capability namespacing is the only designed mechanism,
and it is exactly the mechanism AppMoon would sit on.

## 10. Gap register

Severity: **S1** blocks Luna Script's first real program, **S2** blocks a stated
goal, **S3** degrades a quality attribute. Owner: which project must act.

| ID | Gap | Evidence | Owner | Severity |
| --- | --- | --- | --- | --- |
| `AL-01` | No value types beyond `i64` | `moir.rs`; one opcode carries a value | MoIR spec + MoonLn runtime | S1 |
| `AL-02` | No control flow: a module is a straight line | `verify.rs` rule 4; no branch opcode | MoIR spec + MoonLn runtime | S1 |
| `AL-03` | No calls, frames or recursion | `interp.rs`; no call stack | MoIR spec + MoonLn runtime | S1 |
| `AL-04` | No heap, objects, GC or aggregates | `moir.rs`; `architecture spec §7` is a contract with no implementation | MoonLn runtime | S1 |
| `AL-05` | No imports, exports or linking | no section table; `MISSING_DEP` never emitted | MoIR spec + MoonLn runtime | S1 |
| `AL-06` | No manifest, capabilities or grants | `CAPABILITY_DENIED`, `UNKNOWN_CAPABILITY` never emitted | MoonLn runtime + MoIR spec | S1 |
| `AL-07` | No host calls, so a program cannot observe anything | `luna-script-bootstrap §3` item 8 | MoonLn runtime | S1 |
| `AL-08` | Diagnostics carry an IR offset, not a source span | `moonln_context_diagnostic`; no debug section | MoIR spec + MoonLn runtime + compiler | S2 |
| `AL-09` | MoIR v0 has no extension mechanism: `flags` must be 0, unknown opcodes are rejected, there are no sections | `moir.rs` decode | MoIR spec | S1 (before v1 freeze) |
| `AL-10` | No machine-readable IR schema; the contract is prose and Markdown tables | [conformance](../02-interop/moir-v0-conformance.md) is a table for humans | MoIR spec + interop tooling | S2 |
| `AL-11` | No memory-model choice, so a lower-level derivative cannot exist | no memory at all; `C-30`, `C-31` | MoIR spec + MoonLn runtime | S1 (before v1 freeze) |
| `AL-12` | `moonln_module_run` takes no arguments and returns one `i64`; there is no way to call an export | `moonln.h` | MoonLn runtime (ABI) | S1 |
| `AL-13` | No object, string or callback surface in the ABI; handles name modules only | `moonln.h` | MoonLn runtime (ABI) | S2 |
| `AL-14` | AppMoon was absent from the requirements register, glossary and architecture | `grep AppMoon` found nothing at the baseline commit. This change closes the documentation half (`C-26`, `C-27`, glossary, ADR-0019); the naming and hosting decision remains (`O-18`) | AppMoon + this repository's documents | S2 |
| `AL-15` | The derivative document defines only Luna-compatible derivatives; no Class B contract | derivative §2 | Derivative architecture + Luna Script project | S2 |
| `AL-16` | No per-module compatibility metadata (edition, profile, dialect, features) | no manifest | MoonLn runtime + compiler | S2 |
| `AL-17` | No tasks or scheduler inside a Context | `context.rs`; no task type | MoonLn runtime | S2 |
| `AL-18` | No guest-level exception or unwinding mechanism | trap taxonomy only | MoIR spec + MoonLn runtime | S2 |
| `AL-19` | Determinism is unspecified at IR level (float semantics, container iteration order) | no decision; `A-03` | MoIR spec + Luna Script | S2 |
| `AL-20` | No compiler-facing Rust crate: encoder and verifier are in `moonln-core` (Tier 3, internal); the planned `moonln-code` does not exist | `crates/`, component boundaries §2.3 | MoonLn runtime | S3 |
| `AL-21` | Six status codes are declared and unreachable | `grep` over `crates/` | MoonLn runtime | S3 |

`AL-09`, `AL-11` and `AL-21` are the three that are cheap now and expensive later.
The rest are work, not traps.

## 11. Proposed runtime improvements

Ordered by dependency, not preference. Each names the gap it closes and whether it
is reversible.

| # | Improvement | Closes | Reversible? |
| --- | --- | --- | --- |
| 1 | Decide the value representation (`O-03`) and the collector (`O-04`) | `AL-01`, `AL-04` | Reversible only before a heap exists — hence first |
| 2 | Write the MoIR v1 specification with a section table and declared features | `AL-09`, `AL-10`, `AL-16` | Irreversible once modules exist: version is the escape hatch |
| 3 | Declare the memory model per module (`managed` or `linear`) | `AL-11` | Irreversible once v1 ships |
| 4 | Add structured control flow and calls to v1 | `AL-02`, `AL-03`, `AL-12` | Irreversible once shipped |
| 5 | Extract `moonln-code` as the compiler-facing crate: IR, encoder, verifier, metadata | `AL-20` | Reversible; it is a move, not a redesign |
| 6 | Publish the IR schema as a machine-readable artefact generated from the spec and diffed in CI | `AL-10` | Reversible |
| 7 | Loader, container and manifest (`ADR-0005`) | `AL-05`, `AL-16` | Reversible until modules are published |
| 8 | Intrinsic catalogue v0 (`ADR-0007`) | `AL-07` | Additive |
| 9 | Heap and GC (`ADR-0003`) | `AL-04` | Irreversible once objects exist |
| 10 | Capability model and grants (`ADR-0006`) | `AL-06`, `AL-21` | Additive |
| 11 | Object and callback surface in the ABI | `AL-13` | Additive within ABI major |
| 12 | Source maps and debug section (`ADR-0010`) | `AL-08` | Additive |
| 13 | Determinism policy (`ADR-0009`) | `AL-19` | Additive, but only if decided before code depends on it |
| 14 | Scheduler and tasks | `AL-17` | Additive |
| 15 | Class B derivative contract and per-class conformance levels | `AL-15` | Additive |
| 16 | AppMoon boundary record: register, glossary, `archcheck` rule | `AL-14` | Additive |

Two improvements are deliberately absent: a JIT and a second execution engine.
Neither is justified by anything in this audit, and both would add a differential
testing obligation to a runtime that has one engine and no workload to measure
(`ADR-0002`, `R-04`).

## 12. Proposed ADRs

Three decisions cannot be deferred, because each changes what a valid module is and
therefore cannot be retrofitted after v1 ships. They are written as Proposed and
await the owner; none is accepted by this audit.

| ADR | Decision | Why now | If not decided |
| --- | --- | --- | --- |
| [ADR-0017](../03-decisions/ADR-0017-moir-evolution.md) | MoIR evolution: one version per incompatible change, a section table for additive metadata, declared feature bits, a reserved opcode space, a machine-readable schema | v0's `flags` must be 0 and unknown opcodes are rejected, so there is no way to add anything without a new version | Every future addition is a version bump; compiler authors guess; derivatives fork |
| [ADR-0018](../03-decisions/ADR-0018-module-memory-models.md) | A module declares `managed` or `linear`; the runtime provides both; a module may not mix | The brief forbids imposing Luna's memory model on derivatives, and v1 is where the model gets frozen | Lower-level derivatives cannot exist on MoonLn without a fork |
| [ADR-0019](../03-decisions/ADR-0019-appmoon-boundary.md) | AppMoon is host-side; MoonLn exposes only handles, capability names and the ABI; no component model, no discovery | A new pillar with an explicit "must not become a dependency" constraint needs a written boundary before someone adds a crate | Scope creep into the core, and a naming collision with MoonApp |

## 13. Migration and implementation priorities

This is the [best route](../04-roadmap/best-route.md) re-computed with the brief as
an input. The ordering rule is unchanged: a step starts only when what it depends on
is *settled*.

| Priority | Work | Why here | Depends on |
| --- | --- | --- | --- |
| 1 | Accept or revise the four implemented ADRs (0004, 0014, 0015, 0001) | Converts facts into commitments; no code | Owner |
| 2 | Decide `O-03` and `O-04`, with the ARM64 and churn measurements | Everything in v1 sits on the value representation | Owner + evidence |
| 3 | Accept or revise ADR-0017, ADR-0018, ADR-0019 | Each changes what a valid v1 module is | Owner |
| 4 | MoIR v1 specification with sections, features, memory model and control flow | The Luna Script back end needs a stable target; the spec is the contract | 2, 3 |
| 5 | `moonln-code` extraction plus the machine-readable schema | Gives the Rust compiler a crate to depend on instead of Tier-3 internals | 4 |
| 6 | Container, manifest and loader (`ADR-0005`) | Runs in parallel; blocked only by a document | — |
| 7 | v1 interpreter slice: types, control flow, calls, linear memory | The first program with a function and a loop | 4, 5 |
| 8 | Intrinsic catalogue v0 and capability model | The first observable program | 6, 7 |
| 9 | Heap and GC | The first Luna Script program at its target level | 2, 7 |
| 10 | AOT, determinism, debug info, scheduler | Parity, PlayGame, Moon Tool | 9 |
| 11 | Class B contract and AppMoon boundary records | Enables derivatives and the interop pillar without touching the core | 3 |

The change from the previous route is in the ordering of steps 4 and 6: the brief
makes a *stable IR target* the compiler's first dependency, so the v1 specification
moves ahead of the loader lane. Nothing else moves.

## 14. Decisions needed from the owner

| # | Decision | Blocks |
| --- | --- | --- |
| 1 | Accept or revise ADR-0004, ADR-0014, ADR-0015, ADR-0001 | Phase 1 exit |
| 2 | `O-03` value representation and `O-04` collector, with the ARM64 and churn evidence | The entire v1 spine |
| 3 | ADR-0017, ADR-0018, ADR-0019 | MoIR v1 freeze |
| 4 | Whether Class B derivatives are in scope for 1.0, or a later phase | `AL-11`, `AL-15` priority |
| 5 | AppMoon's home: separate repository, and its name versus MoonApp | `AL-14` |

## 15. What this audit did not do

* No source, IR, ABI or format change: `crates/`, `ffi/` and `bindings/` are
  untouched, so the 176 + 10 + 138 + 264 tests describe the same code as before.
* No ADR was accepted, revised or renumbered.
* No new runtime capability was implemented or claimed.
* No claim is made that a planned operation exists. Every "absent" row above is
  backed by a file that does not contain the construct.
* The audit does not decide anything in §14. It presents evidence and a proposed
  order; the owner decides.
