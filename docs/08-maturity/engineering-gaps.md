# Engineering gap register

Every gap found while assessing MoonLn against the practices in
[dotnet-comparison.md](dotnet-comparison.md), with the evidence that establishes it,
its severity, and whether it was fixed in this review or remains open.

Severity is about consequence, not effort:

| Severity | Meaning |
| --- | --- |
| S1 | Blocks a milestone or makes a correctness or safety claim untrue |
| S2 | A defect class the current suite cannot catch, or a claim no check backs |
| S3 | A quality improvement with no current failure behind it |

A gap marked **Fixed** names the test or check that now prevents its return. A gap
marked **Open** names what would close it, and whether an open decision blocks it.
Nothing in this register is closed by writing a document.

## 1. Fixed in this review

### G-01 — `AGENTS.md` described a repository that no longer existed (S2, fixed)

The file that every new contributor and every agent reads first said *"There is no
execution engine yet"*, and described the .NET binding as "55 checks" when it has 99.
Both were true in Phase 1 and false since `a7ea169`.

Fixed by rewriting the status paragraph and the pre-commit description to match the
implementation, including the CLI and the corpus. Prevention is structural: the
repository map and the crate coverage are now checked (`G-12`), and the status table
in `docs/00-audit/implementation-status.md` is the designated single source for
counts.

### G-02 — `CONTRIBUTING.md` told contributors not to write code (S2, fixed)

It declared the project to be in its architecture phase, said there was no runtime
implementation, and listed Rust crates as acceptable only "Phase 1+". A contributor
following it would have opened a documentation pull request for a repository with a
working runtime, a CLI and three language bindings.

Fixed by rewriting §"Where the project is" and the contribution table to describe the
current phase, the accepted contribution types, and the `--locked` commands.

### G-03 — The Context claimed a thread-safety property it did not have (S2, fixed)

`crates/moonln-core/src/context.rs` said:

> It is not `Sync`: the ABI documents every operation as context-affine, so the host
> must not call into one Context from two threads at once.

The type is `Sync`: every field is, and every `&self` method is read-only. The claim
was not merely wrong, it was wrong in the direction that matters — a reader would
believe a compile-time guarantee existed where the guarantee actually comes from
`&mut self`.

Fixed by describing the real property (mutation requires `&mut self`, so the borrow
checker makes concurrent mutation unwritable; read-only inspection may be shared) and
by asserting `Send` and `Sync` in `crates/moonln-core/tests/threading.rs`, so a future
field that breaks either one fails to compile.

### G-04 — Poisoning was enforced per entry point, not at the choke point (S3, fixed)

Every ABI entry point that touches guest state calls `Context::load/run/unload`,
which each check `ensure_usable`. A future entry point that forgot the check would
silently operate on a context whose invariants are unknown after a caught panic.

Fixed in `crates/moonln-abi/src/context_ops.rs`: `with_context` now rejects a
poisoned Context itself, with an explicit `Poison::{Reject, Allow}` policy so the two
legitimate exceptions (reading the diagnostic, destroying the Context) are named
rather than implicit. The panic-boundary test asserts both halves.

### G-05 — Nothing enforced the lockfile (S3, fixed)

`Cargo.lock` was committed but no command used `--locked`, so CI would silently
resolve a fresh dependency graph and write a lockfile nobody reviewed. For a project
whose dependency policy is "the answer is no", that was the one place the policy
could be bypassed without a diff.

Fixed: `--locked` on every cargo invocation in `.github/workflows/ci.yml` and
`scripts/check.sh`, plus a `cargo metadata --locked` step that fails when the
lockfile would change.

### G-06 — `archcheck` could not read `[[bin]]`, and a manifest was shaped around it (S3, fixed)

The checker's hand-written TOML reader rejected array-of-tables sections, so
`benches/harness` had to avoid a legitimate `[[bin]]` declaration. A tool limitation
was dictating the shape of the code it inspects, which is the wrong direction.

Fixed in `tools/archcheck/src/manifest.rs`: array-of-tables sections are skipped
(they declare targets, which carry no dependency edge the checker reasons about),
with a unit test that a `[[bin]]` section does not swallow the `[dependencies]` table
that follows it.

### G-07 — No reviewed ABI baseline (S2, fixed)

`archcheck` compared the header with the exported symbols. Both can change together
and still be wrong: a symbol added to both is a public commitment made without
review, and that is exactly how an accidental API becomes permanent.

Fixed: `ffi/abi-symbols.txt` is the reviewed baseline, and `archcheck` compares the
library against it in both directions. Verified by a negative test during this
review — adding a baseline line with no matching export fails with
`moonln_does_not_exist: recorded in ffi/abi-symbols.txt but not exported`.

### G-08 — No persistent regression corpus (S2, fixed)

`tests/mutation.rs` generated inputs, but a defect found by review or by hand had
nowhere to live: it became a bespoke test function or nothing.

Fixed: `crates/moonln-core/tests/corpus/` holds 26 module images, the expected
outcome encoded in the name (`ok_`, `trap_`, `bad_`), and
`crates/moonln-core/tests/corpus.rs` asserts each one. The same files are the seed
for the fuzzer in `G-14`.

### G-09 — The panic boundary was untested (S2, fixed)

`catch_unwind` and the poisoning were exercised only by real bugs — which is the
worst time to discover they do not work.

Fixed: `a_panicking_body_is_contained_and_poisons_the_context` panics deliberately
inside `with_context` and asserts the status, the poisoning, the refusal of later
guest code, and that the diagnostic remains readable.

### G-10 — No concurrency tests (S2, fixed)

The ABI documents a Context as usable from any thread, and nothing checked it.

Fixed: `crates/moonln-core/tests/threading.rs` asserts `Send`/`Sync` at compile time,
moves a Context across a thread and runs it there, runs eight contexts in parallel
with 250 load/run/unload cycles each, and shares `&Context` between four readers.

### G-11 — No property tests (S3, fixed)

The decoder's and interpreter's documentation makes general claims ("decoding is the
inverse of encoding", "execution is deterministic") that only specific examples
tested.

Fixed: `crates/moonln-core/tests/properties.rs` generates 2 000 arbitrary programs for
the round-trip property and 2 000 well-formed ones for the run property, asserting
that a verified program either returns or traps, that two runs agree, and that no
verified program produces a runtime failure class. The first version of the generator
produced almost no verifying programs and the guard caught it — the property was
reporting success while testing nothing, which is the failure mode property tests are
supposed to avoid.

### G-12 — `doccheck` could not see two classes of documentation rot (S3, fixed)

Broken links and anchors were caught; a path the repository map marked `exists` that
had been deleted, and a crate with no row in the status table, were not.

Fixed: two new checks in `tools/doccheck` — `check_repository_map` (parses the tree in
`docs/01-architecture/repository-structure.md`, resolves indentation into paths, and
verifies each `exists` claim against disk) and `check_status_coverage` (every
`crates/` member appears in `docs/00-audit/implementation-status.md`). Both
negative-tested: injecting `no-such-file.toml # exists` into the map fails with the
path named.

### G-25 — A handle slot could wrap to generation 0 and name a live object (S1, fixed)

`Table::remove` bumped the slot generation with `wrapping_add(1)`. After 2^32-1
removals of one slot the generation wraps to 0, which is the all-zero handle a host
uses for "none" — so `moonln_handle_t{0, 0}` would have resolved to whatever object
had just been inserted there. Unreachable in practice (2^32 removals of a single
slot), but it is the one value the design promises can never be live, and the fix is
three lines.

Fixed: a slot whose generation cannot advance is retired instead of reused, so
generation 0 stays a sentinel. `Table::insert` also stopped truncating the slot index
with `as u32` and fails explicitly if the 2^32-slot space is ever exhausted. Two
tests pin both properties: `an_exhausted_slot_is_retired_instead_of_wrapping_to_zero`
and `the_all_zero_handle_never_names_a_live_object`.

### G-26 — `moonln` panicked on a non-UTF-8 argument (S2, fixed)

`main` collected arguments with `std::env::args()`, which panics on a path that is
not valid Unicode. A path is bytes on every Unix system, so `moonln run $'\xff.moir'`
exited 101 with a panic message — a code the CLI's own `USAGE` contract does not
define, and the one code a script cannot classify.

Fixed: `args_os()` with an explicit conversion, and an argument that cannot be
represented is a usage error (exit 2) naming its position. Covered by a process test
that passes raw bytes, `#[cfg(unix)]` because Windows arguments are UTF-16 by
construction.

### G-27 — The .NET exception discarded the runtime's diagnostic (S2, fixed)

`MoonLnStatusException` carried the status and its name. The IR offset and the
runtime's message — the two things that make a rejection actionable, and the entire
reason the ABI has a diagnostic channel — were left behind: a host that wanted them
had to call `Diagnostic()` again and hope nothing had failed in between.

Fixed: `ThrowIfFailed` reads the diagnostic and the exception carries `IrOffset`,
`DiagnosticMessage` and `FailureClass`, with the offset in `Message` so a log line is
useful by default. Five conformance checks assert it, and the failure to read the
diagnostic is deliberately ignored — a failure while reporting a failure must not
replace it.

### G-28 — Two more documents described the binding as it was before the slice (S2, fixed)

The same defect as `G-01`, in two places the earlier sweep missed:
`bindings/csharp/README.md` said "There is no `Context`, `Module` or `Value`, because
the runtime has none yet" — `MoonLnContext` and `MoonLnHandle` exist and are
exercised by 99 checks — and the ADR index's evidence table still claimed
"46 + 10 + 55 conformance checks pass" against the real 100 + 10 + 99.

Fixed by correcting both. The structural prevention for counts is `G-20`; the
structural prevention for "this exists" claims is `G-12`'s status coverage, which only
reads `docs/00-audit/implementation-status.md`, so a README under `bindings/` is still
reviewed by hand.

### G-29 — Three glossary definitions contradicted the code (S1, fixed)

The glossary is the document a newcomer trusts first, and three of its entries were
wrong in ways that change what a host must do:

| Entry | Said | Reality |
| --- | --- | --- |
| **Trap** | "It poisons the Context" | A trap does **not** poison; `context.rs` documents why and a test asserts `!is_poisoned()` after a trap. Only a contained panic poisons |
| **Poisoned context** | "after a trap or a contained panic" | The same error, repeated where a host would read it as the rule |
| **MoIR** | "Its definition is an open decision" | Version 0 is specified in `moir-v0.md` and implemented; what is open is the version with references and type descriptors |

A host that believed the first two would destroy a perfectly usable Context after
every guest trap, or refuse to run a second module — a design error caused by one
sentence.

Fixed in all three entries, with the MoIR entry now pointing at the specification
rather than at the list of unwritten ADRs.

### G-30 — `moonln_module_load` built a slice from an unbounded length (S1, fixed)

`moonln_module_load(context, bytes, len, out)` created
`core::slice::from_raw_parts(bytes, len)` and only then asked the decoder whether the
image was too large. `from_raw_parts` requires the range to be valid for reads, so a
host that passed a stale or nonsensical length — a bug, not an attack — reached
undefined behaviour *before* any check could report it. Miri names it precisely:
`constructing invalid value of type &[u8]: encountered invalid reference metadata:
slice is bigger than largest supported object`.

Fixed by rejecting `len > MAX_MODULE_BYTES` before the slice exists, returning the
status the header already documents for an oversized image (`MOONLN_E_BUDGET_EXCEEDED`)
and recording it in the diagnostic. `ffi/tests/abi_call.c` passes `SIZE_MAX` with a
valid pointer; under Miri that test fails if the check is ever moved after the slice,
and under AddressSanitizer the whole conformance program runs clean.

The general lesson is in the entry point's own doc comment — "validate every argument
before touching anything" — which this function broke for `len` while honouring it for
the pointers.

### G-31 — The default step budget was smaller than the largest legal module (S2, fixed)

`DEFAULT_STEP_BUDGET` was 1 000 000 and `MAX_MODULE_BYTES` was 1 MiB. A module is
allowed one byte per instruction, so the largest legal image can hold 1 048 564
instructions: a host could load a module successfully and then be refused by the
budget on every run, with no way to raise it through the ABI (only the CLI has
`--budget`). v0 has no loops, so this was the *only* way a verified program could
exhaust its budget — the quota could never be hit for the reason it exists.

Fixed by setting the budget to one step per byte of the largest image (1 048 576) and
stating the invariant in the specification: every verified v0 module runs to
completion under the default budget. `tests/limits.rs` builds the worst case — an
image of exactly `MAX_MODULE_BYTES` made almost entirely of one-byte instructions —
and runs it with the default budget and with `steps − 1`.

### G-32 — A foreign handle was documented as detected, and is not (S1, documented)

The error model listed "handle from another Context" as a cause of
`MOONLN_E_INVALID_ARGUMENT`, and the Rust doc comment repeated it. The runtime cannot
detect it: a handle is `{index, generation}` with no context tag, so the first module
of every Context is `{0, 1}`, and a handle carried between Contexts resolves to
whatever occupies that slot — running another Context's module and returning `OK`.
A host reading the table would conclude the runtime was protecting it. It was not.

The false claim is removed from the error model, the Rust comment and the header, and
the real behaviour is now recorded by tests in Rust, C and (indirectly) the binding,
so it is a documented host error rather than an assumption.

Open design question, for `ADR-0003` rather than for an implementer: whether a handle
should carry a context tag (a few bits of `generation`, or a separate field) so the
runtime can reject a foreign handle instead of resolving it. The struct is 8 bytes and
the generation is opaque, so a tag costs nothing structurally; it costs a documented
reduction in the generation space and an ABI note. Recommendation: do it before
handles become public in Phase 2, not after.

### G-33 — The CLI read a whole file before asking how large it may be (S2, fixed)

`moonln` used `fs::read`, which allocates what the file claims to contain. A file is
not obliged to have a size: `moonln verify /dev/zero` reads zeros forever, and a
200 MB image was allocated in full before the 1 MiB limit rejected it. The runtime's
limit was correct; the tool in front of it was not.

Fixed by reading at most `MAX_MODULE_BYTES + 1` bytes, which is one byte more than
the decoder needs to distinguish "exactly the limit" from "over it". `moonln verify`
now rejects a 200 MB file in 2 ms and an endless device immediately, and a unit test
drives the reader with 64 MiB of available input to prove it stops at the limit.

The listing column was widened in the same pass: it was fixed at six characters, so a
module large enough to have seven-digit offsets — which the size limit allows — pushed
every mnemonic one place to the right.

### G-34 — The specification named an opcode the runtime does not (S3, fixed)

`moir-v0.md` called opcode `0x01` `const_i64`. The runtime calls it `const`: that is
the word in `Op::mnemonic`, in the `inspect` listing, in the decoder's own message
and in the C# test names. A compiler author reading the specification would write a
name that appears nowhere else in the system, and the decoder's message ("const_i64
is truncated") agreed with the document rather than with the code.

Fixed by unifying on `const` in the document, the diagnostic and the listing, and by
making the table machine-checked: `crates/moonln-core/tests/moir_doc.rs` parses the
layout, opcode, limits and worked-example tables out of the document and compares
them with `Op`, `HEADER_BYTES`, `MAX_MODULE_BYTES`, `MAX_STACK` and `encode`. The
next drift fails `cargo test` in the commit that causes it.

### G-35 — The document that gates Luna Script described a runtime that no longer existed (S2, fixed)

`luna-script-bootstrap.md` is the checklist that decides when compiler work can
begin. Its "what exists today" table said "two functions implemented, rest declared"
and "there is no verifier, no loader, no execution engine, no heap, no context", and
its dependency list marked items 1-7 as future work. Every one of those statements
had become false during Phase 2, and the document is read by the one audience that
would act on it: the language project deciding whether it can start.

Fixed by restating the table and the checklist against the implementation, marking
what is done, what is partly done and what is blocked on a Proposed ADR, and adding
the published conformance suite as work that is unblocked today. The lesson is the
same as `G-01`: a status document that is not regenerated or checked drifts in the
direction that stops work.

## 2. Open gaps

### G-14 — No coverage-guided fuzzing in the repository (S2, partly closed)

The corpus and the mutation suite are hand-directed. A fuzzer explores the decoder's
state space in a way no author-directed test does, and the corpus is already the seed.

**Evidence collected during this review, outside the repository.** A `cargo-fuzz`
target was built in a scratch directory against `moonln-core` by path, seeded with the
23 corpus files, and run for 91 seconds on `rustc 1.102.0-nightly (6181cc4f0
2026-11-28)`:

| Metric | Result |
| --- | --- |
| Executions | 16 677 421 in 91 s (≈183 000/s) |
| Coverage found | 161 edges, 318 features |
| Crashes, panics, timeouts | 0 |
| Peak RSS | 222 MB |

The target is five lines, and this is the whole of it:

```rust
fuzz_target!(|data: &[u8]| {
    if let Ok(program) = Program::decode(data) {
        if verify(&program).is_ok() {
            let _ = moonln_core::run(&program, 10_000);
        }
    }
});
```

That is evidence that the decode → verify → run path survives sixteen million
mutations of its own input without a panic, and it is the strongest statement about
the verifier this repository can currently make. It is *not* a substitute for a
committed target: nothing re-runs it, so a defect introduced tomorrow is not caught.

What closes it: the target above committed as `fuzz/fuzz_targets/decode.rs`, a
`fuzz/` crate excluded from the workspace, the corpus copied in as the seed, and a
scheduled job.

What blocks it: `cargo-fuzz` needs a nightly toolchain and `libfuzzer-sys`, and
MoonLn pins one stable compiler for reproducibility (`G-05`). Adding a second
toolchain plus a dev-dependency is an owner decision (`R-12`), not an implementation
detail, so it is recorded with its evidence rather than taken here.

### G-15 — Miri and sanitizers are not in CI (S2, partly closed)

`moonln-abi` contains the repository's only `unsafe`, reviewed by a human and
exercised by 24 unit tests.

**Evidence collected during this review.** Miri was run on the nightly toolchain
above, and both crates that contain layout-sensitive or unsafe code pass:

| Crate | Under Miri | Result |
| --- | --- | --- |
| `moonln-abi` | 47 tests | All pass, no undefined behaviour reported (re-run 2026-11-30, including the conformance suite) |
| `moonln-abi-types` | 24 tests | All pass, no undefined behaviour reported (re-run 2026-11-30) |

So the `unsafe` in the boundary is sound as far as the tests reach it. The remaining
gap is that nothing re-runs Miri: a change to the pointer handling is checked by a
human and by the compiler, not by the interpreter that models provenance.

What closes it: `cargo +nightly miri test -p moonln-abi` and
`-p moonln-abi-types` in a scheduled job, plus the C conformance programs built with
`-fsanitize=address,undefined`.

What blocks it: the same nightly decision as `G-14`.

### G-16 — No coverage measurement (S3, open)

"Implemented and tested" is asserted by the presence of tests, not by which lines they
reach. The claim is probably true and is unverified.

What closes it: `cargo-llvm-cov` producing a per-crate report, published as an
artefact, with the number recorded in the status table rather than a target enforced
as a gate.

### G-17 — Performance is recorded, not tracked (S3, open)

`benches/baseline.txt` is a single point. There is no history, no confidence interval,
and no answer to "was this faster last month".

What closes it: the harness writing a timestamped record per run into a committed
series (or a CI artefact with a comparison step), plus a warm-up protocol and a
reported median with interquartile range.

### G-18 — Linux ARM64 has no evidence (S2, open)

The platform most likely to be a real deployment target is the one not tested.

What closes it: a `cross-platform` matrix entry for an ARM64 runner, and a row in
[validation-matrix.md](validation-matrix.md) §3 that may only claim what the job
proves.

What blocks it: `O-11` decides the target matrix, and CI cost is part of that
decision.

### G-19 — Reproducibility is pinned, not proven (S3, open)

Two builds of the same commit on two machines have never been compared. Pinning the
toolchain and the lockfile removes most causes of divergence, not all of them.

What closes it: a job that builds the release library twice, in two directories, and
compares digests; or `--remap-path-prefix` plus a documented comparison procedure.

### G-20 — Status and counts are duplicated across documents (S3, open)

The same test counts and the same "what exists" claims appear in `README.md`,
`implementation-status.md`, `development-roadmap.md`, `AGENTS.md` and this directory.
`G-01` and `G-02` were both instances. `doccheck` now enforces the repository map and
crate coverage, but not counts.

What closes it: one table per fact, and other documents linking to it instead of
restating it. The rule is recorded in `docs/00-audit/implementation-status.md`; the
mechanical check is not written, because a reliable "this number is stale" check needs
to run the tests it counts, which `scripts/check.sh` already does but does not feed
back into the documents.

Partial closure, and the shape of a real fix: `crates/moonln-abi-types/tests/
error_model_doc.rs` reads the status table in `docs/02-interop/error-model.md` and
compares it with the enum, so that one duplication cannot drift — the copy is checked
against the authority rather than removed. The same pattern applies to any duplicated
fact that a test can read: it is not "one table per fact", it is "every copy is
checked". Counts remain the hard case, because a test cannot know how many tests ran.

### G-21 — No release or versioning policy for the runtime crates (S2, open)

`workspace.package.version` is `0.1.0` and the ABI has one version. There is no
statement of what a major, minor or patch bump means for the C ABI, and no tag.

What closes it: a `docs/04-roadmap/release-policy.md` with the compatibility rules,
and a first tagged release. Deliberately not written yet: a policy with nothing to
release cannot be validated, and this repository forbids documents that describe
unimplemented practice as if it existed (`C-25`).

### G-22 — No runtime tracing for users (S2, open)

`moonln inspect` shows a module's instructions; nothing shows what happened during a
run. When a guest traps, the diagnostic names an offset, and the user has no way to
see the state that led there.

What closes it: an optional, opt-in event stream from the interpreter (module loaded,
instruction executed at a sampling rate, trap raised) behind a feature flag, and a
`--trace` flag on the CLI. Blocked by `O-08`/ADR-0010 only for the *debugger*
protocol; a simple trace stream does not need that decision, which is why it is a
Milestone 2 item rather than a blocked one.

### G-23 — The .NET tests are a hand-written console harness (S3, open)

`bindings/csharp/MoonLn.Runtime.Tests` is a `Program.cs` with 138 assertions and an
exit code. It works, it is zero-dependency, and it reports one failure at a time
rather than a test list.

What closes it: a real test framework (xunit or MSTest) — which means a NuGet
dependency, which `archcheck` currently rejects for the binding. The trade-off is
real and is recorded here rather than decided quietly.

### G-24 — No module loader, linker or capability model (S1, blocked)

A module is a single image. There are no imports, no exports, no package identity and
no capability check. This is not a hardening gap; it is unimplemented scope that the
open decisions block (`O-07`, ADR-0006, and the MoIR evolution that follows `O-03`).

## 3. What was deliberately not fixed

| Temptation | Why not |
| --- | --- |
| Add `cargo-fuzz` now, on nightly, in CI | Two toolchains in a reproducible build is a decision the owner must take (`G-14`) |
| Add a coverage threshold gate | A number below the current value is either ignored or games the tests; measure first (`G-16`) |
| Turn the benchmark into a CI gate | Shared runners are noisy; a gate that fails randomly gets disabled (`G-17`) |
| Rewrite the .NET tests onto a framework | Needs a NuGet dependency, which changes the binding's supply-chain story (`G-23`) |
| Implement the heap so the memory pillar is no longer M1 | Blocked by `O-03` and `O-04`; building it twice is worse than building it late |
| Write a release policy with no release | `C-25` forbids documents that pretend unimplemented practice exists (`G-21`) |
| Delete the duplicated status text instead of correcting it | It is load-bearing for readers arriving from different directions; `G-20` records the real fix |
