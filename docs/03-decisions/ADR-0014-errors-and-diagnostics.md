# ADR-0014 — Errors, Traps and Diagnostics at the Boundary

| Field | Value |
| --- | --- |
| Status | **Proposed** |
| Date | 2026-11-29 |
| Decision owners | Runtime lead |
| Related | `C-03`, `D-02`, [ADR-0004](ADR-0004-c-abi-boundary.md), [error model](../02-interop/error-model.md), [`moonln.h`](../../ffi/include/moonln.h) |

## 1. Context

ADR-0004 fixed *that* failures cross the boundary as a status code plus a
diagnostic, but not what the codes mean, what a host may do after each one, or
how traps and panics differ. Without that, four consumers would each invent
their own interpretation:

* .NetMoon, which must map codes to exceptions without losing information;
* Moon Tool, which must print a diagnostic a developer can act on;
* Moon PlayGame, which must keep a game running when a mod faults;
* the conformance suite, which must assert that every documented code is
  reachable.

Three failure sources also had to be separated, because they demand opposite
reactions: a host bug must fail loudly, a guest fault must not kill the host, and
a runtime panic must not be trusted at all.

## 2. Decision

1. **Every failure is a value.** A `moonln_status_t` return code plus a
   caller-owned `moonln_diagnostic_t`. No exception, no longjmp, no unwinding
   crosses the boundary.
2. **Every failure carries a class** (`MOONLN_CLASS_HOST`, `_GUEST`,
   `_ENVIRONMENT`, `_RUNTIME`) that says who must fix it and whether retrying is
   meaningful.
3. **The diagnostic is a fixed-size POD** (544 bytes: code, class, source
   location, `ir_offset`, 512-byte inline message). Copied into caller storage;
   no lifetime, no allocation on the error path.
4. **Traps are guest errors, not exceptions.** They are deterministic, carry the
   faulting `ir_offset`, unwind only to the ABI entry, and never abort the host.
5. **A panic poisons the Context.** `MOONLN_E_PANIC` is returned, and the host
   must destroy the Context; the ABI offers no reset, because heap invariants
   cannot be trusted after a runtime defect.
6. **Codes are append-only.** A released value is never reused or renumbered.
7. **One diagnostic per Context**, overwritten by the next failure; no history
   buffer, no global error state.

## 3. Rationale

* **The class is the actionable part.** A bare code forces every host to
  hard-code "is this retryable", which is how retry storms and swallowed guest
  errors happen. Encoding the class once, in the contract, keeps that knowledge
  in one place.
* **Fixed-size diagnostics remove a lifetime hazard.** A returned `const char*`
  or an allocated error object would need ownership rules on the failure path —
  exactly where implementations are least careful.
* **No allocation on the error path** is what makes `MOONLN_E_OUT_OF_MEMORY`
  reportable at all. An error mechanism that allocates cannot describe the
  failure that broke the allocator.
* **Poisoning after a panic is honest.** "Recoverable" panics invite hosts to
  continue on an inconsistent heap; the resulting corruption would be attributed
  to the host. Destroying the Context converts a memory-safety incident into a
  restart.
* **Deterministic traps** are a prerequisite for reproducible builds and replays
  (`A-03`), and they let the conformance suite compare interpreter and AOT
  behaviour bit for bit.
* **Append-only codes** let bindings be compiled once and survive runtime
  upgrades, which is the whole point of a Tier-1 contract.

## 4. Consequences

**Positive**

* One documented reaction per failure class; hosts stop inventing policy.
* Diagnostics are trivially safe to store, log, marshal across threads and put
  in an exception object.
* The error path is allocation-free and therefore usable when memory is gone.
* Every code is testable: a conformance program can assert reachability, which
  keeps the table from rotting.
* Bindings can be generated mechanically from the code table.

**Negative**

* 544 bytes per diagnostic is wasteful for a host that only wants the code; it
  pays for that in stack or struct space on every call site that captures one.
* A single message cannot express a cause chain, so multi-stage failures (load →
  verify → missing dependency) collapse into one code plus prose. Accepted for
  v1; recorded as an open question.
* One diagnostic per Context means a host that shares a Context across threads
  must serialise calls to read it safely — consistent with the existing
  `context-affine` rule, but it is one more reason not to share a Context.
* Poisoning after a panic loses the Context's guest state, which is painful for
  a long-running game host. That is the intended trade: correctness over
  salvage.

**Neutral**

* The message text is not a stable interface; only the code and `ir_offset` are.
* `failure_class` is derivable from `code`, but is carried explicitly so a host
  can switch on it without a code table compiled into the binding.

## 5. Rejected alternatives

| Alternative | Reason |
| --- | --- |
| `errno`-style global last-error | Global mutable state violates ADR-0004 A9 and races between Contexts; it also cannot describe which object failed. |
| C++ exceptions across the boundary | Undefined or dangerous in every host language; requires a C++ ABI and unwinding tables the runtime does not control. |
| `setjmp`/`longjmp` error propagation | Skips destructors and Rust drop glue; leaks and double-frees by construction. |
| Allocated error objects returned by pointer | Allocation on the error path; ownership rules that hosts get wrong; cannot report out-of-memory. |
| Error strings as the primary channel | Parsing messages is fragile and forces string allocation; messages must stay human-facing. |
| A rich Rust `Result<T, E>` across the ABI | Not C-compatible (`D-06`); the C facade would have to flatten it anyway. |
| Callback-based error reporting only | Pushes control flow into callbacks, makes every call site re-entrant, and hides the failure from the return value. |
| Recoverable panics (reset and continue) | The heap may be inconsistent; recovery would convert runtime bugs into silent data corruption. |
| Fine-grained trap codes for every fault kind | Multiplies the permanent code surface for information that fits in the diagnostic; revisit if `O-15` shows hosts need it programmatically. |

## 6. Enforcement

| Rule | Mechanism |
| --- | --- |
| Codes never renumber | `MOONLN_STATIC_ASSERT` on every value in [`ffi/tests/abi_smoke.c`](../../ffi/tests/abi_smoke.c); the build fails on any change |
| Diagnostic layout is fixed | Static asserts on size (544) and on `struct_size` at offset 0 |
| Every documented code is reachable | C conformance program asserts each code can be produced, including `MOONLN_E_PANIC` from a deliberately panicking debug hook |
| Truncation is honest | Test with a 2 KB message: `message_len == 512` and the cut lands on a UTF-8 boundary |
| No allocation on the error path | Allocation counter asserted unchanged across a forced failure |
| Panics cannot escape | Test that triggers a panic and asserts `MOONLN_E_PANIC`, with the process still alive |
| Bindings preserve codes | .NetMoon and Rust binding tests assert the mapping table in [error model §8](../02-interop/error-model.md) |

## 7. Open questions

* Whether traps should carry a guest stack trace through the ABI (`O-15`).
* Whether the diagnostic should gain a cause chain for multi-stage failures.
* Whether budget failures should report the consumed amount alongside the limit.
* Whether one `MOONLN_E_TRAP` code is coarse enough for programmatic handling,
  or whether a trap-kind field belongs in the diagnostic.
