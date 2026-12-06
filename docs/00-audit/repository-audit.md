# MoonLn-Runtime — Repository Audit

| Field | Value |
| --- | --- |
| Repository | `Luna-Productions/MoonLn-Runtime` |
| Commit inspected | `0b920edf220a4d879be8a407d42a993074cce6f6` ("Initial commit", 2026-11-29) |
| Branch | `main` (also `origin/main`; no other branches, no tags) |
| Clone type | Shallow (`git rev-parse --is-shallow-repository` → `true`) |
| Audit date | 2026-11-29 |
| Auditor | OpenHands agent, on behalf of the repository owner |

## 1. Method

The audit was performed by direct inspection of the working tree, the Git object
database and the available toolchain. No file was modified before the audit was
recorded.

Commands used (results quoted in §2):

```bash
git log --oneline --all
git ls-tree -r --name-only HEAD
git remote -v
git branch -a && git tag
git rev-parse --is-shallow-repository
find . -maxdepth 3 -not -path './.git/*'
rustc --version; cargo --version; gcc --version; dotnet --version
```

## 2. Findings

### 2.1 File inventory

The entire repository at `HEAD` contains two files:

| Path | Size | Content |
| --- | --- | --- |
| `LICENSE` | 11,357 B | Apache License 2.0, unmodified text |
| `README.md` | 16 B | The single line `# MoonLn-Runtime` |

There is no `.github/` directory, no `.gitignore`, no editor configuration, no
`docs/` directory and no source tree of any kind.

### 2.2 Version history

* One commit (`0b920ed`, "Initial commit").
* One branch (`main`), no tags, no pull-request refs.
* The clone is shallow, so even the single commit's parent chain is not
  available. **No historical architectural decisions can be recovered from this
  repository, and none should be inferred.** Any statement in the architecture
  documents about "the previous design" would be fabrication; the documents
  therefore describe *proposals*, not history.

### 2.3 Existing implementations and prototypes

None. There are no Rust crates, no `Cargo.toml`, no C headers, no C# projects,
no Luna Script sources, no bytecode format, no specifications, no benchmarks,
no tests and no CI workflows.

### 2.4 Obsolete, duplicated or conflicting structures

None inside this repository. There is nothing to remove, merge or preserve
beyond the license.

This is *not* the same as saying the wider ecosystem has no duplication. The
other Moon repositories (Moon Tool, Moon PlayGame, .NetMoon, MoonApp, the Luna
Script compiler) are not present in this environment and were not inspected.
Whether any of them currently embeds its own interpreter or runtime is
**unknown** and is recorded as an open item (`O-02` in
[requirements-and-risks.md](requirements-and-risks.md)).

### 2.5 Preserved work

| Item | Decision |
| --- | --- |
| `LICENSE` (Apache-2.0) | Preserved unchanged. All new material is contributed under the same license. |
| `README.md` | Replaced. The original content was a single title line, so no information is lost; the file now carries the project's real entry point. |

### 2.6 Toolchain availability in this environment

Verified on the audit host:

| Tool | Result | Consequence |
| --- | --- | --- |
| `rustc` / `cargo` | not installed | Rust work cannot be compiled or tested here yet. Phase 1 must add a pinned toolchain (`rust-toolchain.toml`) and CI. |
| `gcc` | 14.2.0 (Debian) | C ABI header compilation and C consumer smoke tests are feasible now. |
| `dotnet` | not installed | .NetMoon cannot be validated here; the .NET side must stay buildable without it in the default CI path. |
| `python3` | 3.13.15 | Present, but no longer used: repository tooling is Rust ([structure §2.1](../01-architecture/repository-structure.md#21-tooling-language)). |

### 2.7 Structural gaps (relative to the intended project)

| Gap | Impact | Tracked as |
| --- | --- | --- |
| No architecture specification | No shared definition of what MoonLn is and is not | This documentation set |
| No ABI contract | Every future binding would invent its own | [ADR-0004](../03-decisions/ADR-0004-c-abi-boundary.md) |
| No module/package format | Loader and tooling cannot be designed independently | [Architecture spec §9](../01-architecture/architecture-specification.md) |
| No execution model decision | Core component boundaries stay provisional | [execution-model-comparison.md](../03-decisions/execution-model-comparison.md) |
| No memory-management decision | Value representation, GC, FFI and JIT hooks are blocked | [ADR-0003](../03-decisions/ADR-0003-memory-management.md) |
| No CI, no benchmarks, no conformance suite | Performance and compatibility claims would be unfalsifiable | [Roadmap Phase 1](../04-roadmap/development-roadmap.md) |
| No dependency rules enforced mechanically | The "single runtime" and ".NET is optional" constraints can silently regress | [Dependency model §7](../01-architecture/dependency-model.md) |

## 3. Conclusion

MoonLn-Runtime is a **greenfield repository**. It carries a license and a title,
and nothing else.

Two consequences follow, and both are important for planning:

1. **There is no legacy to preserve, and no unfinished prototype to evaluate.**
   Any existing functionality claimed in project discussions cannot be verified
   from this repository. The audit explicitly separates "exists" (license, title)
   from "proposed" (everything in `docs/`).
2. **The first real deliverable is a decision record, not code.** Writing crates
   now would freeze the execution model, the value representation and the ABI
   before they have been compared. The repository therefore moves into a
   documentation phase, followed by narrowly scoped technical spikes
   (Phase 1 of the roadmap), and only then into implementation.

### Recommended immediate next steps

1. Review and either accept or reject each *Proposed* ADR in
   [`docs/03-decisions/`](../03-decisions/ADR-index.md). None is accepted by a
   human yet.
2. Confirm the ownership boundary between this repository and the Luna Script
   compiler repository (see
   [luna-script-integration.md §2](../02-interop/luna-script-integration.md)).
3. Confirm whether the other Moon repositories contain execution engines of
   their own (`O-02`).
4. Approve Phase 1 scope and budget before any crate is created.
