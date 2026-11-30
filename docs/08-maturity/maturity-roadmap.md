# Maturity roadmap

The engineering plan that follows from [maturity-assessment.md](maturity-assessment.md)
and [engineering-gaps.md](engineering-gaps.md). It is deliberately separate from
[development-roadmap.md](../04-roadmap/development-roadmap.md): that document says
*which runtime features* come next, this one says *how much engineering discipline*
each milestone must reach, and what evidence closes it.

Every milestone has exit criteria that can be checked by running something. A
milestone is not done because the work feels finished; it is done when the listed
commands pass and the listed documents agree with them.

This is the ordering for the *engineering* lane only. Which runtime work comes
next, and which of it is blocked on a decision, is
[the best route](../04-roadmap/best-route.md) — the two lanes may run at the same
time, but neither may displace the other's spine.

## 1. Rules for this roadmap

| Rule | Consequence |
| --- | --- |
| A milestone may not be closed by documentation alone | Each exit criterion names a command or a CI job |
| A milestone may not require an unresolved decision | Items blocked by `O-03`, `O-04`, `O-11`, `O-06`, `O-07` are marked blocked and sit in Milestone 3 or 4 |
| Every fix lands with the test that prevents its return | The gap register closes an item only when it names that test |
| Nothing is claimed before it is measured | "Supported", "fast" and "tested" are words with evidence requirements in [validation-matrix.md](validation-matrix.md) |

## 2. Milestone 0 — audit (complete)

Delivered: the five documents in this directory, plus the corrections they forced in
`AGENTS.md`, `CONTRIBUTING.md`, `docs/00-audit/implementation-status.md` and
`docs/04-roadmap/development-roadmap.md`.

Exit criteria, all met:

| Criterion | Evidence |
| --- | --- |
| Every pillar assessed against a stated taxonomy | `maturity-assessment.md` §1.1, used in every pillar table |
| Every .NET practice either mapped or declared not applicable | `dotnet-comparison.md` §2–§4 |
| Every gap has an id, a severity and a disposition | `engineering-gaps.md` §1–§2 |
| Every check has a stated proof obligation | `validation-matrix.md` §2 |
| No claim contradicts the code | Verified by running the suite and reading the results; the contradictions found are `G-01`–`G-03` |

## 3. Milestone 1 — engineering quality (this change)

Improvements that need no architectural decision. Each is a gap from
[engineering-gaps.md](engineering-gaps.md) §1.

| Item | Gap | Exit criterion |
| --- | --- | --- |
| Contributor documents match the code | `G-01`, `G-02` | A newcomer reading `AGENTS.md` and `CONTRIBUTING.md` is not told the runtime is unimplemented |
| Thread-safety claim is true and asserted | `G-03` | `cargo test -p moonln-core --test threading` passes, including the compile-time assertions |
| Poisoning enforced at the choke point | `G-04` | `cargo test -p moonln-abi` includes the panic-boundary test and passes |
| Lockfile enforced | `G-05` | `cargo metadata --locked` fails when `Cargo.lock` would change |
| Architecture tool reads standard manifests | `G-06` | `cargo test -p archcheck` covers a `[[bin]]` section |
| ABI baseline reviewed | `G-07` | `cargo run -p archcheck -- --lib ...` fails on a baseline/export mismatch |
| Regression corpus exists | `G-08` | `cargo test -p moonln-core --test corpus` fails if any file's outcome changes |
| Panic boundary tested | `G-09` | The test panics on purpose and passes |
| Concurrency tested | `G-10` | Four threading tests pass |
| Properties tested | `G-11` | Two property tests pass, each with a guard against vacuity |
| Documentation rot detected mechanically | `G-12` | `doccheck` fails on a stale `exists` claim or an unlisted crate |

**Status: complete** as of this commit, verified by `scripts/check.sh` and by CI run
46323773677's successor on the commit that contains it.

## 4. Milestone 2 — runtime hardening

Improve the slice that exists, without changing its semantics. Everything here is
unblocked.

| Item | Gap | Exit criterion |
| --- | --- | --- |
| Opt-in trace stream from the interpreter | `G-22` | `moonln run --trace` prints a per-instruction or sampled record; a test asserts the stream for a known module and that it is off by default |
| Coverage measurement published | `G-16` | A per-crate coverage report is produced by a documented command and the numbers are recorded in the status table |
| Performance history | `G-17` | Two consecutive runs produce two comparable records; the harness reports median and interquartile range |
| Reproducible-build verification | `G-19` | A job builds the library twice and compares digests, or documents why it cannot |
| ABI compatibility test across versions | `G-07` follow-up | A test loads a module through a *second* ABI version shim and asserts the documented negotiation behaviour |
| Decoder and verifier edge-case sweep | none | Every `bad_*` corpus case has a named rejection reason asserted, not just a status |
| Miri in a scheduled job | `G-15` | `cargo +nightly miri test -p moonln-abi -p moonln-abi-types` runs weekly and its result is recorded; the command is known to pass today |
| Fuzz target committed and scheduled | `G-14` | `fuzz/fuzz_targets/decode.rs` exists, is seeded from the corpus, and a scheduled job runs it; the target and its measured baseline (16.7 million executions, no crash) are recorded |

**Exit criteria for the milestone:** all of the above pass in CI, and
`maturity-assessment.md` is re-scored — pillars C, E and H must move, or the
milestone did not achieve what it claims.

## 5. Milestone 3 — architecture readiness (blocked on owner decisions)

Design work that must be complete *before* Milestone 4 implementation, and that
cannot be started properly until the decisions are taken.

| Item | Blocked by | Exit criterion |
| --- | --- | --- |
| MoIR v1 proposal: calls, control flow, memory, imports | `O-03` | A specification document with a verifier rule per new instruction and a corpus plan |
| Value representation recommendation | `O-03` | A written recommendation with measurements from the existing spikes, submitted for the owner's decision — not decided here |
| Collector design | `O-04` | A design document with pause-time budget, write-barrier decision and stress-suite plan |
| Register interpreter design | `O-01`, `O-03` | A design document with a measured comparison against the stack interpreter on a representative workload |
| Module and package loading design | `O-07`, ADR-0006 | A design document covering identity, imports, capabilities and the failure model |
| AOT integration plan | ADR-0008 | A plan mapping MoIR constructs to Cranelift IR, with the intrinsic catalogue boundary named |

**Exit criteria for the milestone:** each document is reviewable by the owner, and
each cites the measurement or requirement it rests on. No code lands from this
milestone except throwaway spikes.

## 6. Milestone 4 — runtime expansion (after approval)

Only after Milestone 3's decisions are accepted: calls and frames, memory and
allocation, a collector, the register interpreter, imports and exports, AOT, and the
Luna Script front-end connection.

**Exit criteria for the milestone:** each subsystem lands with a specification, an
adversarial test suite, a corpus extension, a benchmark, and a row in the status
table that names its tests. "Implemented" without those five is not done.

## 7. Milestone 5 — production maturity

| Item | Gap | Exit criterion |
| --- | --- | --- |
| Release and versioning policy | `G-21` | A policy document plus a first tagged release that follows it |
| Continuous fuzzing | `G-14` | A fuzz target runs on a schedule with a committed corpus that grows |
| Sanitizer and Miri runs | `G-15` | Scheduled jobs exist and their results are recorded |
| Linux ARM64 support | `G-18` | The platform row in `validation-matrix.md` §3 moves to *tested*, backed by a CI job |
| Performance regression tracking | `G-17` | A historical series exists and a regression is detected by comparing two points |
| Security review process | none | A documented review checklist applied to the next ABI change |

**Exit criteria for the milestone:** every row of `validation-matrix.md` §3 is either
*tested* or explicitly *planned* with a decision reference. MoonLn is not called
production-ready on the strength of a green CI; it is called production-ready when a
release has been shipped, serviced and superseded.

## 8. What this roadmap refuses to do

| Refusal | Reason |
| --- | --- |
| Chase .NET's component count | Scale is not maturity; a seven-crate workspace with enforced boundaries beats a thousand projects with none |
| Add a nightly toolchain without deciding | Reproducibility is a property with a cost; paying it is the owner's call (`G-14`, `G-15`) |
| Adopt a GC design before `O-04` | The collector determines object layout, barriers and FFI pinning; guessing it would freeze the wrong choice into the ABI |
| Call the runtime production-ready after this milestone | It has no heap, no calls and no release; the words would be empty |
| Add checks that cannot fail | A check nobody has seen fail is decoration; every check added here was negative-tested |
