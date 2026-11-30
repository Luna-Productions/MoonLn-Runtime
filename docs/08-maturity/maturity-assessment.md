# MoonLn maturity assessment

An evidence-based assessment of where MoonLn stands as an engineering
organisation, measured against the practices of
[dotnet/runtime](https://github.com/dotnet/runtime) where those practices have a
meaningful equivalent here. The companion documents are
[dotnet-comparison.md](dotnet-comparison.md) (what was studied and why),
[engineering-gaps.md](engineering-gaps.md) (the findings, with severity),
[maturity-roadmap.md](maturity-roadmap.md) (the plan) and
[validation-matrix.md](validation-matrix.md) (what each check actually proves).

Assessed at commit `d21c5e6`, 2026-11-29. Every claim below names the file, test or
CI job that supports it. Nothing here is inherited from a previous document without
being re-checked against the code.

## 1. Method

Three rules, taken from how .NET separates an assertion from a fact:

1. **Code and executed tests are the evidence.** A document that says a feature
   exists is a claim; the test that exercises it is the proof. Where the two
   disagreed, the code won and the document was corrected.
2. **Absence is stated, not implied.** A component that does not exist is listed as
   absent with the decision that blocks it, rather than described as "planned".
3. **Status is one of five values, and the value is defensible.** The taxonomy below
   is used for every row in every pillar, so "implemented" cannot mean two things
   in two documents.

### 1.1 Status taxonomy

| Status | Meaning | Test anyone can apply |
| --- | --- | --- |
| Implemented and tested | Code exists, is exercised by tests that would fail if it broke, and runs in CI | Name the test file and the CI job |
| Implemented, insufficiently tested | Code exists and passes tests, but the tests are happy-path only: no adversarial input, no failure injection, no boundary | Point at what is missing from the test file |
| Specified, not implemented | A document states the contract; no code | The document is the whole evidence |
| Not investigated | No document and no code; the question is open | The gap register has no entry, or an open decision covers it |
| Not applicable | .NET has an equivalent; MoonLn's design makes it meaningless | A written reason, not a shrug |

### 1.2 Maturity levels

A level is a property of a *pillar*, not of the project: MoonLn is mature in its ABI
discipline and immature in its memory management, and collapsing that into one
number would hide exactly what a reader needs.

| Level | Name | What must be true |
| --- | --- | --- |
| M0 | Absent | No code, no specification |
| M1 | Specified | The contract is written; nothing enforces it |
| M2 | Implemented | Code exists, unit tests pass, CI runs them |
| M3 | Hardened | Adversarial tests: malformed input, failure injection, concurrency, or a mutation/random suite. CI-gated on more than one platform |
| M4 | Continuous | Automation that finds defects nobody wrote a test for: continuous fuzzing, compatibility baselines across releases, performance regression gates, stress suites |

## 2. Pillar A — runtime architecture and execution correctness

| Component | Status | Evidence |
| --- | --- | --- |
| Context lifecycle | Implemented and tested | `crates/moonln-core/src/context.rs`; `crates/moonln-core/tests/threading.rs`; ABI `moonln_context_create/destroy`, with 47 tests in `crates/moonln-abi` |
| Generation-checked handle table | Implemented and tested, with one limitation | `crates/moonln-core/src/handles.rs`; stale-handle tests; `tests/corpus.rs` rejected-module case. A handle does not record which Context issued it, so a handle used against the wrong Context is accepted: `tests/context_identity.rs` pins the behaviour and [ADR-0016](../03-decisions/ADR-0016-cross-context-handle-identity.md) proposes the fix |
| MoIR v0 decoder | Implemented and tested | `crates/moonln-core/src/moir.rs`; 26-file corpus in `crates/moonln-core/tests/corpus/`; `tests/properties.rs` round-trip |
| Verifier, five rules | Implemented and tested | `crates/moonln-core/src/verify.rs`; one rejection test per rule; `tests/mutation.rs` (5 000 mutations, 2 000 random images) |
| Interpreter, eight opcodes | Implemented and tested | `crates/moonln-core/src/interp.rs`; checked arithmetic, step budget; `tests/properties.rs` (2 000 verified programs, determinism asserted) |
| Execution limits | Implemented and tested | `MAX_STACK` 256, `MAX_MODULE_BYTES` 1 MiB, default budget 10^6; `bad_stack_overflow.moir`, `bad_count_u32_max.moir` in the corpus |
| Traps and error classification | Implemented and tested | `crates/moonln-core/src/error.rs`; three `trap_*` corpus files; `Status::failure_class` |
| Panic containment at the ABI | Implemented and tested | `with_context` in `crates/moonln-abi/src/context_ops.rs`; `a_panicking_body_is_contained_and_poisons_the_context` |
| Function calls, control flow, memory, imports | Not implemented | No opcode exists; blocked by `O-03`, `O-04` and the MoIR evolution proposal |
| Register-based interpreter | Not investigated | ADR-0002 defers it behind measured evidence |
| Second execution engine (AOT) | Not implemented | Cranelift is intended (ADR-0002, ADR-0008) and not started |

**Level: M3.** The slice that exists is adversarially tested and CI-gated on three
platforms. What is missing is not hardening but *scope*: eight opcodes with no calls,
no memory and no imports cannot run a real program.

**The gap that matters:** execution semantics are only as explicit as the
instruction set. With no calls or memory, there is no frame model, no calling
convention and no ownership rule to specify — those are the parts of a runtime that
are expensive to retrofit, and they are waiting on decisions, not on effort.

## 3. Pillar B — memory management and resource safety

| Concern | Status | Evidence |
| --- | --- | --- |
| Handle lifecycle | Implemented and tested | `handles.rs`: generation counter, removal invalidates the handle, slot reuse cannot alias |
| Host/runtime lifetime boundary | Implemented and tested | `moonln_context_destroy` frees everything the Context owns; `MoonLnContext` in C# is a `SafeHandle` |
| Allocation strategy, object representation | Specified, not implemented | ADR-0003 Proposed; `O-03` open with spike evidence in `docs/06-spikes/` |
| Garbage collection | Specified, not implemented | ADR-0003 recommends precise non-moving tracing; `O-04` open |
| Write barriers | Not investigated | Depends on the collector choice (`O-04`) |
| Collection stress testing | Not applicable | Nothing allocates; the suite would test nothing |
| Memory leak detection | Not investigated | No long-lived allocation exists to leak |
| Root management | Not investigated | Depends on `O-03` and `O-04` |

**Level: M1.** The specification exists and is honest about being unimplemented. The
handle table is the one piece of memory discipline that is real, and it is tested.

**The gap that matters:** every design decision downstream — calling convention,
object layout, FFI pinning, AOT intrinsic catalogue — is blocked behind `O-03`. This
is the single most expensive unresolved decision in the project, and it is the
owner's to make.

## 4. Pillar C — testing and validation infrastructure

| Layer | Status | Evidence |
| --- | --- | --- |
| Unit tests | Implemented and tested | 21 (`moonln-abi-types`) plus 3 documentation conformance tests, 46 (`moonln-core`), 20 (`moonln-abi`), 13 (`moonln-cli`), 27 (`archcheck`), 11 (`doccheck`) |
| Integration tests | Implemented and tested | `crates/moonln-cli/tests/cli.rs` runs the real binary and checks exit codes and streams |
| Conformance tests (C, C++, C#) | Implemented and tested | `ffi/tests/abi_call.c` (176 checks), `abi_call_cpp.cpp` (10), `bindings/csharp/MoonLn.Runtime.Tests` (138) |
| Regression corpus | Implemented and tested | `crates/moonln-core/tests/corpus/` (26 files, outcome encoded in the name) |
| Mutation and random-input testing | Implemented and tested | `crates/moonln-core/tests/mutation.rs` |
| Property-based tests | Implemented and tested | `crates/moonln-core/tests/properties.rs` (hand-rolled, no dependency) |
| Concurrency tests | Implemented and tested | `crates/moonln-core/tests/threading.rs` |
| Panic-boundary tests | Implemented and tested | `context_ops::tests::a_panicking_body_is_contained_and_poisons_the_context` |
| Coverage-guided fuzzing (`cargo-fuzz`) | Not investigated | Run once outside the repository: 16.7 million executions in 91 s, 0 crashes (`G-14`); no committed target, because it needs a nightly toolchain and a dev-dependency decision |
| Persistent fuzz corpus | Implemented and tested | The same corpus, which is what a fuzzer seeds from; not yet fed by a fuzzer |
| Miri | Not investigated | Run outside CI: `moonln-abi` (47 tests) and `moonln-abi-types` (24) pass under Miri with no undefined behaviour, and the C conformance program passes under AddressSanitizer (`G-15`); neither is scheduled, so neither is a gate |
| AddressSanitizer and native sanitizers | Not investigated | No nightly run; the C conformance programs are not built with sanitizers |
| Coverage measurement | Not investigated | No `cargo-llvm-cov` or equivalent; "tested" is asserted by presence, not by line coverage |
| Differential testing between engines | Not applicable | One engine exists; meaningful once AOT lands |
| Runtime stress suites | Not applicable | Nothing allocates or threads internally |

**Level: M3.** The suite finds real defects by construction — the mutation test and
the corpus exist because a decoder that only sees well-formed input is untested —
and it runs in CI on three platforms.

**The gap that matters:** no coverage-guided fuzzing *in the repository*. A scratch
run of a five-line target over decode → verify → run executed 16.7 million inputs in
91 seconds without a crash, which says the path is robust today and says nothing about
tomorrow: nothing re-runs it. The corpus is already the seed, which is the expensive
half of the work.

## 5. Pillar D — ABI and compatibility engineering

| Concern | Status | Evidence |
| --- | --- | --- |
| Version negotiation | Implemented and tested | `moonln_abi_version`; the host compares majors (ADR-0004) |
| Struct layout validation | Implemented and tested | `struct_size` as a minimum; static assertions in the header; C and C++ compile it with `-Werror` |
| Status code stability | Implemented and tested | Codes 0–12 frozen; `moonln_status_name` and `moonln_status_class`; C#, C and C++ all parse the same header |
| Symbol consistency | Implemented and tested | `archcheck`: header declarations = exported symbols = `ffi/abi-symbols.txt` baseline |
| Handle safety across the boundary | Implemented and tested | Generation counter; stale handles rejected with `moonln_e_stale_handle` |
| Calling convention | Implemented and tested | `extern "C"`, `#[no_mangle]`, `repr(C)` types; exercised by three languages |
| Error and diagnostic stability | Implemented and tested | `moonln_diagnostic_t` exactly 544 bytes; truncation at a UTF-8 boundary; asserted in C and C# |
| Compatibility across runtime versions | Not investigated | Only one ABI version exists; there is nothing to be compatible with yet |
| Deprecation and removal policy | Specified, not implemented | ADR-0004 states the rule; no deprecated symbol exists to exercise it |
| ABI evidence on 32-bit or other architectures | Not investigated | All tested targets are 64-bit little-endian |

**Level: M3.** The contract is enforced in three directions (header, library,
reviewed baseline) and consumed by three languages. That is more than most projects
at this stage.

**The gap that matters:** a compatibility policy that has never been exercised is a
policy, not a guarantee. The first real test is the second ABI version.

## 6. Pillar E — performance engineering

| Concern | Status | Evidence |
| --- | --- | --- |
| Benchmark harness | Implemented and tested | `benches/harness` (median of 21 samples), `benches/baseline.txt` |
| Regression gate | Implemented, insufficiently tested | `--check` compares against the baseline at a 10% threshold; run manually, report-only in CI |
| Context lifecycle benchmark | Implemented and tested | `context_create_destroy` 2.3 ns |
| Decode, verify, load, run benchmarks | Implemented and tested | `module_load` 337.8 ns, `module_run` 161.3 ns |
| Cross-platform baseline | Not investigated | Baselines recorded on one machine; CI runners report only |
| Noise-aware statistics | Not investigated | Median only; no confidence interval, no outlier analysis, no warm-up protocol |
| Performance history | Not investigated | The baseline file is a point, not a series |
| AOT, GC, allocation benchmarks | Not applicable | Nothing to measure until those subsystems exist |
| ABI overhead benchmark | Implemented, insufficiently tested | The CLI and the harness both cross the boundary, but no benchmark isolates it |

**Level: M2.** Measurement exists and is honest — a report-only step in CI, a manual
gate — but nothing yet turns measurements into a trend, and a shared CI runner is
correctly not trusted as a gate.

**The gap that matters:** the numbers are recorded, not tracked. A regression
introduced and later "fixed" is invisible without a history, and the current
baseline cannot say whether 337 ns for `module_load` is good or bad.

## 7. Pillar F — platform support

| Target | Claim | Evidence |
| --- | --- | --- |
| Linux x86-64 | Supported | `unit tests`, `C and C++ ABI`, `architecture` and `csharp` jobs run on `ubuntu-latest`; run 46323773677 |
| macOS (arm64 runner) | Supported | `build and test on macos-latest`: `cargo test --workspace`, build the ABI library, run the benchmark harness |
| Windows x86-64 | Supported | `build and test on windows-latest`, same steps |
| Linux ARM64 | Not validated | No runner configured; `O-11` open |
| Windows ARM64 | Not validated | Same |
| macOS x86-64 | Not validated | The `macos-latest` runner is arm64; x86-64 needs an explicit runner |
| Android ARM64, WebAssembly | Not investigated | Out of scope until `O-06` and `O-11` |

**Level: M3 for the three claimed targets, M0 elsewhere.** The three claims are
backed by executed builds and tests, not by "it should compile".

**The gap that matters:** ARM64 Linux is the platform most likely to be a real
deployment target — cloud and embedded — and it is the one with no evidence. The
`cross-platform` job is the pattern to extend; the cost is CI minutes, and the
decision is `O-11`'s.

## 8. Pillar G — security and supply-chain integrity

| Concern | Status | Evidence |
| --- | --- | --- |
| Dependency policy | Implemented and tested | `deny.toml` (licences, advisories, wildcards, sources); `archcheck` forbids external dependencies in `crates/` |
| Dependency graph size | Implemented and tested | Zero third-party crates in the workspace; `Cargo.lock` committed and enforced with `--locked` |
| Unsafe code review | Implemented and tested | `unsafe_code = "deny"` workspace lint; `archcheck` allow-list (`moonln-abi` only) plus a mandatory `SAFETY:` comment |
| FFI boundary validation | Implemented and tested | Every pointer checked for null; `struct_size` minimums; out-parameters written only on success |
| Module verifier robustness | Implemented and tested | Five rules, 26-file corpus, 5 000 mutations, 2 000 random images, no panic |
| Resource-exhaustion protection | Implemented and tested | 1 MiB image quota, 256-slot stack, step budget; `bad_count_u32_max.moir` |
| Untrusted-module handling | Implemented and tested | Verification precedes table insertion; a rejected module leaves no trace |
| Capability model | Specified, not implemented | ADR-0006 is planned; nothing exists |
| Continuous fuzzing | Not investigated | One manual run found no crash in 16.7 million executions; nothing re-runs it (`G-14`) |
| Security regression tests | Implemented and tested | The corpus is the regression file; each `bad_*` file is a security case |
| Vulnerability disclosure process | Implemented and tested | `SECURITY.md` states scope and reporting |

**Level: M2.** The structural controls are strong — zero dependencies, one unsafe
crate, a verifier with adversarial tests — but nothing yet runs the code under a
fuzzer or a sanitizer, which is where memory-safety defects in the unsafe block
would be found.

**The gap that matters:** the `unsafe` in `moonln-abi` has now been run under Miri
once, with no undefined behaviour, but Miri is not in CI and AddressSanitizer has
never been used. Those are the tools that disagree with a reviewer, and a one-off run
is a measurement, not a safeguard.

## 9. Pillar H — developer and maintainer experience

| Concern | Status | Evidence |
| --- | --- | --- |
| CLI | Implemented and tested | `crates/moonln-cli`: `run`, `verify`, `inspect`; exit codes as contract; 16 process-level tests |
| Module inspection | Implemented and tested | `moonln inspect` prints instructions with byte offsets |
| Verification diagnostics | Implemented and tested | Status name, message and IR offset on stderr; `moonln_e_verify` names the rule that failed |
| One command for all checks | Implemented and tested | `scripts/check.sh` (15 steps, does not stop at the first failure) |
| Contributor documentation | Implemented and tested | `AGENTS.md`, `CONTRIBUTING.md`, `docs/01-architecture/repository-structure.md`; the map is now checked against disk |
| Reproducible builds | Implemented, insufficiently tested | Pinned toolchain, committed lockfile, `--locked` everywhere; no byte-for-byte comparison between machines |
| Runtime tracing | Not investigated | No event stream, no counters, no timeline |
| Debugging support | Not investigated | ADR-0010 (planned) decides the protocol |
| Release process | Not investigated | No tagged release, no versioning policy for the runtime crates |

**Level: M2.** A contributor can build, test, inspect and diagnose with what is in
the repository. A *user* cannot yet trace or debug, and there is no release.

**The gap that matters:** reproducibility is asserted by pinning, not proven by
comparison. Two builds of the same commit on two machines have never been compared
byte for byte.

## 10. Summary

| Pillar | Level | The one gap that matters |
| --- | --- | --- |
| A. Execution correctness | M3 | Scope: no calls, memory or imports — semantics that are expensive to retrofit |
| B. Memory management | M1 | `O-03` and `O-04` block every downstream layout decision |
| C. Testing | M3 | No coverage-guided fuzzing in CI; a manual run of 16.7 million inputs found nothing, and the corpus is ready to seed the target |
| D. ABI and compatibility | M3 | The compatibility policy has never been exercised by a second version |
| E. Performance | M2 | Numbers are recorded, not tracked; no history, no noise analysis |
| F. Platform support | M3 and M0 | Linux ARM64 has no evidence and is the likeliest real target |
| G. Security | M2 | Miri passes once by hand; nothing schedules it, and no sanitizer has run |
| H. Developer experience | M2 | Reproducibility is pinned, not proven; no tracing, no release |

MoonLn's engineering discipline is strongest exactly where .NET's is strongest and
where it is cheapest to be strong: an enforced architecture, a contract checked in
several directions, adversarial tests for the components that exist. It is weakest
where .NET spent a decade: memory management, continuous fuzzing, performance
history and platform breadth. Those are the four items of the roadmap that cost real
time, and none of them can be short-cut with documentation.
