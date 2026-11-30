# Proposed Repository and Module Structure

## 1. Monorepo, and why

The runtime, its C header, its C# binding and its conformance suites change
together: a new exported symbol is useless without a header entry, a C# wrapper
and a conformance case. Splitting them into repositories turns one reviewable
change into four coordinated releases, which is exactly how ABIs drift.

`[RECOMMENDED]` Keep the following in **this** repository:

* all Rust crates of the runtime;
* the public C header;
* the C# binding used by .NetMoon;
* conformance, stress, fuzz and benchmark suites;
* the architecture documentation and ADRs.

Keep **out** of this repository:

* the Luna Script compiler and standard library;
* Moon Tool, Moon PlayGame, MoonApp, .NetMoon (they consume the published
  contracts);
* any application, sample game or UI.

The exception worth naming: `examples/` may contain *tiny* host programs whose
only purpose is to demonstrate and test embedding. They are tests with a
narrative, not products.

## 2. Proposed layout

Paths marked `exists` are present in the repository today; everything else is the
target layout for the phase named in the tree. The authoritative list of what is
built is [implementation status](../00-audit/implementation-status.md).

```
MoonLn-Runtime/
├── Cargo.toml                     # exists: workspace, shared lints, profile settings
├── rust-toolchain.toml            # exists: pinned toolchain
├── rustfmt.toml                   # exists
├── clippy.toml                    # exists
├── deny.toml                      # exists: cargo-deny licences, advisories, bans
├── .editorconfig                  # exists: line endings and indentation per language
├── .gitignore                     # exists
├── LICENSE                        # Apache-2.0
├── README.md                      # exists
├── CONTRIBUTING.md                # exists: review process, local checks
├── SECURITY.md                    # exists: reporting, scope, security model
├── AGENTS.md                      # exists: how to work in this repository
├── docs/
│   ├── README.md                  # exists: index and reading order
│   ├── glossary.md                # exists: terms, with the document that owns each
│   ├── 00-audit/                  # exists
│   ├── 01-architecture/           # exists
│   ├── 02-interop/                # exists
│   ├── 03-decisions/              # exists: ADRs, immutable once accepted
│   ├── 04-roadmap/                # exists
│   ├── 05-brand/                  # exists
│   └── 06-spikes/                 # exists: one report per experiment
├── crates/
│   ├── moonln-abi-types/          # exists (L0): POD layout, error codes, versions
│   ├── moonln-abi/                # exists (L5): C facade, nine functions implemented
│   ├── moonln-core/               # exists (L1): context, handles, MoIR v0, verifier, interpreter
│   ├── moonln-code/               # L2  MoIR, encoding, verifier (split out at MoIR v1)
│   ├── moonln-loader/             # L2  containers, linking
│   ├── moonln-vm/                 # L3  interpreter (split out at MoIR v1)
│   ├── moonln-aot/                # L3  AOT compiler (Phase 4)
│   ├── moonln-jit/                # L3  deferred (Phase 7, feature-gated)
│   ├── moonln-services/           # L4  capabilities, schedulers, tracing sinks
│   ├── moonln-host/               # L5  Rust embedding API (composition root)
│   ├── moonln-debug/              # L5  inspection protocol
│   ├── moonln-cli/                # exists (L5): the `moonln` command — run / verify / inspect
│   └── moonln-netmoon/            # L5  optional .NET bridge (Phase 6)
├── ffi/
│   ├── include/moonln.h           # exists: canonical C header (Tier 1)
│   ├── include/moonln_version.h   # exists
│   └── tests/                     # exists: the ABI contract and conformance programs
│       ├── README.md              # what each program is and how it is invoked
│       ├── abi_smoke.c            # layout contract, compile only
│       ├── abi_call.c             # links the real library, 176 checks
│       └── abi_call_cpp.cpp       # same, through the header from C++, 10 checks
├── bindings/
│   └── csharp/                    # exists: thin P/Invoke over the C ABI
│       ├── MoonLn.Runtime/        # Load, version check, status names, errors
│       ├── MoonLn.Runtime.Tests/  # conformance against the real library
│       └── measure-startup.sh     # S5 addendum: cost of a .NET process
├── tools/
│   ├── doccheck/                  # exists: documentation integrity check (Rust)
│   └── archcheck/                 # exists: architecture rules and ABI surface (Rust)
├── scripts/
│   └── check.sh                   # exists: every local check, in the CI order
├── spikes/                        # exists: experiments, excluded from the workspace
│   ├── s1-value-repr/ … s5-startup-abi/   # one crate and run.sh per spike
│   └── results/                   # committed raw output, one file per spike
├── tests/                         # planned: cross-cutting suites that need a runtime
│   ├── conformance/               # language and IR conformance runner
│   ├── differential/              # interpreter vs AOT equivalence
│   └── gc-stress/                 # allocation and pause stress
├── benches/                       # planned: roadmap 1.11
│   ├── corpus/                    # fixtures with known outputs
│   └── harness/                   # startup, call, GC, dispatch benchmarks
├── examples/                      # planned: tiny host programs, not products
│   ├── embed-rust/
│   ├── embed-c/                   # today `ffi/tests/abi_call.c` serves this role
│   └── embed-csharp/              # today `bindings/csharp/MoonLn.Runtime.Tests` does
└── .github/workflows/
    ├── ci.yml                     # exists: ten jobs, see CONTRIBUTING §Local checks
    ├── fuzz.yml                   # planned: nightly fuzz targets
    └── release.yml                # planned: versioned artifacts, changelog gate
```

`tests/abi/` does not exist on purpose: the ABI contract tests live in
`ffi/tests/`, next to the header they validate, so a change to the header and its
contract test are one diff.

### 2.1 Tooling language

Repository tooling uses the same stack as the runtime, so a contributor installs
one toolchain and reviews one dialect.

| Artefact | Language | Reason |
| --- | --- | --- |
| Repository checks (`tools/doccheck`) | Rust, standard library only | Same toolchain as the runtime; no dependency to audit; runs on a bare checkout. |
| C header contract test (`ffi/tests`) | C11, also compiled as C++17 | Only a compiler can prove the header is valid for both. |
| CI configuration | YAML | Declarative, reviewed like code. |
| .NetMoon-facing code | C# | `C-14`; never required to build or test this repository. |

Python, JavaScript and shell are not build dependencies: a checkout must build,
test and validate with `cargo` and a C compiler alone. Shell may appear in a CI
step as glue, never as the only implementation of a check. The reason is not
taste — every extra required runtime is another thing that can be missing on a
contributor's machine and another toolchain the project must keep working.

## 3. Naming conventions

| Element | Convention | Example |
| --- | --- | --- |
| Crate | `moonln-<component>`, hyphens | `moonln-loader` |
| Rust crate import name | `moonln_<component>` | `moonln_loader` |
| C symbol | `moonln_<object>_<verb>` | `moonln_context_create` |
| C type | `moonln_<object>_t` | `moonln_context_t` |
| Error code | `MOONLN_E_<CONDITION>` | `MOONLN_E_VERIFY` |
| Capability id | dotted, namespaced, lower case | `fs.read:/data` |
| Module file | `<name>-<version>.mobc` | `math-1.2.0.mobc` |
| Package file | `<name>-<version>.moonpkg` | `game-0.1.0.moonpkg` |
| ADR | `ADR-NNNN-<slug>.md` | `ADR-0004-c-abi-boundary.md` |

C symbols are prefixed because C has no namespaces; Rust crates are hyphenated
because that is the ecosystem convention; the two must not be mixed.

## 4. Stability tiers per directory

| Directory | Tier | Publishing |
| --- | --- | --- |
| `ffi/include/` | 1 | Distributed with every release; changes require a changelog entry and a symbol-surface test update. |
| `crates/moonln-abi-types`, `crates/moonln-code` (wire format) | 1 | Versioned with the runtime; breaking change = major version. |
| `crates/moonln-host`, `crates/moonln-services`, `bindings/csharp` | 2 | Semver; pre-1.0 breaks documented. |
| Everything else under `crates/` | 3 | Not published; may change at will. |

`[RECOMMENDED]` Publish nothing to crates.io until the ABI is stable at 1.0.
Internal consumers use path or git dependencies. Publishing a Tier-3 crate
creates an accidental contract.

## 5. Workspace configuration

* One shared `[workspace.lints]` block: `unsafe_code = "forbid"` by default,
  with per-crate opt-in through `[lints]` overrides — the allow-list is then
  visible in code, not only in documentation.
* `[profile.release]`: `lto = "thin"`, `codegen-units = 1` for shipped runtime
  artifacts; a separate `bench` profile with debug symbols.
* `panic = "abort"` is **not** used for the runtime library: the ABI relies on
  `catch_unwind` to convert panics into error codes. The CLI may use `abort`.
* `resolver = "2"`; edition pinned per workspace.
* `rust-version` (MSRV) declared explicitly and tested in CI.

## 6. Documentation conventions

| Document type | Location | Mutability |
| --- | --- | --- |
| Architecture specification | `docs/01-architecture/` | Living; edited with the design. |
| ADR | `docs/03-decisions/` | **Immutable once accepted.** Superseded by a new ADR that links back. |
| Roadmap | `docs/04-roadmap/` | Living; phase gates updated as they close. |
| Crate-level design notes | `docs/` or crate `README.md` | Living. |
| API docs | Rustdoc / generated C docs | Generated in CI, published per release. |

Every document states its status and whether it contains confirmed
requirements, recommendations or open decisions. Documents that cannot be
distinguished this way will be rejected in review (`C-21`).

## 7. What must never appear in this repository

| Forbidden content | Reason |
| --- | --- |
| A second interpreter or VM | Violates the singular-runtime rule (`C-02`, `D-04`). |
| Luna Script parser or type checker | `D-03`. |
| Framework features (scenes, windows, HTTP clients) | `P2`. |
| A `moonln.h` symbol with no implementation and no test | Placeholder prohibition (`C-23`). |
| A crate whose only content is `todo!()` | Same. |
| Vendored third-party source without a recorded provenance decision | `R-12`. |

## 8. Branching and release model (proposal)

* Trunk-based: `main` is always releasable; commits land on `main` directly.
* Linear history: rebase or fast-forward, never a merge commit. An experiment
  branch may exist, but it is discarded or rebased, not merged.
* No pull-request gate. The trade-off is accepted deliberately: fewer process
  steps in exchange for no review checkpoint, which raises the value of the
  automated checks in CI and of the ADR process for design changes.
* Release tags `vMAJOR.MINOR.PATCH`; pre-1.0, `MINOR` may break Tier-2 surfaces
  and `PATCH` never does.
* The ABI version is independent of the crate version and is bumped only when
  Tier-1 layout or semantics change.
* Changelog is generated from commits but reviewed by a human before tagging.
* No long-lived release branches before 1.0.

## 9. First files to add when implementation starts (Phase 1/2)

In order, each with a reason — no empty scaffolding:

1. `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml` — the
   toolchain gap is a recorded risk (`R-10`).
2. `Cargo.toml` workspace with `moonln-abi-types` only, containing real POD types
   and their layout tests.
3. `tests/architecture/` dependency checks, written before there are enough
   crates to violate them.
4. `ffi/include/moonln.h` with the version-negotiation functions only, plus the
   C conformance program that calls them.
5. `moonln-core` with value representation and heap, plus GC stress harness.

Anything not on this list waits for the phase that needs it.
