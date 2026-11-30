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
| A stable ABI to call | Nine functions implemented and exercised from C, C++ and C# |
| ABI version negotiation | Implemented, host-side major comparison |
| Status codes and names | Implemented, 0-12 frozen |
| A conformance program a language can copy | `ffi/tests/abi_call.c`, `abi_call_cpp.cpp`, `bindings/csharp` |
| Error model (classes, poisoning) | Specified in [error-model.md](error-model.md) and implemented in the ABI (`moonln_status_class`, `moonln_context_diagnostic`, poisoning) |
| A verifier | Implemented: five rules, every rejection carries an IR offset and a message |
| A module container format | Implemented: [MoIR v0](moir-v0.md) — magic, version, flags, count, instructions |
| A loader and an execution engine | Implemented: `moonln_module_load` / `run` / `unload`, eight `i64` opcodes, a step budget |
| A published conformance suite | [MoIR v0 conformance vectors](moir-v0-conformance.md), 16 rows, executed by the runtime's own tests |
| Intrinsic catalogue | Specified as a process, no catalogue |

`[CONFIRMED]` What v0 still does not have is what a real language needs first: no
calls, no memory, no aggregates, no heap, no garbage collector, no imports and no
host calls. A module can compute an integer and return it; it cannot print, allocate
or invoke anything. That gap, not the ABI, is what §3 is about.

## 3. What MoonLn owes Luna Script

`[RECOMMENDED]` In dependency order. Nothing later in this list is useful before
everything earlier exists.

| # | Deliverable | Blocked by | Phase | State |
| --- | --- | --- | --- | --- |
| 1 | `moonln_context_create` / `destroy` | Handle table design | 2 | Done |
| 2 | `moonln_status_class` | — (pure function, can ship first) | 2 | Done |
| 3 | MoIR definition and textual form | ADR-0005 | 2 | Done for v0; the binary form is normative, the listing is a debugging aid |
| 4 | MoIR verifier, with a rejection for every rule | 3 | 2 | Done, five rules |
| 5 | Module container format | ADR-0005 | 2 | Done, `MLIR` header |
| 6 | `moonln_module_load` / `unload` | 1, 4, 5 | 2 | Done |
| 7 | Execution of a module that does nothing | 6 | 3 | Done, and of a module that returns a value |
| 8 | Intrinsic catalogue v0, with signatures | ADR-0007 | 3 | Not started: no catalogue exists |
| 9 | Value marshalling across the boundary | ADR-0003 (representation) | 3 | Not started: the ABI carries `i64` only |
| 10 | Diagnostics with a source span | ADR-0014 | 3 | Partly: an IR offset, no source span |
| 11 | Capability declarations in the manifest | ADR-0006 | 3 | Not started: no manifest |

`[CONFIRMED]` Items 1-7 were the original gate and they are satisfied. A compiler can
target MoIR v0 today and be accepted or rejected by the real verifier; that is what
the conformance suite in §4 exists to prove. Item 8 is the next gate, and it is the
one that makes a language usable rather than merely compilable: without intrinsics
a program can compute but cannot observe anything.

`[OPEN]` Items 8-11 all wait on decisions that are still Proposed: the intrinsic
catalogue (ADR-0007), the value representation (ADR-0003 / `O-03`), the diagnostic
span format (ADR-0014) and the capability model (ADR-0006). Do not implement any of
them against a guess.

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
| Running the published conformance suite | A built runtime | [moir-v0-conformance.md](moir-v0-conformance.md) is a table of images and outcomes; any language can execute it |
| A MoIR v0 back end | Nothing | The format, the verifier rules and the traps are specified and enforced today |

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

`[RECOMMENDED]` One substitution is needed before this can be attempted: v0 has no
host calls, so "prints one line" has nothing to call. Until the capability model
(ADR-0006) and the intrinsic catalogue (ADR-0007) exist, the checkable form of steps
1 and 3 is "returns the value the language's entry point produced, and the host reads
it from the ABI". That is a smaller milestone, and it is achievable now — the
conformance suite is the same shape.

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
