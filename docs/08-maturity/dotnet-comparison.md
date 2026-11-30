# What MoonLn adopts from dotnet/runtime, and what it does not

MoonLn is not a .NET clone and must not become one: Rust is the implementation
language, the C ABI is the boundary, and .NET is an optional binding. This document
records which .NET engineering practices were studied, what they are for, how they
map onto MoonLn's own architecture, and how the result is validated.

The reference is the [dotnet/runtime](https://github.com/dotnet/runtime) repository
as of 2026-11-29. Every upstream path below was read from that repository, not
recalled: paths were checked against the repository tree before being cited.

## 1. How to read this document

Each adopted practice answers five questions:

1. **What .NET does** — the practice, with the upstream path that documents it.
2. **Why it matters** — the failure it prevents.
3. **MoonLn mapping** — the closest equivalent component, not the similarly named one.
4. **What is adapted** — the part that cannot be copied, because MoonLn is smaller,
   single-language, or differently shaped.
5. **How it is validated** — the check, test or document that makes it real here.

A practice with no meaningful equivalent is listed in §4 as not applicable, with the
reason. Inventing a MoonLn version of something .NET needs for its own scale would
be cargo cult, which is the failure mode this whole exercise is meant to avoid.

## 2. Adopted practices

### 2.1 Design documents written for the engineer who arrives in three years

- **What .NET does:** CoreCLR keeps a *Book of the Runtime* — `docs/design/coreclr/botr/`
  with `clr-abi.md`, `garbage-collection.md`, `exceptions.md`, `ilc-architecture.md`
  and others — explaining how each subsystem works and why, separate from the code.
- **Why it matters:** the code says what happens; it rarely says which invariants
  must survive a change. Without that, every refactor is archaeology.
- **MoonLn mapping:** `docs/01-architecture/` (specification, component boundaries,
  dependency model, repository structure) and `docs/02-interop/` (ABI, MoIR, error
  model).
- **What is adapted:** MoonLn writes per-decision records (ADRs) rather than one
  long book, because the project is small enough that a decision map is more useful
  than a narrative, and because the ADR format forces the rejected alternatives to
  be written down.
- **How it is validated:** `doccheck` fails on an unreachable document, a broken
  anchor, or an ADR whose status disagrees with the index; the repository map is now
  checked against the filesystem.

### 2.2 A layering rule that a machine enforces

- **What .NET does:** `docs/project/repo-organization.md` describes the physical
  layout and the dependency direction between `src/coreclr`, `src/libraries`,
  `src/native` and the shared `eng/` infrastructure; the build enforces project
  references rather than convention.
- **Why it matters:** a layering rule kept only in prose is broken by the first
  person in a hurry, and the breakage is invisible until a cycle makes the build
  unbuildable.
- **MoonLn mapping:** `tools/archcheck` — layer table, downward-only dependencies, no
  cycles, no external dependencies in `crates/`, `unsafe` allow-list, header/library
  symbol equality, `DllImport` targets, and now the reviewed ABI symbol baseline.
- **What is adapted:** .NET has thousands of projects and relies on the build graph
  plus code review; MoonLn has seven crates, so the whole rule fits in one table
  (`tools/archcheck/src/layers.rs`) that a reviewer can read in a minute.
- **How it is validated:** `cargo test -p archcheck` (27 unit tests) plus the
  `architecture` CI job, which runs the checker against the real library.

### 2.3 A regression test for every defect, and a corpus that grows

- **What .NET does:** `src/tests/JIT/Regression/` holds thousands of directories,
  one per fixed defect, named after the issue; a regression is added with the fix.
- **Why it matters:** a fixed bug without a test comes back, and the second time it
  is found by a user.
- **MoonLn mapping:** `crates/moonln-core/tests/corpus/` — one module image per
  recorded outcome, with the expectation in the file name (`ok_`, `trap_`, `bad_`).
- **What is adapted:** .NET's corpus is per-test-source; MoonLn's is per-*input*, so
  the same files seed the fuzzer. The three-prefix naming replaces a manifest file,
  so a new case cannot be added without deciding what it must do.
- **How it is validated:** `cargo test -p moonln-core --test corpus` (4 tests) fails
  if a file loses its prefix, if an `ok_` case stops running, if a `trap_` case stops
  trapping, or if a `bad_` case is accepted.

### 2.4 Adversarial input as a first-class test category

- **What .NET does:** the runtime is tested with deliberately corrupted IL, invalid
  metadata and hostile assemblies; `docs/workflow/testing/coreclr/testing.md`
  describes the tiers and how to run them.
- **Why it matters:** a verifier that is only fed valid input is untested where it
  matters — its job is to reject.
- **MoonLn mapping:** `crates/moonln-core/tests/mutation.rs` (5 000 single-byte
  mutations of valid images and 2 000 random images: no panic, deterministic
  classification) plus the corpus.
- **What is adapted:** .NET can afford a large curated hostile corpus because it has
  decades of real malformed assemblies; MoonLn generates mutations because it has no
  installed base to harvest from yet.
- **How it is validated:** the `unit tests` CI job on all three platforms.

### 2.5 Fuzzing infrastructure with a seed corpus and dictionaries

- **What .NET does:** `src/libraries/Fuzzing/DotnetFuzzing/` holds fuzz targets, seed
  corpora and dictionaries (`Dictionaries/json.dict`, `typename.dict`), deployed to
  continuous fuzzing through `eng/pipelines/libraries/fuzzing/deploy-to-onefuzz.yml`;
  `src/coreclr/scripts/fuzzlyn_*.py` drives Fuzzlyn, a differential fuzzer for the JIT.
- **Why it matters:** a fuzzer finds the inputs nobody imagined. Fuzzlyn finds
  disagreements between two compilers, which is a defect class no unit test can
  express.
- **MoonLn mapping:** the corpus in `crates/moonln-core/tests/corpus/` is the seed; a
  `cargo-fuzz` target over `Program::decode` and `verify` is the next step.
- **What is adapted:** continuous fuzzing needs a nightly toolchain and a corpus
  server. MoonLn has neither, and adding a nightly dependency to a project pinned to
  one stable compiler is a decision, not a detail — see `G-12` in
  [engineering-gaps.md](engineering-gaps.md). Until that decision is taken, the seed
  corpus and the mutation suite provide the value that does not require nightly.
- **How it is validated:** today, by the mutation and corpus tests. A scratch run of
  the target described in `G-14` executed 16.7 million inputs in 91 seconds with no
  crash, which is evidence about the code and not a check in the repository.

### 2.6 A reviewed public API surface, separate from the implementation

- **What .NET does:** public API is reviewed against a baseline
  (`docs/project/api-review-process.md`), and breaking changes follow a documented
  process (`docs/project/breaking-change-process.md`) with tooling that flags a
  change before it ships.
- **Why it matters:** the surface, not the code, is the promise. A symbol added by
  accident is a support obligation nobody agreed to.
- **MoonLn mapping:** `ffi/include/moonln.h` is the contract; `ffi/abi-symbols.txt` is
  the reviewed baseline; `archcheck` compares header declarations, exported symbols
  and the baseline in both directions.
- **What is adapted:** .NET reviews API per assembly with a doc-comment pipeline;
  MoonLn has one header and one baseline file, and the diff of that file is the
  review.
- **How it is validated:** the `architecture` CI job, plus a negative test performed
  during this review: adding a symbol to the baseline without exporting it fails with
  a message naming the symbol.

### 2.7 Panic and exception containment at a foreign boundary

- **What .NET does:** `docs/design/coreclr/botr/exceptions.md` describes how managed
  exceptions and native failures are kept from crossing an ABI boundary; the hosting
  interfaces never let a managed exception unwind into native code.
- **Why it matters:** an unwind across a language boundary is undefined behaviour in
  the host, and it happens only when something has already gone wrong.
- **MoonLn mapping:** `with_context` in `crates/moonln-abi/src/context_ops.rs`:
  `catch_unwind`, poison the Context, return `moonln_e_panic`, and allow only two
  exceptions — reading the diagnostic and destroying the Context.
- **What is adapted:** .NET distinguishes recoverable exceptions from fatal ones and
  has a whole exception model; MoonLn has one rule — a panic is fatal to the Context
  and nothing else — because a Context owns nothing shared (ADR-0014).
- **How it is validated:**
  `context_ops::tests::a_panicking_body_is_contained_and_poisons_the_context`
  panics on purpose inside the boundary and asserts the containment, the poisoning,
  the rejection of later guest operations, and that the diagnostic is still readable.

### 2.8 Concurrency contracts asserted at compile time

- **What .NET does:** the runtime documents thread-safety per type, and
  `docs/design/coreclr/botr/` explains which structures are safe for concurrent use.
- **Why it matters:** a thread-safety claim that is not checked by the compiler is a
  comment.
- **MoonLn mapping:** `Context` is `Send` and `Sync`; mutation requires `&mut self`,
  so "never concurrently" is enforced by the borrow checker rather than by a lock.
- **What is adapted:** .NET uses internal locks and documented affinity because its
  objects are shared by design; MoonLn's unit of sharing is the Context, and its
  operations are context-affine, so the type system can carry the whole rule.
- **How it is validated:** `crates/moonln-core/tests/threading.rs` asserts both
  auto-traits at compile time, moves a Context across a thread, runs eight contexts
  in parallel, and shares `&Context` between readers.

### 2.9 A single command that runs every check in CI order

- **What .NET does:** `docs/workflow/` and `eng/` describe building and testing with
  one script per platform, and CI runs the same scripts the developer runs.
- **Why it matters:** when CI and the developer disagree, the developer loses an hour
  per surprise, and the disagreement is always found late.
- **MoonLn mapping:** `scripts/check.sh` runs the same 15 steps in the same order as
  the CI jobs, does not stop at the first failure, and skips .NET steps with a note
  when no SDK is installed.
- **What is adapted:** .NET's build is a large MSBuild graph with platform-specific
  scripts; MoonLn needs one shell script because it has one toolchain and one
  workspace.
- **How it is validated:** the `toolchain is pinned and reproducible` CI job checks
  the pinned compiler; every other job runs a step of the same script.

### 2.10 Pinned, reproducible builds

- **What .NET does:** `global.json` pins the SDK, `eng/Versions.props` pins
  dependencies, and the build is verified to be reproducible from a clean clone.
- **Why it matters:** a floating toolchain makes "it compiles on my machine"
  untestable and lets a new compiler change lint output between two runs of the same
  commit.
- **MoonLn mapping:** `rust-toolchain.toml` pins `1.100.1`; `Cargo.lock` is
  committed; every cargo invocation in CI and in `scripts/check.sh` passes `--locked`,
  and a `cargo metadata --locked` step fails the build if the lockfile would change.
- **What is adapted:** .NET verifies byte-identical outputs across machines; MoonLn
  currently verifies only that the inputs are pinned. Byte-for-byte verification is
  `G-19`.
- **How it is validated:** the `toolchain is pinned and reproducible` job and the new
  `lockfile` step in `scripts/check.sh`.

### 2.11 Platform support as an evidence-backed claim

- **What .NET does:** `docs/project/os-onboarding.md` and
  `docs/design/coreclr/botr/guide-for-porting.md` define what it takes to add and to
  claim a platform, and CI builds and tests every supported one.
- **Why it matters:** a platform advertised without tests is a support ticket waiting
  to happen, and the failure usually appears in a user's build, not in CI.
- **MoonLn mapping:** `docs/08-maturity/validation-matrix.md` §3 defines four support
  levels (tested, build-only, planned, untested) and names the CI job that backs each
  claim. Linux x86-64, macOS arm64 and Windows x86-64 are *tested*.
- **What is adapted:** .NET has a formal onboarding checklist with architecture
  owners; MoonLn has a table with a rule that no row may claim more than its evidence.
- **How it is validated:** the `cross-platform` CI job, green in run 46323773677.

### 2.12 Performance measurement kept out of the correctness gate

- **What .NET does:** `docs/project/performance-guidelines.md` separates benchmarking
  from correctness testing, and performance runs are tracked over time rather than
  gating every pull request on a shared runner.
- **Why it matters:** a noisy gate is disabled by the first person it blocks, and then
  it protects nothing.
- **MoonLn mapping:** `benches/harness` records a baseline (`benches/baseline.txt`) and
  has a `--check` mode with a 10% threshold; `scripts/check.sh` and CI run it with
  `--report` only.
- **What is adapted:** .NET has dedicated benchmark machines and a historical
  database; MoonLn has one baseline file on one machine, and says so.
- **How it is validated:** the `benchmarks` step runs on every check, and the
  `cross-platform` job runs the harness on macOS and Windows to prove it is portable,
  not to gate on its numbers.

## 3. Practices adopted only in part

| .NET practice | What MoonLn takes | What it leaves, and why |
| --- | --- | --- |
| Tiered compilation and JIT | The principle of measuring before adding an engine | MoonLn starts with an interpreter and AOT (ADR-0002); a JIT needs evidence that does not exist yet (`O-01`) |
| GC stress modes | The idea of a stress suite as a permanent CI category | Nothing allocates yet; the suite is written when the collector is (`O-04`) |
| Native AOT (`ilc-architecture.md`) | Cranelift as the intended backend, behind ADR-0008 | No IL, no type system to lower yet; the decision waits on MoIR evolution |
| Diagnostics and event pipe | The CLI's diagnostics as the first rung | A tracing protocol is ADR-0010's, and inventing one now would freeze it early |
| Source-build and servicing (`library-servicing.md`) | The principle that a shipped surface needs a servicing story | MoonLn has never shipped; a release process with nothing to release is theatre |

## 4. Not applicable

| .NET area | Why it does not map |
| --- | --- |
| Multi-language front ends (C#, F#, VB) sharing one type system | MoonLn has one first-class language (Luna Script) plus an FFI story; there is no shared managed type system to design |
| Assembly loading, fusion, strong names | MoonLn's unit is a MoIR module with no identity, no signing and no binding policy; `O-07` decides packaging when there is something to package |
| AppDomain and assembly isolation | Contexts are the isolation unit and they are not shareable; a second level of isolation has no requirement behind it |
| COM interop and `IDispatch` | .NetMoon is a thin binding over the C ABI, not a COM surface (ADR-0015) |
| ReadyToRun and crossgen images | These are precompiled .NET assemblies; MoonLn's AOT story is Cranelift over MoIR, decided by ADR-0008 |
| Runtime-as-a-service hosting (`hostfxr`, `nethost`) | MoonLn's hosting interface is the C ABI plus a Context pointer; there is no runtime configuration model to host |
| The .NET release train and LTS policy | MoonLn has no release; a policy with no releases is a placeholder, and placeholders are forbidden (`C-25`) |

## 5. What this comparison changed

Studying .NET produced four changes in this review, not a list of aspirations:

1. **A reviewed symbol baseline** (`ffi/abi-symbols.txt`) — practice 2.6, because a
   header/library comparison can be wrong in both directions at once.
2. **A corpus with an expectation per file** — practice 2.3, because a regression
   file that does not say what it expects is a sample, not a test.
3. **A deliberate panic-boundary test** — practice 2.7, because containment that is
   only exercised by real bugs is untested at the moment it matters.
4. **Compile-time concurrency assertions** — practice 2.8, because the previous
   documentation claimed a thread-safety property the type did not have.

The remaining items are in [maturity-roadmap.md](maturity-roadmap.md), each with an
exit criterion, rather than in a wish list.
