# Derivative Language Architecture

Luna Script is intended to become a language *family* (`C-09`). Third parties
must be able to specialise it without forking the runtime, fragmenting semantics,
or requiring Luna Productions to maintain their work (`C-11`).

This document defines the vocabulary, the extension points, the compatibility
contract and the governance that make that possible.

## 1. Vocabulary

| Term | Definition | Example |
| --- | --- | --- |
| **Luna base** | The reference language: grammar, semantics, standard library baseline. | `Luna Script` |
| **Profile** | A configuration of the base language for a domain: enabled features, standard library set, capability defaults, target constraints. Changes *availability*, not semantics. | `web`, `core`, `base` |
| **Dialect** | A language that adds or restricts syntax or semantics while preserving Luna identity and source compatibility with the base for the common subset. | a community dialect adding a query syntax |
| **Derivative** | Umbrella term for a profile-based or dialect-based specialisation. | `Luna Script Web` |
| **Independent language** | A specialised language that targets MoIR but makes no Luna source-compatibility claim; it may sit at a different abstraction level and may mirror an external ecosystem. | a Rust- or JavaScript-flavoured language on MoonLn |
| **Fork** | A divergent language that does not accept the compatibility contract. Not supported by this architecture; it is simply another language. | — |

The distinction matters: profiles need no compiler changes, dialects do. Most
"derivatives" in practice should be profiles plus libraries — that is the cheap,
robust path.

## 2. The compatibility contract

A derivative may call itself Luna-compatible only if it satisfies all five
dimensions. Each is testable.

| Dimension | Requirement | Test |
| --- | --- | --- |
| **Source** | Every program valid in the base subset compiles unchanged and behaves identically. | Base conformance suite passes. |
| **IR** | Output is standard MoIR, verified by the shared verifier. | Verifier acceptance, no private opcodes; the [published conformance vectors](moir-v0-conformance.md) are the runtime-side part of this test. |
| **Runtime** | Uses the unmodified runtime ABI; no runtime patches required. | Runs on a stock MoonLn build. |
| **Capability** | Declares capabilities using the shared namespacing rules; does not gain implicit authority. | Manifest validation, grant checks. |
| **Behaviour** | Observable results for the base subset match the reference implementation, including error cases. | Differential tests against the reference. |

A derivative that needs a runtime patch to work is not a derivative; it is a
fork, and it violates `D-05`.

### 2.1 Two classes of derivative

`[CONFIRMED C-30, C-31]` The five dimensions above define a **Luna-compatible**
derivative: one that claims Luna source compatibility. The owner's direction adds a
second class, and the difference is a contract difference, not a naming one.

| Class | Claims | Must satisfy | May differ in |
| --- | --- | --- | --- |
| **A — Luna-compatible** | Source compatibility for the base subset | All five dimensions in §2 | Availability (profile) or extension set (dialect), never base behaviour |
| **B — Independent language** | Standard MoIR and the stock runtime only | IR, runtime and capability dimensions; its own source and behaviour specifications | Everything else: abstraction level, type system, memory model, error model |

Class B is what `C-30` makes explicit: a language may target MoonLn without
inheriting Luna Script's abstraction level, and its compatibility with MoonLn is
"desirable but not required to be maximal". It still may not fork the runtime
(`D-05`), and it still may not use a private opcode — the verifier is the arbiter
for both classes.

The consequence for the runtime is a design constraint, not a documentation note:
a Class B language that wants linear memory and manual lifetimes must be expressible
without the managed heap. That is `O-16`, and it has to be settled before MoIR v1 is
frozen ([alignment audit §7](../00-audit/architectural-alignment-audit.md#7-derivative-language-requirements)).

## 3. Extension points

Ordered from cheapest and safest to most invasive. A derivative should use the
lowest-numbered point that solves its problem.

| # | Extension point | Mechanism | Compiler change? | Runtime change? | Risk |
| --- | --- | --- | --- | --- | --- |
| E1 | **Library** | Ordinary Luna libraries | No | No | None |
| E2 | **Profile** | Manifest fields selecting features, stdlib set, capability defaults, target | No (configuration only) | No | Low |
| E3 | **Capability provider** | New namespaced host services registered through the host API | No | No | Low |
| E4 | **Intrinsic extension** | New `moonln.*` intrinsic added to the catalogue | Yes (emit it) | Yes (implement it) | Medium — needs both projects' review |
| E5 | **Compiler plugin** | Front-end passes: AST validation, lowering, optimisation, new syntax lowering to base IR | Yes | No | Medium |
| E6 | **Dialect** | A named set of plugin passes plus profile, declared in the manifest | Yes | No | Medium–High — semantic divergence |
| E7 | **Runtime fork** | Modified runtime | Yes | Yes | **Not supported** |

E4 is the only point that requires runtime change, and it is deliberately
centralised: a community derivative that needs a new intrinsic must convince the
runtime owners that the operation belongs in the core catalogue. This is the
price of not fragmenting the runtime, and it is cheaper than the alternative.

## 4. Manifest fields (proposal)

```toml
# Illustrative. Field names are proposals, formalised in Phase 2/6.
[luna]
edition   = "1"                 # base language edition
profile   = "web"               # profile name; "base" if none
dialect   = "acme.query/1"      # optional; dialect id + major version
requires  = ["luna.base@1"]     # compatibility claims, machine-checked
```

The manifest lets the runtime and the tooling answer three questions without
running the code:

1. Does this module require language features this runtime's compiler supports?
2. Does this module require intrinsics that exist in this runtime version?
3. Does this module need capabilities the Context did not grant?

## 5. Conformance levels

`[RECOMMENDED]` Three levels, self-certified or verified, recorded in the
manifest and in the registry:

| Level | Claim | Evidence |
| --- | --- | --- |
| **L1 — Compatible** | Base subset source compatibility; standard MoIR; stock runtime | Base conformance suite passes; the runtime half of it is [published](moir-v0-conformance.md) and executable today |
| **L2 — Extended** | Adds features; base subset unchanged; declares extensions | Base suite + extension suite + manifest of additions |
| **L3 — Divergent** | Deliberately changes base behaviour | Cannot claim Luna compatibility; must rename |

The registry entry states the level, the edition it targets, the runtime versions
tested, and the contact. Verification is a CI job the derivative runs against a
published runtime release, not a manual audit by Luna Productions.

## 6. Governance

| Rule | Purpose |
| --- | --- |
| Dialect ids are namespaced and registered (`vendor.name/major`) | Avoid collisions without a central authority for every name. |
| Only Luna Productions may use "Luna Script" as a product name unqualified; derivatives must qualify it (`Luna Script Web`, `Acme Luna`) | Brand clarity; see `O-12`. |
| A dialect major version is immutable; behaviour changes require a new major | Reproducibility. |
| Extensions must be declared in the manifest, never implicit | Tooling can reason about a module statically. |
| Removal of an extension follows a deprecation window announced in the registry | Protects users. |
| The base conformance suite is public and versioned | Third parties can test without asking permission. The runtime's half exists as [MoIR v0 conformance vectors](moir-v0-conformance.md); the language's half belongs to the Luna Script project. |

## 7. Case studies

These are *conceptual examples* from the brief, not specifications (`C-19`).

### 7.1 Luna Script Web

| Aspect | Design |
| --- | --- |
| Profile | `web`: web-oriented standard library, HTTP/JSON/template capabilities enabled by default, filesystem reduced |
| Extension points used | E1 (libraries), E2 (profile), E3 (web capability namespaces), possibly E4 for a request/response intrinsic |
| Target | Native server binary and/or browser `wasm32` — `O-06` decides |
| Runtime impact | None beyond capability providers, unless the browser profile requires scheduler/GC adjustments |
| Compatibility claim | L1/L2 |

The important property: the web specialisation lives in libraries, capabilities
and a profile. The runtime stays the same runtime that PlayGame uses.

### 7.2 Luna Script Core

| Aspect | Design |
| --- | --- |
| Profile | `core`: numerics-heavy standard library, SIMD/intrinsic surface, AOT required, interpreter allowed only for tooling |
| Extension points used | E2 (profile), E4 (numeric and SIMD intrinsics), possibly E5 for loop/vectorisation passes |
| Runtime impact | New intrinsics; AOT backend maturity; deterministic floating-point policy |
| Compatibility claim | L1/L2 |

This is the case where the runtime roadmap must be honest: "performance-critical"
means AOT quality and intrinsic coverage are product requirements, not later
optimisations (`R-06`).

### 7.3 A community dialect

Example: a DSL-flavoured dialect adding a query syntax, lowered by an E5 plugin
to base IR. It needs no runtime change, declares `dialect = "acme.query/1"`, and
ships its own conformance results. This is the path `C-11` is about.

## 8. Anti-patterns

| Anti-pattern | Why it is rejected |
| --- | --- |
| Forking the runtime to add one operation | Guarantees ecosystem fragmentation (`R-01`). |
| Private IR opcodes | Breaks the verifier contract and every tool. |
| Changing base semantics silently inside a profile | Profiles configure, they do not redefine. Use a dialect with a new major. |
| Requiring a patched compiler to consume standard modules | Breaks source compatibility claims. |
| Encoding dialect behaviour in the runtime ("if dialect == X") | Turns the runtime into a switchboard and multiplies test matrices. |
| Publishing a derivative as "Luna Script" without qualification | Brand and trust problem; see `O-12`. |

## 9. Open questions

| ID | Question | Impact |
| --- | --- | --- |
| `O-05` | Which language features exist in the base (generics, traits, effects)? | Determines how much is profile vs dialect. |
| `O-06` | Is the browser target on the critical path? | Determines whether a wasm profile is a first-class derivative concern. |
| `O-12` | Naming/trademark policy for derivatives. | Determines governance text and registry rules. |
| `O-13` | Is the derivative registry operated by Luna Productions or a static, Git-hosted list? | Centralised control vs low operational cost. |
| `O-14` | May a dialect add syntax, or only restrict and annotate the base language? | Determines the compiler plugin API surface and how much tooling must support. |
| `O-16` | May a module declare a non-managed memory model (`linear`), and how do the two models interoperate? | Decides whether Class B languages can exist on MoonLn without a fork; see [ADR-0018](../03-decisions/ADR-0018-module-memory-models.md). |
| `O-17` | How is MoIR extended: declared features within a version, or one version per change? | Determines what a derivative can rely on and how an older runtime rejects a newer module; see [ADR-0017](../03-decisions/ADR-0017-moir-evolution.md). |
