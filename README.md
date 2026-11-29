<p align="center">
  <img src="assets/brand/moonln-logo.svg" alt="MoonLn" width="420">
</p>

# MoonLn

MoonLn is the central runtime of the Moon ecosystem and the execution foundation
for Luna Script. It loads compiled modules, manages their memory, schedules their
work, mediates access to the outside world through capabilities, and exposes one
stable boundary to every host that embeds it.

```
MoonLn        central runtime
Moon Tool     development tooling
Moon PlayGame game framework
.NetMoon      .NET interoperability
MoonApp       application framework
```

Luna Script has first-class, native integration with MoonLn. Other languages
participate through .NetMoon and the C ABI. A Luna Script application does not
require .NET.

## Status

**Phase 0 — architecture baseline. There is no runtime code in this repository
yet.**

The repository was audited and found to contain only a licence and a one-line
README (see [docs/00-audit/repository-audit.md](docs/00-audit/repository-audit.md)).
This documentation set is the first deliverable. Implementation starts only after
the fundamental decisions below are reviewed and accepted, which is the explicit
requirement of the project brief.

Nothing in this repository claims that a feature exists. Confirmed requirements,
technical recommendations and open decisions are labelled throughout
(`CONFIRMED` / `RECOMMENDED` / `OPEN`), and every ADR is currently **Proposed**.

Two things are already checkable rather than merely described:

* the Tier-1 C ABI contract in [`ffi/include/moonln.h`](ffi/include/moonln.h)
  (types, status codes, version negotiation — declarations only), compiled as
  C11 and C++17 by CI, with its layout asserted in
  [`ffi/tests/abi_smoke.c`](ffi/tests/abi_smoke.c);
* the documentation itself, validated by
  [`tools/doccheck`](tools/doccheck/) (Rust, no dependencies) on every push
  (links, anchors, tables, requirement ids, reachability, ADR coverage).

The visual identity has been refactored alongside the documentation: the logo is
now a vector system with light, dark and monochrome variants, and the
inconsistencies found in the previous artwork are recorded in
[docs/05-brand/identity.md](docs/05-brand/identity.md).

## Architecture at a glance

```
L5  host & bindings   moonln-host · moonln-abi (C) · C# binding · debugger · CLI
L4  services          capability providers · schedulers · tracing sinks
L3  execution         interpreter · AOT (Cranelift) · JIT (deferred)
L2  code & loading    MoIR · verifier · package loader
L1  core              values · heap · GC · handles · contexts
L0  abi types         POD layout · error codes · versions
```

* One runtime for every Moon framework; frameworks add libraries and
  capabilities, never executors.
* One C ABI as the universal boundary; Rust and C# surfaces sit on the same
  behaviour.
* Deny-by-default capabilities; no ambient authority.
* .NET is optional in both build and run time.

Read [the architecture specification](docs/01-architecture/architecture-specification.md)
for the full picture, or [the dependency model](docs/01-architecture/dependency-model.md)
for the diagrams.

## Key decisions

| Decision | Status |
| --- | --- |
| [ADR-0001](docs/03-decisions/ADR-0001-runtime-language-stack.md) — Rust primary, C for the ABI, C# for .NetMoon | Proposed |
| [ADR-0002](docs/03-decisions/ADR-0002-execution-model.md) — interpreter baseline + Cranelift AOT, JIT deferred | Proposed |
| [ADR-0003](docs/03-decisions/ADR-0003-memory-management.md) — precise non-moving tracing GC, handles across the ABI | Proposed |
| [ADR-0004](docs/03-decisions/ADR-0004-c-abi-boundary.md) — single C ABI as the stable boundary | Proposed |
| [ADR-0014](docs/03-decisions/ADR-0014-errors-and-diagnostics.md) — failures are values; traps are not exceptions; a panic poisons the Context | Proposed |

The comparison behind ADR-0002 is in
[execution-model-comparison.md](docs/03-decisions/execution-model-comparison.md).

## Documentation

| Start here | |
| --- | --- |
| [Documentation index](docs/README.md) | Reading order and deliverable traceability |
| [Repository audit](docs/00-audit/repository-audit.md) | What exists today, and what does not |
| [Requirements and risks](docs/00-audit/requirements-and-risks.md) | Confirmed requirements, assumptions, open decisions, risk register |
| [Architecture specification](docs/01-architecture/architecture-specification.md) | The design |
| [Component boundaries](docs/01-architecture/component-boundaries.md) | Who owns what |
| [Repository structure](docs/01-architecture/repository-structure.md) | Proposed layout |
| [Interoperability](docs/02-interop/interoperability-design.md) | C ABI and .NetMoon |
| [Error model](docs/02-interop/error-model.md) | Status codes, traps, diagnostics, what survives a failure |
| [Luna Script integration](docs/02-interop/luna-script-integration.md) | Native integration contract |
| [Derivatives](docs/02-interop/derivative-language-architecture.md) | Profiles, dialects, compatibility |
| [Roadmap](docs/04-roadmap/development-roadmap.md) | Phases, gates, exit criteria |
| [Brand](docs/05-brand/identity.md) | Logo system, palette, and the audit of the previous artwork |
| [Contributing](CONTRIBUTING.md) | How to propose a change, and the checks to run |
| [Security](SECURITY.md) | Reporting, scope, and the security model |

## Contributing to the architecture

Architectural changes are made through ADRs
([process and template](docs/03-decisions/ADR-index.md#5-process)). A code change
that crosses a boundary described in
[component-boundaries.md](docs/01-architecture/component-boundaries.md) is an
architecture change and needs an ADR first.

No implementation is merged before the Phase 1 decision gate closes.

## Licence

Apache License 2.0 — see [LICENSE](LICENSE).