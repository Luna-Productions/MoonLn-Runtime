# Luna Script Integration Strategy

Luna Script is the primary language of the ecosystem and must have deep, native
integration with MoonLn (`C-05`). This document defines what "native" means
concretely, what each side owns, and how the contract is versioned.

It deliberately does **not** specify Luna Script's syntax, type system or
standard library. Those belong to the Luna Script project, and this repository
must not invent them (`C-19`, `D-03`).

This document describes the *target* contract. For what is already in place, what
the runtime still owes, and what the language project can start on today, read
[Luna Script bootstrap](luna-script-bootstrap.md) — it is the checklist that
decides when compiler work can begin.

## 1. What "first-class" means

A language is first-class in a runtime when it does not have to pretend to be a
foreign caller. Concretely, Luna Script gets:

| Capability | What other languages get instead |
| --- | --- |
| Direct emission of MoIR, the runtime's own representation | C ABI calls, or an interop bridge |
| Intrinsics resolved by the verifier and compiled inline | Function calls through a capability provider |
| Native object layout for its types, chosen by the compiler with runtime cooperation | Handle-based access to opaque objects |
| Precise stack maps and safepoints emitted by its compiler | Conservative rooting or explicit pinning at boundaries |
| Source-level debug information mapped through IR | Symbol-level debugging only |
| Deterministic scheduling and GC modes | Best-effort only |
| Compile-time specialisation hooks (monomorphisation, constant folding across the boundary) | Runtime dispatch |
| Structured error/trap propagation with source locations | Error codes at the boundary |

This asymmetry is intentional and is not a violation of `C-06`: the runtime's
*internals* stay language-neutral, while the *integration depth* differs. Any
capability that another language could also use through a documented interface
is fair game to generalise later; nothing in the runtime is private to Luna
Script by design.

## 2. Ownership split

| Artifact | Luna Script project | MoonLn |
| --- | --- | --- |
| Grammar, parser, AST | Owns | — |
| Name resolution, type checking | Owns | — |
| Lowering to MoIR | Owns | — |
| MoIR definition, binary encoding, verifier | Joint review | Owns |
| Intrinsic catalogue (names, signatures, semantics) | Proposes | Owns and versions |
| Runtime object model (layout of arrays, records, closures) | Requests | Owns |
| Standard library | Owns | — |
| Capability declarations in manifests | Emits | Validates |
| Debug info emission | Emits | Consumes |
| Language conformance suite | Owns | Runs in CI |
| ABI and module format | — | Owns |

`[RECOMMENDED]` MoIR changes require review from both projects. The verifier is
the arbiter: if the compiler emits IR the verifier rejects, the compiler is at
fault — this keeps the boundary one-directional and testable.

## 3. The compilation contract

```
Luna source → (front-end: owned by Luna Script) → MoIR → [MoonLn] verify → load → execute
```

`[CONFIRMED C-28, C-29]` The compiler is a Rust program and its back end emits
MoIR; Luna Script's target level is comparable to C# or Kotlin. Neither statement
puts Rust or a language model in the runtime: Rust is the compiler's implementation
language, MoIR is the boundary, and the runtime keeps executing bytes it did not
produce. Two consequences are recorded rather than assumed. First, a Rust compiler
may want a Rust IR crate to emit against; the encoder and verifier live in
`moonln-core`, which the ABI policy classes as internal, so the planned
`moonln-code` crate is the crate a compiler should depend on when it exists
([alignment audit §6](../00-audit/architectural-alignment-audit.md#6-luna-script-integration-requirements)).
Second, the target level fixes a feature floor for MoIR v1 — managed objects,
control flow, calls and exceptions — which is why those are requirements rather than
nice-to-haves.

The front-end must deliver, for every module:

| Deliverable | Why the runtime needs it |
| --- | --- |
| Typed, fully resolved IR (no late name lookup) | Verification and linking are static. |
| Stack maps at every safepoint | Precise GC (`A-02`). |
| Type descriptors with GC layout (pointer offsets) | Collector cannot guess. |
| Declared capabilities | Deny-by-default security. |
| Declared intrinsics from the approved catalogue | Verifier rejects unknown intrinsics. |
| Source map (IR offset → file/line/column) | Traps and debugging. |
| Export signatures | Call protocol and ABI validation. |
| Language edition and profile metadata | Compatibility checks. |

The runtime guarantees in return:

| Guarantee | Meaning |
| --- | --- |
| Verification before execution, always | A module either verifies or does not run. |
| Defined traps | Every failure is an error with a location, never undefined behaviour. |
| No hidden allocation | Allocation happens only where IR says it does. |
| No hidden calls | The runtime never invokes guest code except where IR says so (finalisers excluded, and they are opt-in). |
| Stable intrinsic semantics within a major version | Recompilation is not needed for patch upgrades. |
| Identical observable behaviour across engines | Interpreter and AOT are differentially tested. |

## 4. Integration surfaces

### 4.1 Intrinsics

An intrinsic is a runtime operation the compiler may emit directly: allocation,
bounds-checked array access, string comparison, hashing, atomic operations,
float conversions, capability calls, panic.

| Property | Rule |
| --- | --- |
| Naming | `moonln.<category>.<operation>`, e.g. `moonln.mem.alloc`, `moonln.cap.call` |
| Versioning | Catalogue versioned with the IR; semantics frozen within a major version |
| Verification | The verifier checks arity, types and effect annotations |
| Lowering | Interpreter implements them; AOT may inline them; JIT may replace them |
| Discovery | The catalogue is published as a machine-readable document consumed by the compiler |

Intrinsics are the mechanism that makes "native integration" real: Luna Script
does not pay an FFI cost for language primitives.

### 4.2 Object model cooperation

`[OPEN O-05]` Luna Script's type system is not yet known here, so the runtime
defines *mechanisms*, not a class model:

* Type descriptors describe field layout, pointer offsets, size and alignment.
* Records, tuples and arrays have fixed layouts selected by the compiler.
* Closures are a code pointer plus an environment object.
* Whatever higher-level constructs the language has (classes, traits, enums,
  generics) are lowered to these mechanisms by the front-end.
* Monomorphisation, if used, happens in the front-end; the runtime does not
  perform generic instantiation.

### 4.3 GC and engine cooperation

* Safepoints are declared in IR, not inferred by the engine.
* Write barriers are explicit IR operations; the AOT compiler may elide them only
  when it can prove the target object is young or immutable.
* The interpreter and AOT must produce identical reachability; the differential
  suite includes GC-stress runs to prove it.
* Rooting across a capability call is explicit: the caller's stack map covers it,
  because the call is an IR-level operation.

### 4.4 Errors and traps

The language decides whether errors are values, exceptions or both. The runtime
provides one trap taxonomy (type error, bounds, division by zero, stack
overflow, budget exceeded, capability denied, explicit panic) and a mechanism to
attach source locations. Mapping traps to language-level constructs is the
front-end's job.

### 4.5 Concurrency

The runtime provides thread attachment, safepoints and scheduler primitives; the
language provides the surface syntax (async/await, structured scopes, channels)
and lowers it to tasks. `[OPEN O-05]`

### 4.6 Debugging and profiling

* IR carries source maps; AOT carries DWARF.
* Breakpoints are set on IR offsets and resolved to native addresses by the
  engine.
* Profiling attributes samples to functions using the same mapping.
* The runtime must not change semantics when inspected (only timing).

### 4.7 Hot reload

`[OPEN O-09]` Two levels are possible and must not be conflated:

| Level | Meaning | Complexity |
| --- | --- | --- |
| Function replacement | Swap a function's code; existing activations keep old code | Moderate |
| Module replacement with state migration | Swap a whole module and transform live objects | High |

The runtime's obligation at either level: versioned function identity, safe
invalidation of compiled code, and GC-safe handling of old activations. The
decision of how far to go belongs to the PlayGame/Moon Tool requirements.

## 5. Versioning matrix

Four versions must agree, and the mismatch diagnostics must name all four:

| Version | Owner | Checked |
| --- | --- | --- |
| Language edition | Luna Script | In the manifest; the front-end enforces syntax/semantics |
| MoIR version | MoonLn | At decode; forward-compatible within a major version |
| Runtime ABI hash | MoonLn | At load; mismatched hash → recompile |
| Capability schema version | MoonLn per namespace | At Context creation |

Rule: a runtime patch release never invalidates compiled modules; a MoIR major
bump does, and the loader says so explicitly instead of failing mysteriously.

## 6. What MoonLn must not do

| Forbidden | Why |
| --- | --- |
| Parse or type-check Luna source | `D-03`; would duplicate the compiler and split semantics. |
| Contain Luna-specific syntax knowledge in the verifier | The verifier checks IR invariants, not language rules. |
| Implement standard library behaviour | Library, not runtime. |
| Give Luna Script a private ABI path that no other language can use | Creates a hidden second contract (`D-02`). |
| Assume Luna Script's type system in core data structures | Blocks `C-06` and future languages. |

## 7. Integration milestones

| Milestone | Exit criterion | Phase | State |
| --- | --- | --- | --- |
| Hand-written MoIR runs end to end | A module authored by hand (no compiler) executes and traps correctly | 2 | Done: the internal corpus and the [published conformance suite](moir-v0-conformance.md) execute hand-written images, including every trap v0 defines |
| Intrinsic catalogue v0 published | Machine-readable list, verifier enforcement, interpreter coverage | 2 | Not started: no catalogue exists; blocked on ADR-0007 |
| First Luna Script "hello world" | Compiler emits MoIR for a program the runtime executes | 3 | Not started |
| Conformance suite green | Language spec tests pass on the interpreter | 3 | Not started |
| Source-level debugging works | Breakpoint in Luna source, correct stack and locals | 3 | Not started |
| AOT parity | Differential suite green on interpreter and AOT | 4 | Not started |
| Deterministic mode validated | Replay of a recorded game step produces identical state | 5 | Not started |
| Hot reload validated | Function replacement in a running PlayGame session | 5+ | Not started |

`[CONFIRMED]` "Runs end to end" means, for v0, that a module returns a value the
host reads from the ABI. It does not mean the program can print: v0 has no host
calls, so output is blocked on the capability model (ADR-0006) and the intrinsic
catalogue (ADR-0007), which is why those are the next milestone rather than a
detail of this one.

Until the first milestone, no claim that "Luna Script runs on MoonLn" may appear
in any document or README (`C-19`).
