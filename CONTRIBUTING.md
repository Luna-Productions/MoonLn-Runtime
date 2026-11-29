# Contributing to MoonLn

## Where the project is

MoonLn is in its **architecture phase**. There is no runtime implementation yet,
and that is deliberate: the project brief requires the fundamental decisions to
be evaluated and documented before code is written (`C-25`).

So the most valuable contributions right now are *disagreements* — a requirement
that is wrong, an assumption that does not hold, an alternative that was
dismissed too quickly. Reviewing the ADRs is the work.

| Phase | What is accepted |
| --- | --- |
| Now | Documentation, ADRs, spikes, the C header contract, CI and tooling |
| Phase 1+ | Rust crates, tests, benchmarks, C and C++ conformance programs |
| Now, limited | The .NET binding in `bindings/csharp`: it may only wrap symbols the header already declares ([ADR-0015](docs/03-decisions/ADR-0015-language-bridge-scope.md)) |
| Phase 6 | .NetMoon: .NET-side runtime services, hosting, guest calls into .NET |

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

Run these before every commit; CI runs the same commands. All of them must exit 0.

```bash
# Formatting, lints, tests (workspace-wide)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Documentation: links, anchors, tables, fences, ids, reachability, ADR index
cargo run --quiet -p doccheck

# Architecture: layers, cycles, .NET optionality, unsafe policy, symbols
cargo build -p moonln-abi --release
cargo run --quiet -p archcheck -- --lib target/release/libmoonln_abi.a

# C ABI: the header compiles as C11 and C++17, and a C program can call it
cc  -std=c11   -Wall -Wextra -Wpedantic -Werror -fsyntax-only \
    -I ffi/include ffi/tests/abi_smoke.c
c++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -fsyntax-only \
    -I ffi/include ffi/tests/abi_smoke.c
cc  -std=c11 -I ffi/include ffi/tests/abi_call.c \
    target/release/libmoonln_abi.a -lpthread -ldl -lm -o /tmp/abi_call \
    && /tmp/abi_call
```

The .NET binding has its own two commands, and they are only needed when you
touch `bindings/csharp`:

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
