# Error, Trap and Diagnostic Model

| Field | Value |
| --- | --- |
| Status | Proposal — matches [ADR-0014](../03-decisions/ADR-0014-errors-and-diagnostics.md) |
| Contract | [`ffi/include/moonln.h`](../../ffi/include/moonln.h) |
| Related | `C-03`, `C-07`, `D-02`, [interoperability-design §3](interoperability-design.md), [architecture spec §12](../01-architecture/architecture-specification.md) |

Every failure that crosses the ABI is a value: a 32-bit status code plus a
diagnostic record. Nothing unwinds, nothing throws across the boundary, and no
failure allocates on the error path.

This document defines what each code means, who is expected to fix it, whether
the Context survives it, and how bindings should surface it.

**Implementation state.** Implemented: the codes and their names
(`moonln_status_name`), classification (`moonln_status_class`), the diagnostic
record (`moonln_context_diagnostic`), poisoning after a contained panic, and the
rule that a trap leaves the context usable. Every code and class is exercised from
Rust, C and C# against the real library. Not implemented: the finer-grained trap
kinds listed in §10. The state of each item is tracked in
[implementation status](../00-audit/implementation-status.md).

## 1. Why a model, not just codes

A code alone answers "what failed" but not "should I retry", "can I keep using
this Context" or "is this my bug or the guest's". Those three questions decide
how a host reacts, so they are part of the contract rather than folklore.

The model therefore has three layers:

| Layer | Question it answers | Where it lives |
| --- | --- | --- |
| Status code | What failed, in one of a fixed set of conditions | `moonln_status_t` |
| Failure class | Who is expected to fix it | `moonln_diagnostic_t.failure_class` |
| Diagnostic | Where it failed and what to print | `moonln_diagnostic_t` |

## 2. Failure classes

| Class | Meaning | Deterministic | Retry helps | Typical host reaction |
| --- | --- | --- | --- | --- |
| `MOONLN_CLASS_HOST` | The embedding host called the API wrongly. | yes | no — fix the host | Fail fast in development; log and abort the operation in production. |
| `MOONLN_CLASS_GUEST` | The guest program is invalid or faulted. | yes | no | Report to the guest's author; keep the host alive. |
| `MOONLN_CLASS_ENVIRONMENT` | Quota, policy, cancellation or OS condition. | no | maybe | Back off, raise the quota, or stop the work. |
| `MOONLN_CLASS_RUNTIME` | The runtime itself failed. | no | no — recreate | Destroy the Context, log the diagnostic, file a bug. |

"Deterministic" matters for reproducibility: a guest-class failure must produce
the same code and the same IR offset on every run and every target. If it does
not, the runtime has a bug (`R-03`, `R-15`).

## 3. Status codes

| Code | Value | Class | Meaning | Context after |
| --- | --- | --- | --- | --- |
| `MOONLN_OK` | 0 | — | Success. | unchanged |
| `MOONLN_E_INVALID_ARGUMENT` | 1 | HOST | Null pointer, wrong `struct_size`, `bytes` NULL with a non-zero `len`, malformed UTF-8. | usable, untouched |
| `MOONLN_E_ABI_MISMATCH` | 2 | HOST | Host and runtime disagree on the ABI major version. | not created |
| `MOONLN_E_OUT_OF_MEMORY` | 3 | ENVIRONMENT | Heap quota or the OS refused memory. | usable, under pressure |
| `MOONLN_E_VERIFY` | 4 | GUEST | Module failed verification; it was not loaded. | usable |
| `MOONLN_E_MISSING_DEP` | 5 | GUEST | A declared dependency is absent or incompatible. | usable |
| `MOONLN_E_CAPABILITY_DENIED` | 6 | ENVIRONMENT | The Context lacks the capability the call needs. | usable, no side effect |
| `MOONLN_E_UNKNOWN_CAPABILITY` | 7 | HOST | A grant names a capability this runtime does not provide. | usable, grant rejected |
| `MOONLN_E_TRAP` | 8 | GUEST | The guest faulted at runtime: divide by zero, bounds, null, unreachable, stack overflow, integer overflow. | usable, guest state undefined |
| `MOONLN_E_BUDGET_EXCEEDED` | 9 | ENVIRONMENT | Instruction, time, stack-depth or allocation budget exhausted. | usable, budget must be reset |
| `MOONLN_E_CANCELLED` | 10 | ENVIRONMENT | The host cancelled the operation. | usable |
| `MOONLN_E_PANIC` | 11 | RUNTIME | An internal panic was caught at the boundary. | **poisoned — destroy it** |
| `MOONLN_E_STALE_HANDLE` | 12 | HOST | The handle's generation no longer matches; the object is gone. | usable |

A handle from another Context is *not* in this table, because the runtime cannot
detect it: a handle is `{index, generation}` with no context tag, so the first
module of every Context is `{0, 1}` and a handle carried between Contexts names
whatever occupies that slot there. That is a host error the ABI documents on
`moonln_module_run` rather than a status code, and it is why handles must be kept
with the Context that issued them.

Rules that follow from the table:

* A `HOST` failure never mutates runtime state. Rejecting a bad call must be
  free of side effects, so a host can recover from its own bug.
* A `GUEST` failure leaves the runtime consistent but the guest's data may be
  arbitrary. The host may keep running other modules in the same Context.
* `MOONLN_E_PANIC` is the only code that invalidates the Context. After a panic
  the heap invariants are unknown, so the contract is to destroy the Context
  rather than to attempt recovery. This is what makes "contained" meaningful:
  the process survives, the Context does not.
* `MOONLN_E_STALE_HANDLE` exists so that use-after-free is a diagnostic rather
  than memory corruption (`R-03`).

Codes are **append-only**. A released value is never reused or renumbered; new
conditions get new numbers (`ADR-0004` A11). The header asserts the current
values at compile time so a renumbering cannot ship.

## 4. Diagnostics

```c
typedef struct moonln_diagnostic {
  uint32_t struct_size;    /* set by the caller */
  moonln_status_t code;    /* repeats the returned status */
  uint32_t failure_class;  /* MOONLN_CLASS_* */
  uint32_t line;           /* 0 when unknown */
  uint32_t column;         /* 0 when unknown */
  uint32_t message_len;    /* bytes of UTF-8 in message */
  uint64_t ir_offset;      /* 0 when unknown */
  char message[512];
} moonln_diagnostic_t;
```

Semantics:

| Property | Rule |
| --- | --- |
| Storage | Caller-owned, fixed size (544 bytes). The runtime copies into it; the host may keep it forever. |
| Lifetime | None. No pointer into runtime memory, so no dangling diagnostic. |
| Allocation | None. Producing a diagnostic must not allocate, or an out-of-memory error could not be reported. |
| Population | Written only when a Context operation fails. A successful call does not clear it. |
| Ownership of truth | The last failure on that Context wins; there is no history. |
| Thread affinity | `context-affine`: the diagnostic belongs to the Context, so concurrent failures on one Context would race. Hosts that share a Context must serialise calls, as they already must. |
| Truncation | A message longer than 512 bytes is cut at a UTF-8 boundary and `message_len` equals the capacity. Truncation is never silent about its length. |
| Encoding | UTF-8, **not** NUL-terminated. `message_len` is the length; treating it as a C string is a host bug. |

The message is written for a human reading a log: it names the operation, the
offending value where it is safe to print, and the guest source location when
one exists. It is not a machine-readable format; use `code` and `ir_offset` for
that.

## 5. Traps

A trap is a guest fault detected by the runtime at a defined point. Traps are
values, not exceptions:

| Trap | Detected by | Code |
| --- | --- | --- |
| Division by zero | VM / AOT inserted check | `MOONLN_E_TRAP` |
| Array or slice bounds | Bounds check | `MOONLN_E_TRAP` |
| Null or invalid reference | Type check | `MOONLN_E_TRAP` |
| Integer overflow (checked arithmetic) | Overflow check | `MOONLN_E_TRAP` |
| `unreachable` / invalid cast | Verifier or runtime check | `MOONLN_E_TRAP` |
| Stack depth exceeded | Frame guard | `MOONLN_E_TRAP` |

Guarantees:

* A trap unwinds only to the ABI entry point. It never crosses into C or .NET.
* A trap is deterministic: same module, same inputs, same `ir_offset`.
* A trap does not abort the process and does not corrupt the runtime.
* A trap carries the `ir_offset` of the faulting instruction, so the host can
  symbolise it with the module's debug information ([spec §14](../01-architecture/architecture-specification.md)).

Traps are deliberately **not** catchable inside the guest in v1. Guest-level
error handling belongs to Luna Script's own semantics, which compile to
explicit error values — not to host exceptions. `[OPEN O-05]`

## 6. Panics

A panic means the runtime found an invariant it cannot maintain: an indexing
bug, an arithmetic overflow in runtime code, a broken lock. It is always a
runtime defect.

| Rule | Mechanism |
| --- | --- |
| Never unwinds into the host | `catch_unwind` at every `extern "C"` entry (`ADR-0004` A5). |
| Never aborts the host process | The panic payload is discarded; the code is returned. |
| Always `MOONLN_E_PANIC` | No other code may represent a caught panic. |
| Context is poisoned | The host must destroy it; the ABI offers no "reset". Every entry point that touches guest state returns `MOONLN_E_PANIC` from then on, enforced at one choke point in `moonln-abi` rather than per function. Two calls remain legal: `moonln_context_diagnostic`, so the host can read why, and `moonln_context_destroy`. |
| Reportable | The diagnostic carries the operation name and, in debug builds, the panic message. |
| Not cleared by success | The diagnostic records the most recent failure; a later successful call leaves it alone, so a host reads it immediately after the call that failed rather than at the end of a session. |

A host that ignores `MOONLN_E_PANIC` and keeps calling into the poisoned Context
gets `MOONLN_E_PANIC` back rather than undefined behaviour: the check is made before
the Context is touched. The context is still dead — the refusal protects the host from
the consequence of its mistake, not the Context from the panic that caused it.

## 7. Budgets and cancellation

`MOONLN_E_BUDGET_EXCEEDED` and `MOONLN_E_CANCELLED` both stop execution, and they
are deliberately distinct:

| Situation | Code | Why not the other |
| --- | --- | --- |
| Instruction, time, stack or allocation quota hit | `MOONLN_E_BUDGET_EXCEEDED` | It is the guest's cost that exceeded the allowance, not the host's decision. |
| Host asked to stop (shutdown, deadline, user cancel) | `MOONLN_E_CANCELLED` | The guest did nothing wrong; retrying with the same input may succeed. |

Both discard partial results, both leave the Context usable, and both require the
host to reset the budget before the next call. Neither is retryable without a
change of conditions, so bindings must not auto-retry them.

## 8. Mapping to host languages

### C

```c
moonln_diagnostic_t diag = {0};
diag.struct_size = (uint32_t)sizeof diag;

moonln_status_t st = moonln_module_load(ctx, bytes, &opts, &module);
if (st != MOONLN_OK) {
  moonln_last_diagnostic(ctx, &diag);
  fprintf(stderr, "%s: %.*s\n", moonln_status_name(st),
          (int)diag.message_len, diag.message);
}
```

The code is the control flow; the diagnostic is for humans. Neither is optional
in a correct host: a bare `if (st)` loses the reason.

The symbol is `moonln_context_diagnostic`, and it is available: the caller sets
`struct_size` before the call, and a larger struct is accepted so that a host
built against an older minor version keeps working.

### Rust

```rust
pub enum MoonLnError {
    InvalidArgument,
    AbiMismatch,
    OutOfMemory,
    Verify,
    MissingDependency,
    CapabilityDenied,
    UnknownCapability,
    Trap,
    BudgetExceeded,
    Cancelled,
    Panic,
    StaleHandle,
    #[non_exhaustive]
    Other(moonln_status_t),
}
```

`Result<T, MoonLnError>` at the Rust surface, with the `Diagnostic` attached to
the error value. The enum is `#[non_exhaustive]` so a newer runtime can add a
code without breaking a compiled host.

### .NET

One exception type per code, all deriving from `MoonLnException`, which carries
`Code`, `FailureClass` and `Diagnostic`:

| Code | .NET exception |
| --- | --- |
| `MOONLN_E_INVALID_ARGUMENT` | `MoonLnArgumentException` |
| `MOONLN_E_ABI_MISMATCH` | `MoonLnAbiMismatchException` |
| `MOONLN_E_OUT_OF_MEMORY` | `MoonLnOutOfMemoryException` |
| `MOONLN_E_VERIFY` | `MoonLnVerificationException` |
| `MOONLN_E_MISSING_DEP` | `MoonLnMissingDependencyException` |
| `MOONLN_E_CAPABILITY_DENIED` | `MoonLnCapabilityException` |
| `MOONLN_E_UNKNOWN_CAPABILITY` | `MoonLnUnknownCapabilityException` |
| `MOONLN_E_TRAP` | `MoonLnTrapException` |
| `MOONLN_E_BUDGET_EXCEEDED` | `MoonLnBudgetException` |
| `MOONLN_E_CANCELLED` | `MoonLnOperationCancelledException` |
| `MOONLN_E_PANIC` | `MoonLnPanicException` |
| `MOONLN_E_STALE_HANDLE` | `MoonLnStaleHandleException` |

These are proposed names, not an implemented API; .NetMoon owns the final
surface (`O-10`).

## 9. Rules for binding authors

1. **Preserve the code.** A binding may add context, never replace the code with
   a generic exception. Losing the code makes production incidents undiagnosable.
2. **Attach the diagnostic.** The message, `ir_offset` and location are the only
   actionable part of a guest failure.
3. **Do not retry `HOST` or `GUEST` failures.** They are deterministic; a retry
   loop turns a bug into a hang.
4. **Do not retry `MOONLN_E_PANIC` on the same Context.** Destroy it first.
5. **Do not translate a trap into a language-level exception that a guest can
   catch.** Traps end the guest call; guest-level error handling is a language
   feature.
6. **Do not string-match the message.** Match the code.

## 10. Open questions

| Question | Why it matters | Where it closes |
| --- | --- | --- |
| Should traps carry a guest stack trace through the ABI, or should the host symbolise from `ir_offset` alone? (`O-15`) | A trace is much easier to read; copying frames on every trap costs time and memory on the failure path. | Phase 3, with the debugger work |
| Should diagnostics support a cause chain (a load failure caused by a verify failure caused by a missing dep)? | Multi-stage failures currently collapse to one code. | Phase 2, with the loader |
| Should `MOONLN_E_BUDGET_EXCEEDED` carry the consumed amount? | Operators want to know how far over the limit the guest went. | Phase 2, with the budget service |
| Are trap codes fine-grained enough? One `MOONLN_E_TRAP` code plus a message may be too coarse for programmatic handling. | Determines whether the code set grows or the diagnostic gains a trap kind field. | Phase 2, with the VM |
