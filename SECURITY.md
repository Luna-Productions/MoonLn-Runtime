# Security Policy

MoonLn is the runtime that will execute untrusted code — community Luna Script
derivatives, plugins, and game mods. A memory-safety or sandbox defect here is
not a bug in one product; it is a bug in every product built on the runtime.
Reports are therefore taken seriously even before the first release.

## Project status

There is **no runtime implementation and no release** yet. This repository
currently contains architecture documents, a C header proposal and brand assets.
That shapes what a report can be about today.

| Version | Supported |
| --- | --- |
| none released | — |
| `main` (documentation phase) | Yes, for design and supply-chain issues |

## Reporting a vulnerability

Use **GitHub private vulnerability reporting** on this repository: *Security* tab
→ *Report a vulnerability*. It creates a private advisory visible only to the
maintainers, with a place to attach proof-of-concept code.

If that channel is unavailable, open a normal issue that says only "I have a
security report, please open a private channel" — **do not include details,
exploit code or affected paths in a public issue.**

Please include:

* what you affected (document, header, workflow, dependency, or behaviour);
* the version, commit or branch;
* reproduction steps, or the smallest input that shows the problem;
* the impact you believe it has, and any preconditions;
* whether you intend to publish, and on what timeline.

## What is in scope

| Area | Examples |
| --- | --- |
| Sandbox and isolation | Escaping a Context's capability set; reading another Context's heap; surviving a resource quota. |
| Verifier | A module that passes verification but produces memory-unsafe or type-confused execution. |
| ABI safety | A documented call sequence that corrupts the runtime, leaks a handle, or double-frees. |
| Panics | Any input that makes the runtime abort the host process instead of returning `MOONLN_E_PANIC`. |
| Supply chain | A dependency, workflow or build script that can execute code or exfiltrate data. |
| Documentation | A design in these documents that would produce a vulnerable runtime if implemented as written. |

## What is out of scope

* **Hostile native callers.** A C program can corrupt its own process by
  definition. The ABI guarantees that the *runtime* does not corrupt itself; it
  cannot protect a host from itself (`ADR-0004` §4).
* Bugs in the Luna Script compiler, Moon Tool, Moon PlayGame, .NetMoon or
  MoonApp — report those in their own repositories.
* Denial of service against a host that grants unlimited budgets. Resource
  exhaustion is only a vulnerability when a quota or isolation boundary is
  bypassed.
* Issues that require the attacker to already control the host process,
  environment variables, or the module files on disk.

## Security model in brief

The full design is in the
[architecture specification §12](docs/01-architecture/architecture-specification.md)
and the [interoperability design](docs/02-interop/interoperability-design.md).

| Property | Mechanism |
| --- | --- |
| Memory safety | Rust throughout the runtime; `unsafe` confined to named crates with documented invariants, Miri and fuzzing in CI. |
| No ambient authority | A Context can only do what it was explicitly granted; capabilities are revocable and auditable. |
| Verification before execution | Every module is verified before it runs; the verifier is fuzzed. |
| Fault containment | Traps become values; panics are caught at the ABI boundary and poison only the Context. |
| Resource limits | Per-Context heap, instruction, stack and wall-clock budgets. |
| No data-as-code | If JIT is ever enabled, W^X memory and verified IR only. |

## Handling process

These are targets, not contractual SLAs, because the project has no release
train yet:

| Step | Target |
| --- | --- |
| Acknowledgement | 3 working days |
| Initial assessment (severity, affected design) | 10 working days |
| Fix or documented mitigation | Depends on severity; coordinated with the reporter |
| Advisory publication | After a fix ships, or 90 days after the report, whichever is sooner, unless the reporter agrees to a longer embargo |

Credit is given in the advisory unless the reporter asks otherwise.

## For contributors

Changes that touch the security model — capabilities, the verifier, isolation
levels, budgets, `unsafe` blocks — need an ADR or an update to an existing one,
plus a review from the runtime lead. See
[CONTRIBUTING.md](CONTRIBUTING.md).
