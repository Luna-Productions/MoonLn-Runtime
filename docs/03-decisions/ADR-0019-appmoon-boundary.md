# ADR-0019 — AppMoon boundary: negotiation is host-side, not runtime-side

| Field | Value |
| --- | --- |
| Status | Proposed |
| Date | 2026-11-30 |
| Decision owners | Project owner |
| Related | `C-04`, `C-06`, `C-26`, `C-27`, `C-31`, `D-02`, `AL-14`, `O-18`, [alignment audit §8](../00-audit/architectural-alignment-audit.md) |

## 1. Context

The brief introduces AppMoon as a separate pillar: it negotiates interoperability
between frameworks and libraries — MoonWeb and React are the example — by having
each side present its components, APIs, properties, events and capabilities and
then establishing a contract between them. AppMoon preserves each framework's
identity and autonomy, and the developer makes the final decision.

The brief also states two hard constraints: AppMoon must not automatically become a
dependency of the MoonLn Runtime (`C-27`), and MoonLn must not select, replace or
discover frameworks on the developer's behalf.

At the baseline commit the repository did not contain AppMoon anywhere. Its
requirements register listed MoonApp — the application framework — and nothing else
(`C-04`). The two names are the same two words in the opposite order, which is a
documentation hazard before it is a technical one. The register, glossary and this
ADR now record AppMoon; the naming decision itself is still the owner's (`O-18`).

Without a written boundary, three things follow naturally and all of them are
wrong: an `appmoon` crate appears inside the workspace, the loader grows a
"framework discovery" step, and the ABI grows a negotiation call. Each would make
the runtime a component model, which contradicts neutrality (`C-06`) and turns a
product concern into a core dependency.

## 2. Decision

1. **AppMoon is an L6 ecosystem component.** It consumes MoonLn's public contracts
   and lives in its own repository. No crate, module, feature flag, symbol or
   configuration key in this workspace may be named for it.
2. **MoonLn provides three primitives and no more:** the C ABI, opaque host handles
   for foreign objects, and namespaced capability identifiers. Everything else
   AppMoon needs it defines itself.
3. **MoonLn has no component model, no discovery, no registry and no negotiation
   protocol.** There is no API that enumerates frameworks, no call that chooses a
   provider, and no loader step that resolves one.
4. **Any descriptor format is AppMoon's.** If AppMoon needs to describe a
   component, a property, an event or a capability contract, the format is
   specified, versioned and published by AppMoon. MoonLn neither reads nor
   validates it.
5. **The runtime may refuse; it may not choose.** A capability that was not granted
   fails with a stable status (`MOONLN_E_CAPABILITY_DENIED`, already declared).
   That is the entire extent of the runtime's opinion about which framework is in
   use.

## 3. Rationale

The boundary follows from what MoonLn is for. A runtime executes programs and
mediates their access to the outside world; it does not know what a UI component is,
and the moment it does, every framework must be expressed in the runtime's terms.
That is precisely the "runtime learns the name of a derivative" anti-pattern the
[derivative architecture §8](../02-interop/derivative-language-architecture.md)
already rejects, applied one level up: the runtime must not learn the name of a
framework either.

Point 2 is deliberately minimal. Handles are the designed mechanism for naming an
object the runtime does not understand — the
[architecture specification §6.3](../01-architecture/architecture-specification.md#63-handles)
already says handles are the only way a foreign caller names a runtime object — and
capability namespacing is the designed mechanism for a framework to expose a
service. Both exist as design; neither requires a new concept. The audit found no
third primitive that AppMoon would need and MoonLn could justify.

Point 5 matters because it is the only place the two systems touch. A refusal is a
value with a stable code, not an exception, not a callback and not a policy hook.

## 4. Consequences

**Positive.**

* AppMoon can version and ship independently of the runtime; a negotiation change
  is not a runtime release.
* The runtime stays neutral: no framework name, no component model, no discovery
  path to secure.
* The constraint `C-27` becomes checkable rather than aspirational: a forbidden
  dependency in `archcheck` fails the build if an AppMoon crate ever appears in the
  dependency graph.
* The MoonApp/AppMoon distinction gets a written home.

**Negative.**

* Cross-framework calls that AppMoon negotiates go through the host, not through a
  runtime fast path. If a MoonWeb-to-React call ever needs to be cheap, the cost is
  the host's, and MoonLn cannot optimise it.
* AppMoon must own more specification work than a runtime-integrated design would
  require: descriptor format, versioning, compatibility rules.
* Two ecosystems now define "capability": MoonLn's grant model and AppMoon's
  interop contracts. They must not be conflated, and the glossary must say so.

**Neutral.**

* Nothing in the ABI changes. The primitive AppMoon needs — a handle to a foreign
  object — is already designed and, for modules, implemented.

## 5. Rejected alternatives

| Alternative | Why it lost |
| --- | --- |
| A runtime-level component model | Makes MoonLn a UI/interop framework; contradicts `C-06`; every framework would have to be expressed in its terms |
| An `appmoon` crate in this workspace | Violates `C-27` directly: the runtime would then depend on AppMoon or be depended on by it |
| Framework discovery in the loader | Violates the developer-decides rule; adds an attack surface (enumeration, probing) to the loader |
| A negotiation call in the C ABI | Puts product policy in Tier 1, where it can never be removed without a major bump |
| AppMoon as a MoonApp module | Conflates two pillars with different owners and release cadences |

## 6. Enforcement or validation

| Rule | Mechanism |
| --- | --- |
| 1 | `archcheck` forbidden-dependency rule once an AppMoon crate exists; until then the rule is recorded here and in the register |
| 2 | The ABI surface test already fails on an exported symbol that is not in the baseline; a negotiation call would be a deliberate, reviewed addition |
| 3, 4 | No such API exists; a review that adds one must cite this ADR and supersede it |
| 5 | `MOONLN_E_CAPABILITY_DENIED` is declared; the capability model (`ADR-0006`) is what makes it reachable |

## 7. Open questions

| Question | Owner | When |
| --- | --- | --- |
| Where does AppMoon live: its own repository, or beside MoonApp? | Project owner | before AppMoon work starts (`O-18`) |
| Is "AppMoon" the final name, given MoonApp? | Project owner | before any crate or package name is chosen |
| Does AppMoon need MoonLn to expose a *stable object handle* for foreign objects, or can it pass them as capability-scoped tokens? | AppMoon + MoonLn | after `ADR-0006` |
| Does AppMoon mediate .NetMoon interop as well, or only framework-to-framework? | Project owner | `O-10` territory |
| Does AppMoon need any part of the runtime to run in-process with a UI thread, or is it always a separate host? | AppMoon | AppMoon design |
