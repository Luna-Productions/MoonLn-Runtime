# Language Interoperability Design

This document defines how foreign code talks to MoonLn, and how MoonLn talks
back. It covers the stable C ABI, the native Rust API, and .NetMoon. It is the
contract behind `C-07` and `C-08`.

## 1. Goals and non-goals

| Goal | Non-goal |
| --- | --- |
| One stable boundary usable from C, C++, C#, and later other languages. | A bespoke binding for every language in v1. |
| Predictable ownership: no leaks, no double frees, no dangling references. | Zero-copy sharing of arbitrary runtime objects with foreign GCs. |
| Fault containment: a foreign bug must not corrupt the runtime, and a guest fault must not abort the host. | Making hostile native code safe — a C caller can always corrupt its own process. |
| .NET optional in both build and run time. | A .NET-free guarantee for code that deliberately calls .NetMoon. |
| Versioned evolution without silent breakage. | Binary compatibility across major versions. |

## 2. Three surfaces, one contract

```mermaid
flowchart LR
    subgraph outside["Outside the runtime"]
        c["C / C++"]
        cs["C# (.NetMoon)"]
        other["Other languages"]
        rust_host["Rust hosts<br/>(PlayGame, MoonApp, tests)"]
    end
    abi["C ABI<br/>tier 1 stable"]
    rustapi["moonln-host<br/>tier 2 native"]
    core["runtime internals<br/>tier 3"]
    c --> abi
    other --> abi
    cs --> abi
    abi --> core
    rust_host --> rustapi
    rustapi --> core
```

Both surfaces reach the same behaviour. The C ABI is not a re-implementation and
the Rust API is not a bypass: anything the C ABI cannot do is a gap to close,
not a feature to keep private. `[DERIVED D-02]`

Why not make the Rust API wrap the C ABI? Because that would add a marshalling
layer to in-tree Rust consumers for no benefit. Why not let C call Rust directly?
Because Rust has no stable ABI: struct layout, `Option` niche optimisation, trait
vtables and the standard library's types are all unspecified across compiler
versions. `[DERIVED D-06]`

## 3. C ABI rules

| # | Rule |
| --- | --- |
| A1 | Every exported symbol is `extern "C"`, `#[no_mangle]`, and prefixed `moonln_`. |
| A2 | Every parameter and return type is a C-compatible POD (`#[repr(C)]`), a primitive, or an opaque pointer to an incomplete type. |
| A3 | No Rust enum, `String`, `Vec`, slice, trait object, generic or `Result` crosses the boundary. |
| A4 | Every fallible function returns `moonln_status_t` (an `int32_t` code); outputs go through pointer parameters. |
| A5 | Every function that can panic internally wraps its body in `catch_unwind`; a panic becomes `MOONLN_E_PANIC`, never unwinding into C. |
| A6 | Ownership is explicit in the function name: `*_create` allocates, `*_destroy`/`*_release` frees, `*_borrow` does not transfer. |
| A7 | Any struct passed by pointer carries a `struct_size` field, set by the caller, so the callee can detect older/newer layouts. |
| A8 | Strings in are `(const uint8_t*, size_t)` UTF-8 pairs; strings out are either borrowed (valid until the next call that invalidates them, documented) or copied into a caller-provided buffer. |
| A9 | No global mutable state. The runtime handle is passed explicitly; this keeps two runtimes in one process theoretically possible and testable. |
| A10 | All exported functions are documented in `moonln.h` with their error codes and thread-safety class. |
| A11 | Adding a symbol is a minor change; changing an existing symbol's semantics or layout is a major change. |

### 3.1 Header shape

The sketch below was written before any of it existed. It is kept because the
rules in §3 are easier to read next to a concrete shape, but it is no longer the
authority: [`ffi/include/moonln.h`](../../ffi/include/moonln.h) is, and every
function it declares is implemented in `crates/moonln-abi` and exercised by
`ffi/tests/abi_call.c`. The differences that matter: the context is the only
opaque type (there is no `moonln_runtime_t` yet), the header adds
`moonln_status_class`, `moonln_diagnostic_t` and the module operations, and the
symbol set is compared with the library's exports on every build.

```c
/* moonln.h — Tier 1 contract (historical sketch; see the header for the real one). */
#define MOONLN_ABI_MAJOR 0
#define MOONLN_ABI_MINOR 1

typedef struct moonln_runtime moonln_runtime_t;   /* opaque */
typedef struct moonln_context moonln_context_t;   /* opaque */
typedef struct moonln_program moonln_program_t;   /* opaque */

typedef enum {
  MOONLN_OK                    = 0,
  MOONLN_E_INVALID_ARGUMENT    = 1,
  MOONLN_E_ABI_MISMATCH        = 2,
  MOONLN_E_OUT_OF_MEMORY       = 3,
  MOONLN_E_VERIFY              = 4,
  MOONLN_E_MISSING_DEP         = 5,
  MOONLN_E_CAPABILITY_DENIED   = 6,
  MOONLN_E_UNKNOWN_CAPABILITY  = 7,
  MOONLN_E_TRAP                = 8,
  MOONLN_E_BUDGET_EXCEEDED     = 9,
  MOONLN_E_CANCELLED           = 10,
  MOONLN_E_PANIC               = 11,
  MOONLN_E_STALE_HANDLE        = 12
} moonln_status_t;

typedef struct {
  uint32_t struct_size;      /* = sizeof(moonln_abi_version_t) */
  uint32_t major, minor, patch;
} moonln_abi_version_t;

moonln_status_t moonln_abi_version(moonln_abi_version_t *out);
```

The sketch exists to make the rules concrete. The symbol-surface test it
promised now runs in `tools/archcheck` on every build.

## 4. Handles and lifetimes

Runtime objects are named by **handles**, never raw pointers.

| Property | Design |
| --- | --- |
| Encoding | 64-bit: slot index + generation counter. |
| Resolution | Per-Context table; stale generation → `MOONLN_E_STALE_HANDLE`. |
| Lifetime | Object lives while reachable from guest roots *or* while a foreign root exists. |
| Foreign roots | A handle held by a host keeps its object alive (root registration), so a C# or C object graph can hold guest values without a GC race. |
| Release | `moonln_handle_release` drops the foreign root; the object dies when unreachable. |
| Pinning | `moonln_object_pin` guarantees a stable address for the duration of a foreign call; required only for bulk buffer access, not for ordinary calls. |

Consequences:

* A moving collector is possible later without breaking any binding, because no
  foreign code ever holds an address.
* Use-after-free is a diagnostic, not a memory-safety incident.
* Handle tables are per Context, so a handle from one Context is rejected by
  another (`MOONLN_E_INVALID_ARGUMENT`), which prevents cross-world leaks.

## 5. Marshalling rules

| Guest type | C representation | Ownership |
| --- | --- | --- |
| `bool`, `unit` | `uint8_t` / absent | by value |
| Integers | `int32_t`/`int64_t`/`uint64_t` | by value |
| `f32`, `f64` | `float`, `double` | by value |
| `string` | `(const uint8_t*, size_t)` in; handle out | copied in, handle out |
| `bytes` | same as string, mutable variant | copied in, handle out |
| `array`, `record`, `map` | handle | handle |
| `function` | handle | handle |
| host resource | handle | handle |
| struct arguments | pointer + `struct_size` | borrowed for the call |
| callbacks | `(fn_ptr, void* userdata)` | valid for the registered scope |

Rules that avoid whole classes of bugs:

* **No structs by value** across the ABI except tiny PODs; larger structs go by
  pointer with `struct_size`.
* **No borrowed string outlives the call** that produced it unless the function
  name says `*_borrow` and its documentation states the invalidation point.
* **No implicit copying of large buffers**: bulk transfer uses a pinned buffer
  API, and the cost is visible in the signature.

## 6. .NetMoon

### 6.1 Position

.NetMoon is a **bridge product**, not a runtime layer. It provides two
directions and may ship either one first `[OPEN O-10]`:

| Direction | Meaning | Mechanism |
| --- | --- | --- |
| A — .NET hosts MoonLn | A C# application runs Luna Script code | `MoonLn.Runtime` (C#) over the C ABI; guest→.NET calls go through the `dotnet.host` capability. |
| B — MoonLn hosts .NET | A guest module calls .NET libraries | Host registers a `dotnet.host` provider; the bridge loads `hostfxr`/`nethost` on demand and marshals calls. |

### 6.2 Non-negotiable constraints

| Constraint | Implementation |
| --- | --- |
| No link-time .NET dependency | The bridge lives in `moonln-netmoon`, a separate dynamic library, loaded by name at run time. Nothing in L1–L4 references it. |
| No .NET in the default build | Feature flag off by default; CI job builds and runs the full runtime on an image without .NET. |
| No managed object address held by Rust | Managed objects are referenced through `GCHandle`-backed opaque handles; the runtime never stores a raw managed pointer. |
| No guest pointer held by .NET across a GC | Guest objects are handles; bulk access requires pinning for the call duration. |
| Exception mapping is total | Managed exceptions become a defined error code with a captured message and stack; they never unwind through the C ABI. |
| Threading is explicit | A managed callback runs on a runtime-attached thread or is queued to the host's loop; the choice is a documented property of the registration. |

### 6.3 Marshalling design

* Primitive values pass by value.
* Strings cross as UTF-8 `(ptr, len)`; .NET side converts with `Encoding.UTF8`,
  and the buffer is only valid during the call.
* Complex managed types are wrapped in a `MoonLnHandle` (`SafeHandle`) so
  `Dispose`/finalisation cannot race the runtime.
* Delegates registered as capabilities are rooted by the bridge and released on
  unregistration; the bridge refuses to unload while roots exist.
* Async: a managed `Task` cannot be awaited inside a guest call. The bridge
  exposes an explicit "start / poll / complete" protocol, or a host-loop
  callback, so that guest code never blocks a runtime thread on a managed
  continuation.

### 6.4 What .NetMoon must not become

* A required dependency of the runtime (`C-08`).
* A general "C# is the second runtime" path: it provides access to .NET
  libraries, not a second execution engine for Luna Script.
* An ABI bypass: it uses the same C ABI as everyone else, so a bug in the
  binding is visible in the C conformance suite.

## 7. Other languages

`[RECOMMENDED]` Do not promise bindings that do not exist. The plan:

| Language | Path | Status |
| --- | --- | --- |
| C | Native, the ABI itself | Working: `ffi/tests/abi_call.c`, 176 checks |
| C++ | Header-only RAII wrapper in `ffi/include/moonln.hpp` over the C ABI | Conformance program working (`abi_call_cpp.cpp`, 10 checks); the RAII wrapper is Phase 3, if a consumer appears |
| C#, F#, VB.NET, PowerShell | `bindings/csharp` over the C ABI; `.NetMoon` remains a separate Phase 6 concern | Working and limited: 138 checks, see [language bridges](language-bridges.md) |
| Others (Python, Swift, Kotlin, Go, Node) | Community or partner bindings over the C ABI | Recipe only; not planned in this repository |

`[CONFIRMED]` No language is routed through another language's runtime, so .NET is
never a prerequisite for a non-.NET host ([ADR-0015](../03-decisions/ADR-0015-language-bridge-scope.md)).

The C++ wrapper must be header-only and must not require exceptions to be
enabled, so it works in game engines that disable them.

## 8. Version negotiation and diagnostics

1. Host calls `moonln_abi_version()` before anything else.
2. Host compares major; a mismatch is fatal with a human-readable diagnostic
   naming both versions and the runtime path.
3. Every struct carries `struct_size`; a runtime older than the host reports the
   fields it understands rather than reading past its own definition.
4. Module load checks `abi_hash` from the manifest; a mismatch reports the module,
   its expected hash and the runtime's hash.
5. All diagnostics are collected per Context in a bounded ring buffer that the
   host may drain, so errors can include guest source locations.

## 9. Failure modes and how they are reported

| Situation | Behaviour |
| --- | --- |
| Foreign code passes a null or stale handle | `MOONLN_E_STALE_HANDLE` / `MOONLN_E_INVALID_ARGUMENT`; no crash. |
| Foreign code passes an undersized struct | `MOONLN_E_INVALID_ARGUMENT` naming the expected size. |
| Guest traps inside a call | `MOONLN_E_TRAP` plus a diagnostic with module, function and IR offset. |
| Guest exceeds its budget | `MOONLN_E_BUDGET_EXCEEDED`; Context remains usable. |
| Runtime panic | `MOONLN_E_PANIC`; the Context is marked poisoned and must be destroyed. |
| Managed exception in a .NET callback | Mapped error code with message; guest sees an ordinary failure. |
| Host unloads a library with live handles | Detected at destroy; leak report in debug builds. |

## 10. Performance expectations

The ABI is a **coarse-grained** boundary. Calls that move one integer are a
design smell; calls that invoke a function, load a module, or exchange a buffer
are the intended use. `[ASSUMPTION A-06]`

If a host needs per-element access, the answer is a pinned bulk buffer API or a
guest-side helper, not a million ABI calls. Benchmarks in Phase 2 must include
the ABI round-trip cost so this stays honest.
