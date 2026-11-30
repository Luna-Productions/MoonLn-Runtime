# Language Bridges: What Exists and What Is Deliberately Absent

`[CONFIRMED]` MoonLn is a runtime, not a language product. Every language reaches
it through the same C ABI; the bridges are thin, and only one of them is
maintained in this repository.

This document records the state of each bridge. The decision behind it is
[ADR-0015](../03-decisions/ADR-0015-language-bridge-scope.md). The marshalling
rules and handle lifetimes are in
[interoperability-design.md](interoperability-design.md) and are not repeated
here.

## 1. The one rule

`[CONFIRMED]` **No language is routed through another language's runtime.**

```
C, C++, Rust, C#, F#, Python, Java, Go, Node, Lua, Ruby …
        │
        └──► Tier-1 C ABI (ffi/include/moonln.h) ──► MoonLn
```

C# is not in the path of any other language. If it were, .NET would become a hard
requirement for the whole ecosystem, which `D-01` forbids: a Luna Script program
must run on a machine with no .NET installed.

## 2. State of each bridge

| Language | Mechanism | In this repository | Verified by | Status |
| --- | --- | --- | --- | --- |
| C | Direct link against `libmoonln_abi` | `ffi/tests/abi_call.c` | 176 checks, CI job `c-abi` | Working |
| C++ | Direct link, `extern "C"` header | `ffi/tests/abi_call_cpp.cpp` | 10 checks, CI job `c-abi` | Working |
| Rust | Native crate `moonln-abi` | `crates/moonln-abi` | 24 unit tests and 23 integration tests | Working |
| C#, F#, VB.NET, PowerShell | P/Invoke, `MoonLn.Runtime` | `bindings/csharp` | 138 checks against the real library, CI job `csharp` | Working, limited |
| Python | `ctypes` or `cffi` over the C ABI | Recipe only | — | Not planned in-tree |
| Java, Kotlin | JNI or the Foreign Function & Memory API | Recipe only | — | Not planned in-tree |
| Go | `cgo` over the C ABI | Recipe only | — | Not planned in-tree |
| Node.js | N-API or a FFI addon | Recipe only | — | Not planned in-tree |
| Lua, Ruby, Swift, Zig | FFI over the C ABI | Recipe only | — | Not planned in-tree |

"Recipe only" is a decision, not an omission: a Python binding maintained here
would require Python tooling in this repository, which the project forbids
([repository structure](../01-architecture/repository-structure.md) §2.1). The
conformance program is the shared oracle — any language that passes the same
checks against the same library is correct.

## 3. What the .NET binding is, and is not

`bindings/csharp/MoonLn.Runtime` targets `netstandard2.0` and `net8.0`, takes no
NuGet dependency, and exposes exactly what the ABI has today:

| Exposed | Not exposed, and why |
| --- | --- |
| `MoonLnLibrary.Load()` | No `Context`, `Module`, `Value`: the runtime has none |
| `Version` with a host-side major check | No runtime-side mismatch check: the host never transmits its version |
| `StatusName(MoonLnStatus)` | No failure classification: that is `Status::failure_class` in Rust, and duplicating it in C# would drift |
| `MoonLnStatus` enum | No exception hierarchy mapped per class: the mapping needs the classification above |
| Typed load errors | No automatic retry, pooling or lifetime management: no handles exist yet |

The binding is ~350 lines. That is the intended size.

## 4. Why not route everything through .NET

`[CONFIRMED]` Measured on the same host as spike S5:

| Start-up of an empty program | Median |
| --- | --- |
| Rust binary, no runtime work | 0.78 ms |
| .NET 8 console app, no runtime work | 33 ms |

Raw output: [s5-dotnet.txt](../../spikes/results/s5-dotnet.txt). A hub design
would add those 32 ms to every Python, Java or Lua process that wanted to call
MoonLn, plus a second garbage collector and a second process model. Moon PlayGame
and Moon Tool both care about start-up; neither would accept it.

## 5. Adding a bridge

A language gets a maintained binding in this repository only when all five are
true:

1. a conformance program exists that runs against the real library and exits
   non-zero on failure — `ffi/tests/abi_call.c` is the template;
2. `tools/archcheck` has a rule for that language's binding, so the binding
   cannot call a symbol the header does not declare;
3. a CI job builds and runs it;
4. a row is added to §2 above, with the number of checks;
5. if the binding changes the scope rules, an ADR supersedes ADR-0015.

Until then, the bridge lives in the language's own ecosystem.

## 6. What the ABI must add before bindings are genuinely useful

`[OPEN]` These are Phase 2 decisions, not binding decisions. Each is listed
because a binding cannot paper over its absence:

| Missing from the ABI | Consequence for every binding |
| --- | --- |
| ~~`moonln_status_class(status)`~~ | Delivered: bindings ask the runtime instead of classifying for themselves |
| ~~`moonln_context_create` / `destroy`~~ | Delivered: `MoonLnContext` is a `SafeHandle` in C# |
| ~~`moonln_module_load` / `unload`~~ | Delivered: a binding can load and run a module |
| ~~`moonln_context_diagnostic`~~ | Delivered: bindings report the message and the IR offset, not just a code |
| A string and byte-span type | Every language invents its own marshalling for anything but `byte[]` |
| Thread and callback rules | Bindings cannot promise safety they cannot verify; the header now documents context-affinity, but callbacks do not exist yet |
| Values other than `i64` | A binding can return an integer and nothing else |

## 7. Deliberately absent

| Absent | Reason |
| --- | --- |
| A binding generator | The surface is nine functions; a generator would still be larger than the bindings, and it would freeze the type mapping before `O-03` is decided |
| A Python, JS or Java binding in this repository | Toolchain and policy: each belongs to its own ecosystem |
| A C# object model over modules and values | Would be a second runtime written in C# |
| A network or IPC bridge | A stable C ABI already solves the problem a protocol would add |
| A .NET-hosted "MoonLn server" | Same reason as the hub rejection in ADR-0015 |
