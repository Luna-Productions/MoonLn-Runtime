# Luna Script Bootstrap: What the Runtime Owes Before the Language Can Exist

`[CONFIRMED]` Luna Script is **not part of MoonLn**. It is a separate project with
its own repository, its own specification and its own release cadence. MoonLn is
the platform it runs on.

This document exists because the two projects have to start in a defined order.
The language cannot be compiled until the runtime can load something, and the
runtime should not grow language features while the language is still undecided.
It records what is already in place, what MoonLn owes, and what Luna Script can
start on today without waiting.

The integration strategy itself — what "first-class" means, the ownership split
and the intrinsic model — is in
[luna-script-integration.md](luna-script-integration.md). This document is the
checklist that decides when work can start.

## 1. The boundary

```
Luna Script project                     MoonLn
─────────────────────                   ─────────────────────────────
source text                             nothing: the runtime never sees source
lexer, parser, AST                      nothing
type checker                            nothing
lowering ────── MoIR ──────────────────► verifier (owns the format)
                                        loader, execution, GC, capabilities
                                        intrinsics (owns names and semantics)
standard library                        nothing
debug info ────────────────────────────► consumer
```

`[CONFIRMED]` Nothing in the left column belongs in this repository. A runtime
that parses its primary language stops being a runtime and becomes a language
implementation with a plugin system, which is the fragmentation the project
exists to prevent (`R-01`).

## 2. What exists today

| Prerequisite | State |
| --- | --- |
| A stable ABI to call | Two functions implemented, rest declared |
| ABI version negotiation | Implemented, host-side comparison |
| Status codes and names | Implemented, 0-12 frozen |
| A conformance program a language can copy | `ffi/tests/abi_call.c`, `abi_call_cpp.cpp`, `bindings/csharp` |
| Error model (classes, poisoning) | Specified in [error-model.md](error-model.md) and implemented in the ABI (`moonln_status_class`, `moonln_context_diagnostic`, poisoning) |
| Intrinsic catalogue | Specified as a process, no catalogue |

That is everything. There is no verifier, no loader, no execution engine, no
heap, no context. §3 lists what is missing.

## 3. What MoonLn owes Luna Script

`[RECOMMENDED]` In dependency order. Nothing later in this list is useful before
everything earlier exists.

| # | Deliverable | Blocked by | Phase |
| --- | --- | --- | --- |
| 1 | `moonln_context_create` / `destroy` | Handle table design | 2 |
| 2 | `moonln_status_class` | — (pure function, can ship first) | 2 |
| 3 | MoIR definition and textual form | ADR-0005 | 2 |
| 4 | MoIR verifier, with a rejection for every rule | 3 | 2 |
| 5 | Module container format | ADR-0005 | 2 |
| 6 | `moonln_module_load` / `unload` | 1, 4, 5 | 2 |
| 7 | Execution of a module that does nothing | 6 | 3 |
| 8 | Intrinsic catalogue v0, with signatures | ADR-0007 | 3 |
| 9 | Value marshalling across the boundary | ADR-0003 (representation) | 3 |
| 10 | Diagnostics with a source span | ADR-0014 | 3 |
| 11 | Capability declarations in the manifest | ADR-0006 | 3 |

`[OPEN]` Items 3-5 are the real gate. Until the IR and the container format are
decided, a compiler cannot target the runtime, and any compiler written earlier
would be rewritten. That is why ADR-0005 is a Phase 2 deliverable and not a
Phase 1 one.

## 4. What Luna Script can start on today

`[CONFIRMED]` The front-end does not need the runtime. Work that is unblocked
right now:

| Work | Needs from MoonLn | Why it can start |
| --- | --- | --- |
| The language specification | Nothing | It is a language document |
| Lexer and parser | Nothing | Source text in, AST out |
| Type checker | Nothing | AST in, typed AST out |
| An IR *proposal* for review | The verifier's requirements | ADR-0005 is written jointly |
| A conformance corpus of programs | Nothing | Source text plus expected behaviour |
| A reference interpreter for the corpus | Nothing | Slow is acceptable for a reference |

`[RECOMMENDED]` Write the reference interpreter in the Luna Script project, not
here. It is the oracle that decides what a program means; the runtime's AOT and
interpreter must match it, and an oracle that lives inside the implementation
being tested proves nothing.

## 5. What MoonLn must not do for Luna Script

| Temptation | Why it is refused |
| --- | --- |
| Ship a parser "just for tooling" | The language owns its grammar; two parsers means two dialects |
| Add a `luna_*` symbol to the ABI | The ABI is language-neutral; a language-specific symbol makes every other language second class |
| Special-case Luna Script in the verifier | The verifier is the arbiter precisely because it does not know who emitted the IR |
| Bundle the standard library | The runtime provides intrinsics; the library is the language's |
| Treat Luna Script as the only consumer | .NetMoon, Moon PlayGame and Moon Tool use the same ABI and must not regress |

## 6. Definition of the first integration

`[RECOMMENDED]` The first end-to-end milestone, in terms a reviewer can check:

1. a Luna Script program that prints one line compiles to a module;
2. `moonln_module_load` accepts it and the verifier reports no diagnostic;
3. executing it prints that line and exits with status `MOONLN_OK`;
4. the same module runs with no .NET installed;
5. a module with one deliberate verifier violation is rejected with a diagnostic
   naming the offending construct, and nothing executes.

Nothing before step 5 counts: a runtime that accepts a bad module is not a
platform. That is the criterion this document exists to fix.

## 7. Derivatives

`[CONFIRMED]` Luna Script is a language family, not one implementation. Luna
Script Web and Luna Script Core are examples, not specifications, and a
derivative does not have to be built by Luna Productions.

A derivative is supported by the runtime only through mechanisms that are
language-neutral: intrinsics with stable names, capability declarations in the
manifest, and the conformance levels in
[derivative-language-architecture.md](derivative-language-architecture.md). The
runtime never learns the name of a derivative.

## 8. Open questions

| Question | Owner | Phase |
| --- | --- | --- |
| Is MoIR typed or untyped at the boundary? | Joint | 2 |
| Textual MoIR: is it normative, or a debugging aid? | MoonLn | 2 |
| Does the container carry source text for diagnostics? | Joint | 2 |
| Which intrinsics are v0? | Luna Script proposes | 3 |
| Does the language own its object layout, or request it? | Joint (`O-04`) | 3 |
