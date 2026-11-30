# ADR-0016 — Cross-Context Handle Identity

| Field | Value |
| --- | --- |
| Status | **Proposed** |
| Date | 2026-11-30 |
| Decision owners | Project owner (Luna Productions) |
| Related | ADR-0003, ADR-0004, [`ffi/include/moonln.h`](../../ffi/include/moonln.h), [`crates/moonln-core/src/handles.rs`](../../crates/moonln-core/src/handles.rs), [`crates/moonln-core/tests/context_identity.rs`](../../crates/moonln-core/tests/context_identity.rs), [S6](../06-spikes/S6-handle-representation-cost.md) |

## 1. Context

A handle is the only reference a host holds to a runtime object. The header
states what it is:

> An opaque, generation-checked reference to a runtime object. The fields are
> visible for debugging; hosts must treat the value as opaque and must not
> construct one.

`Handle` is `{index: u32, generation: u32}`: eight bytes, passed by value,
`#[repr(C)]`, with a static assertion on its layout. Removing an object bumps the
slot's generation, so a handle kept past its removal is rejected with
`MOONLN_E_STALE_HANDLE`. That much works and is tested
(`crates/moonln-core/tests/handles.rs`, `tests/context_identity.rs`).

What the runtime cannot do is tell **which context** a handle belongs to. Every
`Context` owns its own handle table, and every table starts numbering slots at
zero with generation one. Two contexts that have each loaded one module therefore
issue the same handle value, and each accepts the other's:

```text
context A: load → {index: 0, generation: 1}
context B: load → {index: 0, generation: 1}
B.run(handle from A) → succeeds, and runs B's module
```

This is not a theoretical hazard. `crates/moonln-core/tests/context_identity.rs`
executes exactly that sequence and asserts that the second context accepts the
first context's handle, so the property is pinned rather than assumed. The header
documents it as a limitation:

> A host must pass each handle back to the context that issued it. The runtime
> cannot detect a handle used against the wrong context, because a handle does not
> record which context issued it.

For a single-context host — the only shape the runtime supports today — this is
invisible. For the runtime MoonLn is meant to become, it is a defect with three
consequences:

* **Silent wrong answers instead of errors.** A host that keeps two contexts (a
  game and its editor plugin, a request and its cache, a test and its subject)
  and passes the wrong handle gets a successful call on the wrong object. The
  ABI's central promise — a host cannot corrupt the runtime by holding a bad
  handle — is weaker than the header claims.
* **It blocks the multi-tenant embedding `.NetMoon` implies.** A .NET host that
  exposes `MoonLnContext` to managed code has no way to enforce that a
  `MoonLnHandle` returns to its owner, and the binding cannot add the check
  because the information is not in the value it receives.
* **It forecloses cheap isolation.** Per-context, per-plugin or per-sandbox
  isolation cannot be built on top of a handle space that is not namespaced.

The change is cheapest now: no release exists, there is one binding, and the ABI
is already marked pre-1.0. It will not be cheap after 1.0, because widening a
handle is a binary break for every host.

## 2. Decision (recommended)

**The handle should carry the identity of the context that issued it, and the
runtime should reject a handle from another context with `MOONLN_E_STALE_HANDLE`.**

Specifically, for ABI v1.0:

```c
typedef struct moonln_handle {
    uint64_t context;     /* the context that issued this handle */
    uint32_t index;       /* slot in that context's table */
    uint32_t generation;  /* bumped when the slot is reused */
} moonln_handle;          /* 16 bytes, 8-byte aligned */
```

* `context` is a process-wide identifier drawn from a 64-bit counter when the
  context is created. It is never reused while the process lives, so a handle
  from a destroyed context cannot be confused with a handle from a new one.
* Resolution compares `context` before indexing, and returns `MOONLN_E_STALE_HANDLE`
  when it differs — the same status as a stale generation, because from the
  caller's point of view it is the same mistake: the handle does not name a live
  object *in this context*.
* The diagnostic message names the mismatch (`handle belongs to another
  context`), so the host can tell the two apart without a new status code.
* The struct stays `#[repr(C)]` with a static assertion on size and offset, and
  the C header, the C# binding and the C++ test all follow from it.

This ADR is **Proposed**. It recommends; it does not authorise the change. The
owner decides, and the fallback in §3 (alternative B) is recorded so the decision
is between two implemented-quality designs rather than between the change and
nothing.

## 3. Alternatives considered

Seven designs were compared along the ten axes in §4. `S6` measured the cost of
each one that changes how a handle is resolved.

| | Design | Size | ABI break | Cross-context rejection | Cost per resolve | Exhaustion |
| --- | --- | --- | --- | --- | --- | --- |
| **A** | Status quo: `{index, generation}` | 8 B | none | **no** | 0.88 ns (measured) | per slot |
| **B** | `{index, serial}`, serial is process-wide | 8 B | none (field semantics change) | yes, while serials are unique | 0.88 ns (measured) | 2³² loads per process |
| **C** | `{index, context:12 \| generation:20}` packed | 8 B | none (layout), field meaning changes | yes | ~0.9 ns (not measured) | 4 096 contexts per process |
| **D** | `{context: u32, index: u32, generation: u32}` | 12 B | yes | yes | ~0.9 ns (not measured) | 2³² contexts |
| **E** | `{context: u64, index: u32, generation: u32}` | 16 B | yes | yes | 0.87 ns (measured) | none practical |
| **F** | `{object: u32, generation: u32}` + id→slot map | 8 B | none | yes | 7.73 ns (measured) | 2³² objects per process |
| **G** | Opaque 64-bit token + process-wide registry | 8 B | yes (the value is no longer a pair) | yes | one global table lookup, contended | 2⁶⁴ tokens |

**A — status quo.** Keep the eight-byte handle and the documented limitation.
Zero work, zero risk, and the limitation becomes permanent: after 1.0 it cannot
be fixed without a break, and every binding, sandbox and embedding inherits it.
Rejected as a target, retained as the description of what exists.

**B — process-wide object serial.** Keep eight bytes; redefine `generation` as a
serial issued by a process-wide counter rather than a per-slot counter. Two live
objects can never share a serial, so a foreign handle fails the comparison that
already exists, at the cost that already exists. This is the best design that
requires no ABI change, and it is the recorded fallback. It is not the
recommendation because the serial is 32 bits: after 2³² loads in one process the
counter must stop or wrap, and either answer is a real limit for a long-running
host — a hard ceiling that arrives after roughly twenty minutes of continuous
loading at the measured `module_load` cost.

**C — packed context and generation.** Keep eight bytes and pack a 12-bit context
number into the generation field. Cheapest of the strict designs, but it caps the
process at 4 096 contexts ever created, and the cap is not a resource the host can
reason about: it is an artefact of a bit split. Rejected.

**D — 12-byte handle.** Semantically identical to E with four bytes fewer, at the
price of a 4-byte field in an 8-byte-aligned struct. There is no alignment win
(the struct is padded to 16 bytes anyway when placed in an array), the C ABI gains
a hole, and the field order becomes load-bearing. Rejected in favour of E.

**E — 16-byte handle with an explicit 64-bit context id.** Recommended. It is
self-documenting, has no practical exhaustion, gives diagnostics a context to
name, and costs nothing measurable on the reference target (S6: −0.035 ns
difference for passing, −0.013 ns for the extra comparison). Its cost is on
Windows, where the Microsoft x64 ABI passes any argument larger than eight bytes
by reference: "Any argument that doesn't fit in 8 bytes, or isn't 1, 2, 4, or 8
bytes, must be passed by reference." Every call would carry a pointer to the
handle instead of the handle. That is a real, unmeasured cost, and it is the main
argument for B.

**F — process-wide ids resolved through a map.** Keeps the size and needs no
context field, but the map is what makes it expensive: +6.9 ns per resolve,
roughly eight times the current cost, for a property E gets for free. Rejected.

**G — opaque token and a global registry.** A single 64-bit token naming an entry
in a process-wide table. Strict and simple to describe, but it introduces a global
structure every operation touches, so the first contention point in the runtime
becomes the handle table, and a token cannot be validated without it. Rejected:
it trades a per-context array lookup for a shared cache line.

## 4. The ten axes

### 4.1 Collision and exhaustion behaviour

*Collision* means two live objects that a handle cannot tell apart; *exhaustion*
means the scheme running out of names.

| Design | Collision | Exhaustion |
| --- | --- | --- |
| A | every context collides with every other | per slot: a slot whose generation cannot advance is retired (`handles.rs`), so the table degrades gracefully |
| B | none while serials are unique | 2³² loads per process, then refuse |
| C | none | 4 096 contexts per process, then refuse |
| D, E | none | 2³² contexts (D) / 2⁶⁴ (E), not reachable |
| F | none while ids are unique | 2³² objects per process, then refuse |
| G | none | 2⁶⁴ tokens |

E is the only design whose exhaustion cannot be reached in a process lifetime.
B and F share a 32-bit ceiling that a busy host can reach; C's ceiling is low
enough to be a design constraint rather than a limit.

### 4.2 Handle size and ABI compatibility

A, B, C and F keep eight bytes and need no ABI break. D and E break the binary
interface: the struct grows, so every host compiled against the old header passes
eight bytes where the library reads twelve or sixteen. G changes the meaning of
the value without changing its size, which is worse than a size change — a host
compiled against the old header would pass a valid-looking number that the new
library interprets as a token index.

Because `MOONLN_ABI_MAJOR` is still `0` (`0.1.0`), a break now costs one header
edit, one binding edit, one C++ test edit and the major bump from `0.1.0` to
`1.0.0` — the same bump that reaching 1.0 needs anyway, so no version number is
spent on it. After 1.0 the same change would consume a major version of its own. After 1.0 the same change costs a major ABI version and a
compatibility shim. **This is the axis that makes the decision urgent rather than
merely desirable.**

### 4.3 Index and generation capacity

`index` stays 32 bits in every design, so a context can hold 2³² objects of one
kind — the current `expect` in `handles.rs` is unchanged. `generation` stays 32
bits in A, D and E; in B it becomes a process-wide serial (same width, wider
meaning); in C it shrinks to 20 bits, which is what buys the packed context id and
what makes C's generation space 4 096 times smaller than today's.

### 4.4 Performance and memory overhead

Measured by S6 on Linux x86-64:

* passing 16 bytes instead of 8: **no measurable difference** (0.474 ns against
  0.508 ns minimum, medians identical);
* the extra context comparison: **no measurable difference** (−0.013 ns);
* the map F needs: **+6.856 ns per resolve**.

Memory: E adds eight bytes per *handle value*, not per object — handles live in
hosts, in the ABI's argument registers and on the stack. The runtime's tables are
unchanged: a slot stores `(value, generation)`, and the context id lives once per
`Context`, not per slot.

The measured numbers are ~0.9 ns against a 163 ns `moonln_module_run`, i.e. under
1%. The Windows by-reference pass is not measured and is recorded as a limitation
in §7.

### 4.5 Thread-safety and atomicity

A handle is a plain value with no interior mutability, so every design is
`Send + Sync` and none needs a lock. The difference is where the *identifier* is
allocated:

* A, D, E allocate per context (a plain counter behind the context's own
  synchronisation);
* B, F and G allocate from a process-wide counter, so they add one atomic
  operation to every object creation and, in G, a shared table on every resolve.

E therefore keeps creation contention where it already is — inside one context —
and adds nothing to the resolve path that is not a register comparison.

### 4.6 Context destruction and recreation

A destroyed context must invalidate every handle it issued. Under A that is
implicit and unverifiable: the handles still name slots that a *new* context will
happily accept. Under B, D, E and F a new context draws new identifiers, so old
handles fail the comparison; under E the identifier is 64 bits and cannot repeat,
which is what makes "destroyed and recreated" safe rather than merely unlikely.

C is the weak case: after 4 096 contexts the identifier space is exhausted, and
the only ways forward are to refuse creation or to reuse identifiers, which
reintroduces the bug for long-lived processes.

### 4.7 Cross-language marshalling

Every binding marshals `moonln_handle` by value today: the C# binding declares a
matching struct and the C++ test passes the struct through. Under E the struct
gains a field, and each binding's declaration gains a field with it — a
mechanical change in three places, all of them checked by the conformance
programs that already replay the published vectors
(`docs/02-interop/moir-v0-conformance.md`). Under B nothing changes in any
binding, which is its strongest argument.

Alignment is worth stating: `{u64, u32, u32}` has no padding, so the C, C#, C++
and Rust views agree without `pack` pragmas and without a static assertion that
has to be maintained per compiler. D's `{u32, u32, u32}` would be followed by four
padding bytes in arrays, and a binding that omitted the padding would still pass
the size assertion while disagreeing about the array stride.

### 4.8 Stale-handle detection

The existing mechanism — compare the slot's generation — is unchanged in every
design. E adds a second, independent check (the context) *before* the slot is
touched, which means a foreign handle is rejected without reading the table at
all. That ordering matters for a hostile or buggy host: the index is never used
to address memory until the handle has proved it belongs here.

### 4.9 Security and accidental host misuse

A handle is not a capability: a host that wants to call the runtime can call it
with any eight bytes it likes, and the runtime's answer must be a status, not a
crash. Today a fabricated handle can hit a *different context's* object if the
host has two. Under E the worst a fabricated handle can do is name an object in
the context it was passed to, with the right generation — which is exactly the
authority the host already had. That is the difference between "a bug in the host
is a wrong answer" and "a bug in the host is a wrong answer in a context the host
did not name".

E does not make handles unforgeable, and it is not intended to: the trust
boundary is the ABI call, and a host that can call `moonln_module_run` can do
whatever the context allows. Making handles unforgeable would need a secret (a
MAC over the fields), which would put a key in the runtime and a verification
cost on every call, for a threat the ABI does not have.

### 4.10 Long-term compatibility

* A is the only design that cannot be fixed later without the same break, so
  choosing it now is choosing to keep the limitation for 1.x.
* B and F are the only designs that need no break, and both carry a 32-bit
  ceiling into 1.x.
* E is the only design that is strict, cheap, and has no ceiling. It is also the
  one whose cost is a Windows calling-convention detail rather than a runtime
  cost, which is the cheapest kind of cost to accept once and document.

## 5. Rationale

| Reason | Evidence |
| --- | --- |
| The current handle cannot distinguish contexts | `crates/moonln-core/tests/context_identity.rs` executes the collision and asserts that the foreign handle is accepted |
| The header already promises more than the runtime delivers | `ffi/include/moonln.h`, `MOONLN_E_STALE_HANDLE` and the "cannot detect" limitation sit three lines apart |
| Widening costs nothing measurable here | S6: 16-byte pass −0.035 ns, extra compare −0.013 ns, minimum of seven rounds of 20 M calls |
| The "compatible" alternatives are the expensive ones | S6: hash-map resolution +6.856 ns per call; C caps the process at 4 096 contexts; B caps it at 2³² loads |
| Windows pays for the widening | Microsoft x64 calling convention: arguments that are not 1, 2, 4 or 8 bytes "must be passed by reference" |
| Now is the cheapest moment | No release, one binding, `MOONLN_ABI_MAJOR` is `0` |
| The change is mechanically verifiable | The conformance suite is replayed by three readers (core, C ABI, .NET) and the handle tests already exist |

## 6. Consequences

If accepted:

* `Handle` becomes 16 bytes; `MOONLN_ABI_MAJOR` moves to `1` and `MOONLN_ABI_MINOR`
  to `0` (a major bump, because the struct layout changes); the header, the
  C# binding, the C++ conformance program and the Rust types all change in one
  commit, and the static assertions are updated with them.
* `Context::new` draws a 64-bit identifier; resolution compares it first and
  returns `MOONLN_E_STALE_HANDLE` with a diagnostic that says why.
* `crates/moonln-core/tests/context_identity.rs` flips from pinning the defect to
  pinning the fix: the foreign handle must now be rejected, and the same handle
  must still work in its own context.
* Every ABI-level conformance program gains the cross-context case, so a binding
  that mishandles the new field fails its own suite.
* Hosts recompile. There is no source-compatibility shim: a 16-byte struct cannot
  be passed to a library that expects eight.
* Windows callers pay a by-reference pass per call. The size is documented; the
  cost is not measured.

If rejected, the alternative to record is B: a process-wide object serial in the
existing `generation` field, no ABI break, with the 2³²-load ceiling written into
the header and into the maturity assessment.

Either way, the header must stop claiming a property the runtime does not have.
That is not conditional on this decision.

## 7. Open questions

* **Windows cost.** No benchmark job runs on Windows, so the by-reference pass is
  unmeasured. A Windows runner would settle it, and `G-18` (ARM64) has the same
  gap.
* **Whether the context id should be visible.** Exposing `moonln_context_id()` as
  a function would let a host assert ownership without a failing call, and would
  let diagnostics name the context. It is a small addition, but it is an API, and
  this ADR does not add APIs.
* **Whether handles should be comparable across processes.** They are not, and
  the identifier counter is per process. Serialising a handle to disk or across a
  socket remains a host bug in every design considered here.
* **Whether the ABI break belongs in 1.0 or in a 1.x major.** The header's version
  policy (ADR-0004) decides, not this ADR.

## 8. Enforcement, once accepted

| Rule | Mechanism |
| --- | --- |
| The handle is 16 bytes with the documented layout | `static_assert` in `moonln.h`, `const _: () = assert!(...)` in `moonln-abi-types` |
| A foreign handle is rejected | `tests/context_identity.rs` (core) and the ABI conformance suite |
| The rejection is `MOONLN_E_STALE_HANDLE` with a diagnostic | ABI test asserts the status and that `context_diagnostic` names the mismatch |
| Bindings marshal the new field | C# conformance program and the C++ test both replay the published vectors |
| The header and the runtime agree | `tools/doccheck` plus `tools/archcheck`, both already in `scripts/check.sh` |
