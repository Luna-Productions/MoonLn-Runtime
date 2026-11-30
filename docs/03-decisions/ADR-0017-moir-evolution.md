# ADR-0017 — MoIR evolution: versioning, sections and declared features

| Field | Value |
| --- | --- |
| Status | Proposed |
| Date | 2026-11-30 |
| Decision owners | Project owner, with the Luna Script compiler lead (joint review, [integration §2](../02-interop/luna-script-integration.md)) |
| Related | `C-05`, `C-09`, `C-16`, `C-25`, `D-05`, `AL-09`, `AL-10`, [MoIR v0](../02-interop/moir-v0.md), [alignment audit §12](../00-audit/architectural-alignment-audit.md) |

## 1. Context

MoIR v0 is deliberately closed. The decoder rejects a non-zero `flags`, rejects an
unknown opcode, and rejects any trailing byte after `count` instructions. There is
no section table, no metadata and no reserved space. The only compatibility signal
a producer can send is `version == 0`, and the only possible response to an
unfamiliar image is a rejection.

That is correct for a spike and wrong for a language platform. Luna Script needs
v1 — types, references, control flow, calls, imports — and derivatives need to
know, without guessing, whether a given runtime supports what their compiler
emitted. The repository already states the rule that v1 is a new version and never a
reinterpretation ([MoIR v0 §8](../02-interop/moir-v0.md)), but it does not say how
anything is ever added *within* a version, which is the question every compiler
author will ask on day one.

Three failure modes are visible already:

* **Version explosion.** If every addition needs a version bump, `version` becomes a
  build counter and a runtime must implement every historical version to run old
  modules.
* **Silent drift.** The contract is prose plus Markdown tables. A compiler author
  who misreads a table produces images the verifier rejects, and there is no
  machine-readable artefact to diff against.
* **Derivative forks.** A derivative that needs one operation has no declared way
  to ask for it, so the temptation is a private opcode — which `D-05` forbids and
  which the verifier cannot detect if the opcode is simply numbered.

## 2. Decision

MoIR evolution follows five rules.

1. **One version per incompatible change.** `version` is incremented only when the
   meaning of an existing encoding changes or an existing image stops being valid.
   Additive changes that a v1 runtime can accept and an older runtime can reject
   *cleanly* do not bump the version.
2. **Sections carry metadata.** From v1, the image is a header followed by a table
   of sections (type descriptors, imports/exports, debug info, capabilities,
   source map). A runtime that does not know a section type **rejects** the module
   unless the section is declared optional in the specification; it never skips
   unknown bytes silently.
3. **Features are declared, not discovered.** The header carries a feature bitmap
   (replacing the reserved `flags`). A module declares the features it uses; the
   loader rejects a module whose declared features the runtime does not implement,
   with a diagnostic naming the feature. The verifier additionally rejects any
   instruction whose opcode belongs to an undeclared feature, so a producer cannot
   use a feature by accident.
4. **Opcode space is partitioned.** `0x01`–`0x7F` is core and is assigned only by
   an accepted ADR; `0x80`–`0xBF` is experimental, accepted only when the matching
   experimental feature bit is set; `0xC0`–`0xFF` is reserved and rejected by every
   runtime. A vendor opcode is never legal.
5. **The specification is published as a machine-readable artefact.** The
   normative binary form stays the specification; alongside it, a generated schema
   (opcodes, operand shapes, sections, limits, feature bits, status codes) is
   committed and diffed in CI against the runtime's own tables. A change that
   edits the schema without the runtime, or the reverse, fails the build.

The conformance corpus is versioned with the format: every version publishes a
vector table, and the existing [v0 table](../02-interop/moir-v0-conformance.md)
stays frozen as the v0 contract.

## 3. Rationale

The rules are chosen so that each of the three failure modes is impossible rather
than discouraged.

* Rule 1 keeps `version` meaningful: it answers "can this runtime run this image at
  all", not "which build produced it". A runtime implements the versions it claims,
  and the claim is testable because each version has a frozen vector table.
* Rule 2 makes metadata additive without making *code* additive. Adding a debug
  section must not force a version bump for every producer that does not emit one,
  and must not let a producer smuggle bytes past a runtime that cannot interpret
  them. Reject-unless-declared-optional is the only rule that keeps verification
  sound: "skip what you do not know" is how a sandbox gets bypassed.
* Rule 3 separates "this runtime is old" from "this module is broken". Both are
  rejections, but they are different diagnoses, and a compiler author needs to know
  which one they hit. It also gives the loader a place to fail *before* execution,
  which is the property [ADR-0004](ADR-0004-c-abi-boundary.md) already relies on.
* Rule 4 makes a private opcode a specification violation rather than an
  undetectable extension. The experimental range exists so that a derivative can
  prototype without a fork, and the reserved range exists so that the core never
  runs out.
* Rule 5 attacks the real risk in a two-project ecosystem: the compiler and the
  runtime reading the same prose differently. A generated schema makes the
  disagreement a failing diff instead of a rejected module in production.

## 4. Consequences

**Positive.**

* A runtime can be extended without a version bump for purely additive metadata.
* A compiler author can test against a schema and a vector table instead of
  reading prose, in any language.
* A derivative has a legitimate way to prototype an operation, and no legitimate
  way to ship a private opcode.
* "This runtime is too old" becomes a distinct, named failure.

**Negative.**

* The loader and verifier grow: feature-bit validation, section-table validation
  and two new rejection classes are more code than v0's single forward pass.
* The schema generator is a new tool to maintain, and it must be generated from
  the same source the runtime uses, or it becomes a third copy of the truth.
* Rule 2 forces every new section to state whether it is optional, which is a
  decision per section and cannot be automated.
* Rule 3 means a producer must know its feature set at compile time; a producer
  that emits a feature conditionally must emit two modules or declare the union.

**Neutral.**

* v0 is unaffected: it stays a closed format with `version == 0`, and the vectors
  do not change.
* The C ABI gains no function from this ADR. A rejection is reported through the
  existing `MOONLN_E_VERIFY` / diagnostic path unless a new status code is added,
  which would be an additive ABI minor bump and a separate decision.

## 5. Rejected alternatives

| Alternative | Why it lost |
| --- | --- |
| Bump the version for every change | Makes `version` a build counter; a runtime must implement every historical version; old modules and new runtimes drift apart |
| Skip unknown opcodes and sections | Unsound: the verifier would accept code it cannot reason about, which is exactly the sandbox boundary |
| Sections only, no feature bits | A producer still cannot say "I need floats" without relying on section presence; the loader cannot fail early or name the missing capability |
| Feature bits only, no sections | Metadata (types, debug info, imports) has no home, and stuffing it into opcodes makes every metadata change a code change |
| Semver on the IR without a numeric version | A module is not a library; the loader must decide before it can run anything, and semver ranges are a resolver's problem (`O-07` is Moon Tool's) |
| A textual IR as the normative form | Bytes are the only form that crosses a C ABI without a parser, and a text form that is normative invites two parsers and two dialects |
| Vendor opcodes in the core range | No way to distinguish a vendor extension from a typo, and `D-05` forbids derivative-specific semantics in the runtime |

## 6. Enforcement or validation

| Rule | Mechanism |
| --- | --- |
| 1, 2, 3 | Conformance vectors per version, including one row per rejection class: unknown section, undeclared feature, feature used without declaration, reserved opcode |
| 4 | The verifier's opcode table is exhaustive and the decoder rejects every unassigned byte; a test asserts that every opcode in the schema is either assigned or in a reserved range |
| 5 | A CI job regenerates the schema from the runtime's tables and fails on a diff; `doccheck` already fails on a document that is unreachable from the map |

The v0 half of this is already real: every rejection class has a test, and the
published vectors are executed from Rust, C and C#. This ADR extends the same
pattern to v1 rather than inventing a new one.

## 7. Open questions

| Question | Owner | When |
| --- | --- | --- |
| Does v1 carry a section table or a section directory with offsets (random access vs streaming)? | MoonLn | v1 specification |
| Is the schema JSON, TOML or a Rust-generated file? | MoonLn | v1 specification |
| Does a feature bit map 1:1 to an opcode range, or can a feature span sections? | MoonLn + compiler | v1 specification |
| May a derivative register an experimental feature id, or is the range shared informally? | Project owner | `O-13` territory |
| Is a rejected feature a new status code or `MOONLN_E_VERIFY` with a named message? | MoonLn | before the ABI changes |
