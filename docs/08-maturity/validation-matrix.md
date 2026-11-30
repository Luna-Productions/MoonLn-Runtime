# Validation matrix

What each check in this repository actually proves, where it runs, and which
platforms it covers. The purpose is to make the word "validated" mean something
specific: a claim is validated when a named command or job would fail if the claim
were false.

If a row cannot name its failure condition, the check is decoration and should be
deleted rather than trusted.

## 1. How to read a row

| Column | Meaning |
| --- | --- |
| Check | The command or CI job |
| Proves | The property that fails when the check fails |
| Would fail if | A concrete example of the defect it catches |
| Runs on | Platforms where the check has actually executed |

## 2. Checks

| Check | Proves | Would fail if | Runs on |
| --- | --- | --- | --- |
| `cargo fmt --all -- --check` | Formatting is uniform, so diffs show intent | A contributor's editor reflows a file | Linux |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | No lint-level defect, including `unwrap_used` outside tests | A new `unwrap()` on a fallible result in library code | Linux |
| `cargo metadata --locked` | The lockfile matches the manifests | A dependency is added without committing `Cargo.lock` | Linux |
| `cargo test --locked --workspace` | Every unit, integration, corpus, property, mutation and threading test passes | A decoder change accepts `bad_trailing_bytes.moir` | Linux, macOS, Windows |
| `cargo run --locked --release -p bench -- --report` | The benchmark harness runs and reports on this platform | An optimisation regresses `module_run` past the noise floor | Linux, macOS, Windows |
| `cargo run --locked -p doccheck` | Documentation links, anchors, tables, fences, requirement ids, ADR status, the repository map and crate coverage are consistent | A document links to a renamed heading; the map marks a deleted path `exists` | Linux |
| `cargo test -p doccheck` | The checker's own parsers behave | The tree parser miscounts nesting depth | Linux |
| `cargo test -p moonln-abi-types --test error_model_doc` | The status table in `error-model.md` names every code, its number and its failure class as the runtime does | A code is added to the header and the enum but not to the table — or classified differently in the table | Linux, macOS, Windows |
| `cargo test -p moonln-core --test moir_doc` | The MoIR v0 specification's layout, opcode, mnemonic, limit and worked-example tables are what the code produces | An opcode is renamed in `Op::mnemonic` and not in the document, or the example's hex drifts from `encode` | Linux, macOS, Windows |
| `cargo test -p moonln-core --test vectors -p moonln-abi --test conformance` | Every published conformance vector produces the outcome a front-end is told to expect, in the core and through the C ABI | A row is added with the wrong expected value, or the runtime changes behaviour a published row depends on | Linux, macOS, Windows |
| `cargo build --locked -p moonln-abi --release` | The ABI library builds with the pinned toolchain | A `#[no_mangle]` signature stops matching the header | Linux, macOS, Windows |
| `cargo run --locked -p archcheck -- --lib ...` | Layers, cycles, external dependencies, `unsafe` allow-list, header/library/baseline symbol equality, `DllImport` targets | A crate depends upward; an export is missing from the baseline | Linux |
| `cargo test -p archcheck` | The checker's rules are correct in isolation | A new rule reports a false positive | Linux |
| `cc -std=c11 -Wall -Wextra -Wpedantic -Werror -fsyntax-only` on `abi_smoke.c` | The header is valid C11 with no warnings | A declaration uses a C++ keyword or an unnamed bitfield | Linux |
| `c++ -std=c++17 ... -fsyntax-only` on `abi_smoke.c` | The same header is valid C++17 | A field named `class` is added | Linux |
| `abi_call.c` linked against the release library | The C ABI works end to end: 176 assertions over lifecycle, handles, division and arithmetic traps, diagnostics | A status code changes meaning, or an operator stops trapping at the `i64` edges | Linux |
| `abi_call_cpp.cpp` linked against the release library | The same contract from C++: 10 assertions | The header's linkage specification breaks | Linux |
| `dotnet build` (netstandard2.0 + net8.0) | The binding compiles against both targets | A `SafeHandle` override is removed | Linux |
| `dotnet run` on `MoonLn.Runtime.Tests` | 138 assertions over the binding, with codes and names parsed from the header and the published conformance vectors replayed through it | The header and the binding drift | Linux |
| `dotnet build` with no .NET on the machine (CI `no-dotnet` job) | The runtime does not require .NET | A `build.rs` or a `crates/` dependency pulls in .NET | Linux |
| `cargo deny check` | Licences, advisories, wildcards, registries and git sources follow policy | A GPL dependency is added | Linux |
| `rustc --version` compared with `rust-toolchain.toml` | The compiler is the pinned one | A contributor builds with a newer stable | Linux |

## 3. Platform support levels

Four levels. A platform may only claim the level its evidence supports, and the
evidence must be a CI job that has actually run.

| Level | Meaning | What must exist |
| --- | --- | --- |
| Tested | The full Rust suite, the ABI library build and the benchmark harness run in CI | A green job for that platform |
| Build-only | The library compiles; the tests have not run | A green build job, and a note saying tests do not run |
| Planned | A decision names the platform and the work is scheduled | A row in `O-11` or a roadmap item |
| Untested | Nobody has built it | Nothing; the row exists so silence is not mistaken for support |

| Target | Level | Evidence |
| --- | --- | --- |
| Linux x86-64 (glibc) | Tested | Every job on `ubuntu-latest`; run 46323773677 |
| macOS arm64 | Tested | `build and test on macos-latest`; run 46323773677 |
| Windows x86-64 | Tested | `build and test on windows-latest`; run 46323773677 |
| Linux ARM64 | Planned | `G-18`; `O-11` decides the matrix |
| Windows ARM64 | Planned | `O-11` |
| macOS x86-64 | Untested | The `macos-latest` runner is arm64 |
| Android ARM64 | Untested | `O-11` |
| WebAssembly (wasm32) | Untested | `O-06` decides whether Luna Script Web targets the browser |

The C and C++ conformance programs and the .NET binding are validated on Linux only.
That is a real limitation, not an oversight: those checks are cheap to extend to
macOS and Windows, and are not extended yet because the .NET SDK matrix would double
the job count. Recorded as an open gap rather than implied as complete.

## 4. What is *not* validated

| Claim | Status | What would validate it |
| --- | --- | --- |
| Memory safety of the `unsafe` block | Reviewed, tested, and run once under Miri with no undefined behaviour | Miri and AddressSanitizer scheduled in CI (`G-15`) |
| Absence of decoder panics for arbitrary input | Argued by construction, sampled by mutation, and exercised once by 16.7 million fuzz executions | A committed fuzz target that runs on a schedule (`G-14`) |
| Performance in absolute terms | Measured on one machine | Cross-machine baselines with noise analysis (`G-17`) |
| Reproducibility of build outputs | Pinned inputs only | Byte-for-byte comparison between two builds (`G-19`) |
| Compatibility with a previous ABI version | Nothing to compare | A second ABI version (`G-07` follow-up) |
| Behaviour under memory pressure or allocation failure | Not applicable yet | Exists when the heap does |
| Concurrency under a real host | Context-affine by design; tested in-process | A host that drives several contexts from several threads, as a conformance program |

### 4.1 Measurements taken outside CI

Two tools were run by hand during the maturity review. They are recorded here because
they are evidence, and evidence that is not written down is a memory:

| Tool | Command | Result |
| --- | --- | --- |
| Miri | `cargo +nightly miri test -p moonln-abi` | 47 tests pass, no undefined behaviour |
| Miri | `cargo +nightly miri test -p moonln-abi-types` | 24 tests pass, no undefined behaviour |
| Miri, strict provenance | `MIRIFLAGS="-Zmiri-strict-provenance -Zmiri-symbolic-alignment-check" cargo +nightly miri test -p moonln-abi-types -p moonln-abi` | The same 71 tests pass: every pointer the ABI forms carries its provenance, which plain Miri does not require |
| AddressSanitizer | `RUSTFLAGS=-Zsanitizer=address cargo +nightly build -p moonln-abi --release`, then `cc -fsanitize=address` on `ffi/tests/abi_call.c` | 176 checks pass, no report; also clean under UndefinedBehaviorSanitizer and LeakSanitizer, and against a debug build of the library |
| C harness liveness | Remove a check, run `abi_call.c`, restore | Wrong `TRAP` name exported: 1 failure. Both length guards removed (ABI and decoder): 2 failures. `checked_add` replaced by `wrapping_add`: 5 failures. Decoding uses indexed access, so the first two are status failures, not sanitizer reports |
| Mutation sweep | Eight one-line defects applied in turn, the narrowest suite run, the file restored | Every defect caught by a named test, none survived: handle generation bump, `wrapping_add`, stack limit, two status-number drifts, conformance duplicate id, C# hex validation, C# status number |
| Debug-profile ABI | `cargo build -p moonln-abi` (debug), `abi_call.c` linked against it | 176 checks pass: the ABI holds where the Rust build panics on overflow instead of wrapping |
| ThreadSanitizer | `RUSTFLAGS=-Zsanitizer=thread cargo +nightly test -Zbuild-std --target x86_64-unknown-linux-gnu -p moonln-core --test threading` | 4 concurrency tests pass with no data race. The binary links the sanitizer (458 `__tsan` symbol references), so the silence is the absence of a race, not the absence of a check |
| `cargo-fuzz` | `cargo +nightly fuzz run decode -- -max_total_time=90` | 16 677 421 executions, 161 edges, 0 crashes, 222 MB peak RSS |

None of these is a check in this matrix, because none runs on every change. A matrix row
requires a job that fails; these are one-off results until `G-14` and `G-15` are
closed.

## 5. Adding a check

A new check is accepted only if all five of these are true, in the same change:

1. It has a stated failure condition — the "would fail if" column is filled in.
2. It has been seen to fail: run it against a deliberately broken input before
   trusting it. Every check added in this review was negative-tested, and the negative
   test is described in [engineering-gaps.md](engineering-gaps.md).
3. It is wired into `scripts/check.sh` and into a CI job, in the same order.
4. It costs less than the defect it prevents: a check that takes ten minutes to catch
   a typo is a tax, not a safeguard.
5. It does not require a dependency the policy forbids; if it does, the dependency
   needs a recorded decision first.
