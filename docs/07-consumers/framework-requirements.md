# What the Moon Frameworks Need From the Runtime

| Field | Value |
| --- | --- |
| Status | Proposal — derived from each framework's stated role, **not yet confirmed with its team** |
| Related | `C-01`, `C-02`, `C-13`, `O-02`, [dependency model](../01-architecture/dependency-model.md), [roadmap](../04-roadmap/development-roadmap.md) |

MoonLn exists to serve four frameworks and one language. This document states what
each of them needs, so that the runtime is built against demand instead of
anticipation.

**Read the status line before quoting anything here.** Every requirement below was
derived from the framework's role and from the runtime's own constraints. None of
it has been reviewed with the Moon Tool, Moon PlayGame, MoonApp or .NetMoon teams,
because their repositories are not reachable from this environment (`O-02`). Treat
each row as a question to put to its lead, not as an agreed contract. A requirement
that turns out to be wrong is cheap to delete now and expensive to delete after it
has shaped an ABI.

## 1. The rule that applies to all of them

Every Moon framework uses MoonLn as its runtime. None of them implements a second
runtime, a second module format, a second value representation or a second
collector. When a framework needs something the runtime does not do, the answer is
either an extension point in MoonLn or a documented decision that the framework
does it *above* the runtime in its own layer — never a parallel engine.

That rule is what makes the ecosystem coherent, and it is also what makes this
document necessary: a framework that is blocked waits for the runtime, so the
runtime has to know what it is blocking.

## 2. Moon Tool — development tools framework

| Needs | Why | Runtime capability that provides it |
| --- | --- | --- |
| Verify without executing | A formatter, linter or editor plugin must reject a broken module quickly | `moonln_module_load` (decode + verify, no run) |
| Deterministic diagnostics with an offset | An editor shows an error on a line, not a status code | `moonln_context_diagnostic`, `ir_offset`, message |
| Fast startup and small footprint | Tools are spawned per keystroke or per file in a loop | Benchmarked context create/destroy and module load |
| A stable module format | Tools are released independently of the runtime | MoIR is versioned and Tier 1 |
| Inspection of a module without running it | Disassembly, size reports, dependency listing | Partly: `moonln inspect` disassembles with byte offsets; size and dependency reports, and an API a tool can call without spawning the CLI, need `moonln-debug` (roadmap 2.7) |

**Must not** implement its own parser, verifier or IR. A second verifier is a
second answer to "is this valid", and the two will disagree.

## 3. Moon PlayGame — game development framework

| Needs | Why | Runtime capability that provides it |
| --- | --- | --- |
| Predictable frame times | A collector pause in the middle of a frame is a dropped frame | Bounded-pause GC (`O-04`), measured pause distribution, not an average |
| Deterministic simulation | Replays and networked play need identical results from identical inputs | Deterministic mode as a Context property (ADR-0003), no wall-clock or address-dependent behaviour in the guest |
| Ahead-of-time compilation | Consoles and mobile platforms reject JIT at certification | `moonln-aot` (Phase 4) |
| Fast host↔guest calls | A game calls into scripted behaviour thousands of times per frame | A call ABI that does not allocate per call; measured, not assumed |
| Asset and module streaming | Content is loaded and unloaded during play | Loader with unload (Phase 2) and a handle model that reports stale references instead of dangling them |
| Threading | Job systems need to run scripted work on worker threads | Documented thread model and per-context affinity; multi-context execution |

**Must not** embed a scripting engine of its own "just for gameplay". That is the
duplication this architecture exists to prevent.

## 4. MoonApp — application development framework

| Needs | Why | Runtime capability that provides it |
| --- | --- | --- |
| Sandboxing by default | Applications run third-party code | Capability model, deny by default (architecture spec §9, Phase 2) |
| Cancellation and timeouts | A hung app must be stoppable without killing the process | Cancellation in the budget service (`MOONLN_E_CANCELLED`) |
| Long-running processes | An app lives for days | Collector and handle table that do not leak across reloads; observability |
| Hot update of a module | Ship a fix without restarting | Unload and reload with generation-checked handles (implemented for v0) |
| Small deployment footprint | Desktop and embedded targets | No mandatory .NET, no mandatory JIT, static linking supported |

**Must not** route application logic through the .NET runtime because .NetMoon
exists. A MoonApp that does not use .NetMoon must not load it (ADR-0015).

## 5. .NetMoon — .NET interoperability and integration layer

| Needs | Why | Runtime capability that provides it |
| --- | --- | --- |
| A stable C ABI | It is the only supported path for non-Luna languages | Nine functions today, versioned, with a symbol-surface test |
| Lifetime safety on the .NET side | A finaliser must not free a context in use | `SafeHandle` in the binding; ref-counted marshalling (implemented) |
| Diagnostics as data | .NET exceptions must carry a status and a message | `MoonLnStatusException` over `moonln_context_diagnostic` (implemented) |
| Reverse interop | Managed code calling into the runtime, and the runtime calling managed callbacks | Not implemented: needs the callback rules and a capability for host calls |
| No .NET dependency in the runtime | A Luna Script app must not need .NET | Enforced by CI: the `.NET-free build` job and `archcheck` |

**Must not** become the hub every other language goes through. That would make
.NET mandatory for Python, Java or Go, which is exactly what ADR-0015 rejects.

## 6. Luna Script — the language

Luna Script is not a consumer of the runtime in the same sense as the frameworks:
it is the language the runtime is built for. Its requirements are therefore
first-class and are specified in [Luna Script integration](../02-interop/luna-script-integration.md)
and [derivative architecture](../02-interop/derivative-language-architecture.md).

The short version of what the runtime owes the language, in dependency order:

1. values beyond `i64` — numbers, strings, records, closures (`O-03`);
2. a heap and a collector with bounded pauses (`O-04`);
3. calls, frames and exceptions, which need a calling convention;
4. source maps, so a diagnostic points at Luna Script source rather than at a byte
   offset;
5. a stable extension surface for derivatives — the runtime must not have to be
   forked to specialise the language.

None of these exist yet. That is the honest answer to "can Luna Script run on
MoonLn today": no, and the first blocker is `O-03`.

What a compiler *can* do today is smaller and real: emit [MoIR v0](../02-interop/moir-v0.md)
for a program that computes one `i64` and returns it, and check itself against the
[published conformance vectors](../02-interop/moir-v0-conformance.md). That is the
runtime half of the language conformance suite, and it is executable now.

## 7. Cross-cutting demands, ranked

If the runtime can only satisfy some of this in the next phase, the order below is
the recommendation, with the reason:

| Rank | Demand | Serves | Why it comes here |
| --- | --- | --- | --- |
| 1 | Value representation (`O-03`) | Luna Script, all frameworks | Nothing beyond arithmetic can be expressed without it; it also decides the ABI's type mapping |
| 2 | Heap and collector (`O-04`) | Luna Script, MoonApp, Moon PlayGame | Memory is the next thing every framework needs, and its pause behaviour constrains PlayGame |
| 3 | Capabilities | MoonApp, .NetMoon | Sandboxing is a security property, not a feature; retrofitting it is expensive |
| 4 | AOT | Moon PlayGame | Certification on consoles and mobile |
| 5 | Inspection and debug API | Moon Tool | Tools can start with the diagnostic record; they cannot start without the module format |
| 6 | Reverse interop and callbacks | .NetMoon | Needed for a .NET UI calling into scripted logic, but after the value model exists |

## 8. What MoonLn must not become

| Temptation | Why it is refused |
| --- | --- |
| A UI toolkit | MoonApp owns that |
| A build system or package registry | Moon Tool owns tooling; a registry is a service, not a runtime |
| A .NET hosting layer | .NetMoon owns that, and the runtime must not require it |
| A language | Luna Script is the language; the runtime executes what a compiler produces |
| A game engine | Moon PlayGame owns that |

## 9. Open questions for each lead

These cannot be answered from this repository, and each one changes a runtime
decision. They are listed so they are asked rather than assumed:

1. **Moon Tool** — does a tool need to *execute* a module, or only verify and
   inspect it? The answer decides whether the inspection API must be richer than
   the run API.
2. **Moon PlayGame** — what is the maximum acceptable collector pause, in
   milliseconds, on the weakest target? The answer decides the collector design.
3. **Moon PlayGame** — is JIT acceptable on any target, or must every target be
   AOT? The answer decides whether `moonln-jit` is worth building at all.
4. **MoonApp** — which capabilities must be denied by default in the first
   release? The answer decides the first provider set.
5. **.NetMoon** — which .NET versions must be supported, and is .NET Framework
   4.8 still in scope? The answer decides whether `netstandard2.0` stays.
6. **All** — which of these frameworks currently embeds a scripting engine or a
   second runtime? That is the migration cost, and it is the real measure of
   whether this architecture is worth its price.
