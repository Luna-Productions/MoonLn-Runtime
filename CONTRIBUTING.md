# Contributing to MoonLn

## Where the project is

MoonLn has an executable vertical slice — Context, MoIR v0 decoder, verifier,
interpreter, nine ABI functions, the C# binding and the `moonln` CLI — and the
architectural decisions that would let it grow beyond eight `i64` opcodes are still
**Proposed**, not accepted. That combination decides what is worth contributing.

| What you want to do | Accepted now |
| --- | --- |
| Correct documentation, a link, a stale status, a wrong claim | Yes — and it is the highest-value work while the decisions are open |
| Add a regression case for a defect you found | Yes: a file in `crates/moonln-core/tests/corpus/` with the expected outcome in its name |
| Harden the existing slice (decoder, verifier, interpreter, ABI, CLI) | Yes, with tests; see [the maturity roadmap](docs/08-maturity/maturity-roadmap.md) Milestone 2 |
| Challenge an assumption (`A-*`) or argue for a different ADR outcome | Yes: write the ADR, or the issue that precedes it |
| Add a heap, a collector, calls, imports or an AOT backend | No — blocked by `O-03`, `O-04` and the MoIR evolution that follows them (`C-25`) |
| Add a second execution engine or a framework to this repository | No (`D-04`) |
| Extend the .NET binding | Only over symbols the header already declares ([ADR-0015](docs/03-decisions/ADR-0015-language-bridge-scope.md)) |

Reviewing the ADRs is still the most valuable contribution: the six decisions in
[ADR-index.md](docs/03-decisions/ADR-index.md) §6 gate everything in Milestone 4.

## Before you start

* Read [docs/README.md](docs/README.md) — it is the index and the reading order.
* Read [requirements-and-risks.md](docs/00-audit/requirements-and-risks.md) — it
  is the single source of truth for what is fixed and what is open.
* If you plan to change a decision, read
  [ADR-index.md](docs/03-decisions/ADR-index.md) and follow its process. Do not
  argue a decision in a code review; write the ADR.

## Ways to contribute

| Contribution | Where it goes |
| --- | --- |
| Challenge an assumption (`A-*`) | Issue referencing the ID, with evidence |
| Propose or revise a decision | New ADR, status **Proposed** |
| Correct a specification | Pull request against the document |
| Report a documentation defect (broken link, contradiction) | Issue or pull request |
| Propose a security-relevant change | [SECURITY.md](SECURITY.md) first, then an ADR |

## Local checks

One command runs everything, in the same order as CI:

```bash
sh scripts/check.sh
```

It does not stop at the first failure, and it skips the .NET steps with a note
when no SDK is installed — a Rust-only checkout is a supported state. All checks
must pass before a commit.

What it runs, if you want to run a single one:

```bash
cargo fmt --all -- --check                     # formatting
cargo metadata --locked --format-version 1     # the lockfile matches the manifests
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace                # Rust crates
cargo run --locked --quiet -p doccheck         # documentation integrity
cargo build --locked -p moonln-abi --release
cargo run --locked --quiet -p archcheck -- --lib target/release/libmoonln_abi.a
cc  -std=c11   -Wall -Wextra -Wpedantic -Werror -fsyntax-only \
    -I ffi/include ffi/tests/abi_smoke.c        # header is valid C11
c++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -fsyntax-only \
    -I ffi/include ffi/tests/abi_smoke.c        # and valid C++17
```

The .NET binding has its own two commands, needed only when you touch
`bindings/csharp`:

```bash
dotnet build bindings/csharp/MoonLn.Runtime/MoonLn.Runtime.csproj -c Release
MOONLN_ABI_PATH="$PWD/target/release/libmoonln_abi.so" \
  dotnet run --project bindings/csharp/MoonLn.Runtime.Tests -c Release
```

The Rust toolchain is pinned by `rust-toolchain.toml`; `rustup` installs it on
first use. Every crate is standard-library only, so no other dependency is
needed. Spikes under `spikes/` are excluded from the workspace and are not part
of these checks: they are experiments, not components.

## Documentation conventions

| Convention | Rule |
| --- | --- |
| Labels | Every claim carries `[CONFIRMED]`, `[DERIVED]`, `[RECOMMENDED]`, `[OPEN]` or `[ASSUMPTION]`. |
| Identifiers | Refer to requirements by ID (`C-01`, `D-04`, `P-02`, `O-03`, `A-06`, `R-12`), never by paraphrase. |
| New requirement | Add it to the register first, then reference it. |
| Numbers | Any performance figure is a target until a spike records a measurement, and says so. |
| Claims | Never describe an unimplemented feature as existing (`C-19`). |

## Changing a decision

1. Open an issue describing the *problem*, not your preferred solution.
2. Write `docs/03-decisions/ADR-NNNN-<slug>.md` from the template in
   [ADR-index.md](docs/03-decisions/ADR-index.md), status **Proposed**.
3. Link the evidence the ADR relies on. An ADR that cites a measurement must
   link to it.
4. Update the affected architecture documents in the same pull request.
5. On approval, set **Accepted** with the date. Accepted ADRs are then
   immutable: a later change is a new ADR that supersedes the old one.

## Commits

Work lands on `main` directly. There is no pull-request gate, by the owner's
decision; review happens in the commit itself and in the design documents.

* Commit on `main`. Keep the history **linear**: rebase, never merge. A merge
  commit hides which change introduced a defect and makes `git bisect` ambiguous.
* One topic per commit. Subject in the imperative mood, under 72 characters; the
  body explains *why*, not *what* — the diff already shows what.
* Keep documentation and code that depend on each other in the same commit.
* A change that alters a requirement must update the register in the same commit.
* Short-lived branches are allowed for experiments, but they are rebased and
  fast-forwarded, not merged.

## What not to send

* Placeholder implementations that make the repository look finished (`C-23`).
* A second execution engine, or a framework, inside this repository (`D-04`).
* New dependencies without a supply-chain review; the runtime's dependency
  policy is deliberately strict (`R-12`).
* Generated files that could be produced by a checked-in command.
* A tool written in a language outside the repository stack — see
  [repository structure §2.1](docs/01-architecture/repository-structure.md#21-tooling-language).

## Conduct

Assume good faith, argue about designs rather than people, and make the
disagreement concrete enough to resolve. Reviews are about the work.
