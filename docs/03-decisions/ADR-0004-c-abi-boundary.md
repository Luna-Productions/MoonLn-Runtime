# ADR-0004 — A Single C ABI as the Universal Boundary

| Field | Value |
| --- | --- |
| Status | **Proposed** |
| Date | 2026-11-29 |
| Decision owners | Runtime lead |
| Related | `C-03`, `C-07`, `C-13`, `D-02`, `D-06`, [interoperability-design.md](../02-interop/interoperability-design.md) |

## 1. Context

MoonLn must be callable from Rust, C, C#, and later from other languages, and
must stay callable across years of runtime releases. The boundary therefore needs
a stable, well-understood, language-neutral calling convention and a way to name
objects whose internal representation will change.

The constraint that forces the decision: **Rust has no stable ABI.** Layout,
`Option` niches, `bool` representation (formally), trait vtables and standard
library types are not guaranteed across compiler versions. Exposing Rust types
would make every binding version-locked to the exact compiler that built the
runtime.

## 2. Decision

Use **one C ABI** as the Tier-1 contract, implemented by `moonln-abi` and
declared in `ffi/include/moonln.h`.

| Element | Decision |
| --- | --- |
| Calling convention | `extern "C"` with the platform default (`cdecl` on x86, AAPCS on ARM) |
| Types | POD only; opaque structs for runtime objects; `int32_t` status codes |
| Object naming | Generation-checked 64-bit handles resolved through a per-Context table |
| Ownership | Encoded in the function name: `create`/`destroy`, `borrow`/`release` |
| Errors | Return code + per-Context diagnostic buffer with source locations |
| Versioning | `moonln_abi_version()` plus `struct_size` on every input struct |
| Panics | Caught at every entry point, converted to `MOONLN_E_PANIC` |
| Globals | None; the runtime handle is passed explicitly |
| Threading | Documented per function: `thread-safe`, `context-affine`, or `runtime-affine` |

The native Rust API (`moonln-host`) is a **second surface over the same
behaviour**, not a wrapper over the C ABI: in-tree Rust consumers must not pay
marshalling costs. The rule that keeps them honest is that the C ABI must be able
to express everything a Rust host can do; anything it cannot is a gap to fix.

## 3. Rationale

* C is the only calling convention every relevant language and toolchain
  implements identically, and it is stable across decades.
* Opaque handles let the object model, the collector and even the execution
  engine change without breaking a single binding.
* `struct_size` gives forward and backward compatibility without a schema
  compiler, and keeps the ABI readable by a C programmer.
* Error codes plus a diagnostic buffer produce debuggable failures without
  exceptions crossing language boundaries (which is undefined or dangerous in
  every one of them).
* `catch_unwind` converts the one Rust-specific failure mode into a defined code,
  so a runtime bug degrades instead of aborting the host process.

## 4. Consequences

**Positive**

* One boundary to document, test, fuzz and version.
* Bindings are cheap: C#, Python, Swift, Go, Zig all consume C.
* The ABI is inspectable (`nm`, `dumpbin`) and diffable in CI.
* Process-level isolation and IPC can reuse the same conceptual model later.

**Negative**

* The ABI cannot express generics, traits or rich error types; it must be
  designed around a small operation set (create, load, call, get/set, invoke
  capability, release). Ergonomics live in the language-specific wrappers.
* Every symbol is a permanent commitment; additions are cheap, removals are not.
* Two surfaces (Rust and C) can drift; the "C must be able to express it" rule
  needs a review checklist and tests.
* C callers can corrupt their own process; the ABI can only guarantee that the
  *runtime* does not corrupt itself, not that a hostile C caller is safe.

**Neutral**

* The ABI is deliberately coarse-grained. Per-value calls are discouraged by
  design; bulk operations use pinned buffers.

## 5. Rejected alternatives

| Alternative | Reason |
| --- | --- |
| Expose Rust types directly (`extern "Rust"`) | No stable ABI; every binding tied to a compiler version. |
| C++ ABI | Name mangling, standard-library ABI churn, exception models; unusable from C. |
| COM / WinRT-style interfaces | Windows-centric, heavyweight, awkward on Linux/macOS. |
| Protocol buffers / JSON-RPC as the primary boundary | Serialisation cost, allocation churn, no handles to live objects; suitable for tooling, not for embedding. |
| IPC-only boundary | Correct for strong isolation, but forces a process boundary and copy costs on every embedder, including in-process game hosts. Can be layered later on top of the in-process API. |
| WebAssembly component model | Interesting long-term option for plugin isolation; tooling and native-side maturity do not yet support it as the primary contract. Revisit after 1.0. |
| A generated FFI layer (cbindgen/bindgen) as the *contract* | Useful as a *mechanism* for keeping header and Rust in sync, but the contract must be a human-reviewed C header, not generator output. |

## 6. Enforcement

| Rule | Mechanism |
| --- | --- |
| Header and implementation agree | `cbindgen` output diffed against the checked-in header in CI |
| No undocumented symbol | Exported-symbol list compared to `moonln.h`; any delta fails |
| No Rust type in a signature | Review checklist plus a compile-fail test crate that attempts an invalid export |
| Layout stability | `size_of`/`align_of`/`offset_of` assertions for every `#[repr(C)]` type on each tier-1 target |
| Error codes are exhaustive | C conformance program asserts each documented code is reachable |
| Panics cannot escape | Test that triggers a deliberate panic in a debug hook and asserts `MOONLN_E_PANIC` |

## 7. Open questions

* Whether the ABI should offer a **capability-call fast path** (a pre-resolved
  function pointer table per Context) for hosts that call guest functions in a
  tight loop. Deferred until A-06 is measured.
* Whether to publish a stable **C++ RAII wrapper** in-tree (proposed, Phase 3) or
  leave it to consumers.
* Whether the .NET binding should target `netstandard2.0` for reach or a modern
  TFM for `NativeAOT` friendliness. `[OPEN]` — belongs to .NetMoon, recorded here
  because it constrains the ABI's C# surface.

## Phase 1 validation

Status unchanged: **Proposed**, but part of the contract is now implemented and
executed, which is a stronger position than a design that has only been read.

| Rule | How it is enforced today |
| --- | --- |
| The header is the contract, and it compiles as C11 and C++17 | `ffi/tests/abi_smoke.c` compiles with `-Werror` in CI |
| The library exports exactly what the header declares | `tools/archcheck --lib` compares `nm` output with the header's declarations |
| Layout is fixed and checked | `crates/moonln-abi-types` asserts every offset; the C test asserts the same values at compile time |
| A panic never crosses the boundary | Both entry points are wrapped in `catch_unwind`; the path is untested because neither can currently panic |
| Status codes are append-only | `Status::ALL` and the C enum are compared by the conformance program, code by code |

One correction came out of implementing the contract: `moonln_abi_version` cannot
return `MOONLN_E_ABI_MISMATCH`, because the host never transmits its own version.
The header now states that the host performs the major-version comparison, and
that `MOONLN_E_ABI_MISMATCH` belongs to operations that take a negotiated version.
The code value is unchanged, so this is a documentation fix, not an ABI change.

What is still missing: implementation of the context, module and capability
surface, and owner approval of the boundary rules themselves.
