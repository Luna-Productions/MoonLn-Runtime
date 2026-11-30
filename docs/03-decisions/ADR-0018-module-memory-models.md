# ADR-0018 — Module memory models: managed and linear

| Field | Value |
| --- | --- |
| Status | Proposed |
| Date | 2026-11-30 |
| Decision owners | Project owner (runtime lead advises) |
| Related | `C-06`, `C-09`, `C-30`, `C-31`, `D-05`, `O-03`, `O-04`, `O-16`, `AL-11`, [ADR-0003](ADR-0003-memory-management.md), [alignment audit §7](../00-audit/architectural-alignment-audit.md) |

## 1. Context

The brief states that derivatives are specialised languages that may sit at a
different abstraction level, may target external ecosystems, and must not inherit
Luna Script's semantics or memory model (`C-30`, `C-31`). Luna Script itself
targets a managed, C#/Kotlin-level model (`C-29`), so the managed heap is a
requirement for the primary language.

Today there is no memory model at all. MoIR v0 has no allocation, no load or store,
no heap and no references, so the question has never had to be answered. It becomes
unavoidable in v1, because the first reference-bearing instruction freezes the
answer: either every module that has memory uses the managed heap, or the format
can express more than one model.

The existing [memory management contract](../01-architecture/architecture-specification.md#7-memory-management-contract)
and [ADR-0003](ADR-0003-memory-management.md) describe the managed collector in
detail and say nothing about modules that do not want one. The
[derivative architecture](../02-interop/derivative-language-architecture.md)
assumes Luna compatibility, so it also assumes the managed model. Neither document
is wrong; both are incomplete against the new brief.

## 2. Decision

1. **Every module declares its memory model** in a required section: `managed` or
   `linear`. There is no default and no inference; a module without a declaration
   is rejected.
2. **`managed` modules** use the Context heap, references, type descriptors, stack
   maps at safepoints and write barriers. This is the model Luna Script and any
   Class A derivative use.
3. **`linear` modules** get one bounds-checked linear memory per instance, integer
   addresses, `load`/`store` with alignment and range rules, and **no managed
   references and no collector obligations**. They may allocate inside their own
   memory by whatever scheme their compiler chooses; the runtime does not manage it.
4. **A module may not mix models.** A `managed` module cannot hold a raw linear
   address; a `linear` module cannot hold a managed reference. Crossing the boundary
   happens through copied values or through handles, never through shared pointers.
5. **One Context may host both kinds.** A `managed` module may import from a
   `linear` module through an interface whose signature contains only copied values
   and handles; the verifier enforces that rule at link time.
6. **The collector never sees `linear` modules.** Their memory is not scanned, is
   not a GC root and cannot contain a reference the collector must trace. This is
   what makes the second model cheap: it removes work from the GC rather than adding
   a second allocator inside it.

## 3. Rationale

The alternative — one managed model for everyone — is simpler and is what most
managed runtimes do. It is refused here for a reason that comes from the brief
rather than from taste: a derivative that mirrors Rust, C++ or JavaScript is
expected to exist (`C-30`), and forcing it to allocate in a tracing heap would make
its semantics and its interop story diverge from the ecosystem it mirrors. The
runtime would then be the reason the derivative is slow or wrong, which is the
opposite of `C-03`.

The alternative — a per-module custom allocator supplied by the host — is refused
because it makes memory behaviour unverifiable: the verifier cannot reason about an
allocator it does not know, and the ABI would grow a callback surface whose safety
rules are the host's problem.

Declaring the model rather than inferring it keeps the verifier honest. An inferred
model is a guess about intent; a declared one is a checkable claim, and a mismatch
between the claim and the instructions is a rejection with a precise message —
exactly the pattern v0 already uses for the stack and for `ret`.

Point 6 is the reason this decision is affordable. `linear` modules are not a
second garbage-collected world; they are memory the collector is told to ignore.
The cost is a second set of memory instructions and their verification, not a second
collector.

## 4. Consequences

**Positive.**

* A lower-level derivative can exist on MoonLn without a fork, which is what
  `C-31` requires.
* The GC's root set stays precise and small: `linear` memory is never scanned.
* The two models are testable independently, and a `linear` module can be fuzzed
  without a collector in the loop.
* Interop between the two is explicit and verifier-checked rather than accidental.

**Negative.**

* The instruction set and the verifier grow by a memory-operand family with its own
  rules (alignment, range, provenance), which is the largest single addition after
  calls.
* Two conformance corpora exist for memory, and the differential test matrix
  doubles for anything that touches memory.
* `linear` modules lose the runtime's memory safety guarantees for their own
  memory; the runtime guarantees bounds and isolation, not type safety inside the
  module. That is a deliberate trade and must be stated in the security model.
* A `linear` module cannot use managed intrinsics, so the intrinsic catalogue must
  be partitioned by model, and a mistake there is a verifier bug rather than a
  compile error.

**Neutral.**

* Luna Script is unaffected: it is a `managed` module and sees the model it
  expects.
* The ABI gains no function. A host that wants to read a `linear` module's memory
  does so through the module's exports, not through a pointer.

## 5. Rejected alternatives

| Alternative | Why it lost |
| --- | --- |
| Managed only | Makes the runtime the reason a Rust/C++-flavoured derivative cannot exist; contradicts `C-30` and `C-31` |
| Linear only | Luna Script's target level (`C-29`) requires a managed heap; the primary language would be second class |
| Per-module host allocator | Unverifiable memory behaviour; a callback surface with host-defined safety rules; grows the ABI |
| Two runtimes, one per model | Fragmentation, the failure `C-02` and `D-04` exist to prevent |
| Model inferred from the first memory instruction | A guess about intent; a mismatch becomes a runtime fault instead of a rejection |
| Linear memory as a capability rather than an IR feature | Every load and store would become a host call, which is slower and unverifiable at compile time |

## 6. Enforcement or validation

| Rule | Mechanism |
| --- | --- |
| 1 | A module without a memory-model section is rejected; a vector exists for it |
| 2, 3 | One conformance corpus per model; the interpreter runs both from the same dispatch loop |
| 4 | The verifier rejects a reference instruction in a `linear` module and a raw address in a `managed` one, with a distinct message for each |
| 5 | Link-time signature check: a cross-model import may carry only copied values and handles |
| 6 | A stress test that runs a `linear` module with the collector forced on every managed allocation and asserts the `linear` memory is never traced |

The `linear` model is not novel: it is the same shape as a WebAssembly memory,
which is a deliberate choice — it is well understood, it maps onto every target, and
it gives a derivative a familiar foundation.

## 7. Open questions

| Question | Owner | When |
| --- | --- | --- |
| Is `linear` memory 32-bit or 64-bit addressed, and is there a maximum size? | MoonLn | v1 specification |
| Does a `linear` module get bounds checks by default with an opt-out, or are checks mandatory? | MoonLn + security review | v1 specification |
| May a `managed` module hold a handle to a `linear` module's exported object? | MoonLn | v1 specification |
| Is the memory model recorded in the manifest, the IR section, or both? | MoonLn + Moon Tool | `ADR-0005` |
| Does a Class B derivative with its own GC (a JavaScript-flavoured one) use `managed` with its own allocator, or is that out of scope for v1? | Project owner | after `O-05` |
