# ADR-0015 — Language Bridge Scope: C# Is a Binding, Not a Hub

| Field | Value |
| --- | --- |
| Status | **Proposed** |
| Date | 2026-11-29 |
| Decision owners | Runtime lead |
| Related | `C-05`, `D-01`, [ADR-0001](ADR-0001-runtime-language-stack.md), [ADR-0004](ADR-0004-c-abi-boundary.md), [language bridges](../02-interop/language-bridges.md), [`bindings/csharp`](../../bindings/csharp/) |

## 1. Context

The project brief asks for two things that pull in opposite directions:

* other languages must be able to use MoonLn, and .NetMoon is the vehicle for
  .NET interoperability;
* a Luna Script application must not require .NET "simply because .NetMoon
  exists" (`D-01`).

A C# layer is the cheapest way to give a large audience access to the runtime,
and it is also the easiest way to make .NET mandatory by accident: route Python
or JavaScript through a .NET host and the dependency becomes structural, even
though nothing in the C ABI needed it.

Two failure modes have to be ruled out now, before either becomes cheap to
introduce:

1. **C# as the universal hub** — every language talks to .NET, and .NET talks to
   MoonLn. One dependency tree, one garbage collector, one process model for the
   entire ecosystem, and a hard .NET requirement for everyone.
2. **C# as a second runtime** — the binding grows its own value model, its own
   error classification and its own context semantics, until there are two
   implementations of the runtime that disagree in the details.

## 2. Decision

1. **The C ABI is the only entry point.** Every language reaches MoonLn through
   the Tier-1 C ABI in `ffi/include/moonln.h`. No language is routed through
   another language's runtime, and no binding is a prerequisite for another.
2. **C# is the binding for .NET languages.** One maintained assembly,
   `MoonLn.Runtime`, serves C#, F#, VB.NET, PowerShell and any .NET-hosted
   scripting language. It is a P/Invoke shim over the C ABI, checked in under
   `bindings/csharp`, and it takes no NuGet dependency.
3. **The binding is thin by rule.** It may declare only symbols the header
   declares, may not re-implement runtime semantics, and may not model objects
   the runtime does not expose. Where the runtime has not decided something, the
   binding does not decide it either.
4. **No binding generator in v0.1.** Bindings are hand-written against the
   header. A generator is worth writing when the surface is large and stable;
   today it is nine functions and two structs, which is still not enough surface to
   justify a generator.
5. **.NET stays optional, and that is tested.** CI builds and tests the workspace
   with .NET removed from `PATH`, and separately builds and tests the .NET
   binding. Both jobs are required.
6. **Other languages get recipes, not code.** A language without a maintained
   binding gets a documented recipe against the C ABI plus the conformance
   program as a template. Code for each language stays in that language's
   ecosystem, not in this repository.

## 3. Rationale

| Reason | Evidence |
| --- | --- |
| A hub would make .NET a hard requirement, contradicting `D-01` | The `no-dotnet` CI job builds and tests the whole workspace with no .NET on `PATH` |
| A hub is expensive at start-up for programs that do not need it | Measured: an empty .NET 8 console app starts in 33 ms (median), a Rust binary in 0.78 ms — [S5 addendum](../../spikes/results/s5-dotnet.txt) |
| A thin binding is cheap to keep correct | The binding is ~350 lines and its conformance program is 138 checks, most of them derived from the header rather than written by hand |
| Thinness is enforceable, so it will not erode | `tools/archcheck` rejects an entry point the header does not declare, an import without an explicit `EntryPoint`, and any `PackageReference` |
| Each language's binding belongs in that language's community | A Python binding maintained here would need Python tooling in this repository, which the project forbids |

## 4. Consequences

Positive:

* any language can adopt MoonLn without adopting .NET, and the claim is verified
  by CI rather than asserted in a document;
* the binding cannot drift from the ABI without failing the build;
* the surface a language must implement is exactly the header, which is small and
  reviewed.

Negative:

* the .NET binding will lag the ABI until someone updates it; there is no
  generator to absorb a surface change;
* each non-.NET language is on its own for marshalling, so defects will differ
  between languages, and the conformance program is the only shared oracle;
* the binding cannot offer ergonomic .NET types (no `Task`, no LINQ over
  modules) until the runtime exposes the corresponding concepts.

Neutral:

* the binding targets `netstandard2.0` and `net8.0`. Whether both are kept is
  still open (`O-10`), and the cost of keeping both is one `#if`.

## 5. Rejected alternatives

| Alternative | Why rejected |
| --- | --- |
| C# as the universal hub (every language → .NET → MoonLn) | Makes .NET mandatory (`D-01`), adds a second GC and a second process model to every embedding, and costs 33 ms of start-up before any runtime code runs |
| One binding per language, maintained in this repository | Each language brings its toolchain, its test runner and its release cadence into the runtime repository; the repository would become a package zoo |
| A binding generator for every language now | The surface is nine functions; a generator would be more code than the bindings it produces, and it would freeze decisions that are still open |
| An IPC/RPC protocol instead of FFI | Adds a serialization boundary, a daemon and a versioning problem to solve a problem that a stable C ABI already solves |
| C# binding generated from the header by reflection at run time | `DllImport` needs static declarations; runtime lookup would lose type safety and the archcheck rule |

## 6. Enforcement

| Rule | Mechanism |
| --- | --- |
| Only header-declared symbols may be called from C# | `tools/archcheck` (`csharp` module), with unit tests |
| Every import names its `EntryPoint` | Same check: a C# rename cannot change the C symbol |
| The binding takes no package reference | Same check, on `.csproj` files |
| Marshalling matches the header | `bindings/csharp/MoonLn.Runtime.Tests`, 138 checks against the real library |
| .NET is not required by the runtime | CI job `no-dotnet` |
| The binding works when .NET is present | CI job `csharp` |

## 7. Open questions

* `O-10`: whether .NetMoon is host-side or guest-side is unaffected by this ADR,
  which only covers the binding's shape.
* Whether the binding should eventually ship as a NuGet package signed by Luna
  Productions, or be consumed from source. Packaging is a distribution decision,
  not an architectural one.
* Whether a maintained C++ RAII wrapper should exist in-tree, as ADR-0004 already
  asks. This ADR does not answer it; the C++ conformance program exists, but it
  is a test, not a wrapper.
