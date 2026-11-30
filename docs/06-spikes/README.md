# Phase 1 technical spikes

Six experiments, run to replace assumptions with numbers before the architecture
is frozen. Each one lives in `spikes/`, is excluded from the Cargo workspace, and
must never be imported by runtime code: a prototype that becomes a component
stops being an experiment.

| Spike | Question | Feeds |
| --- | --- | --- |
| [S1](S1-value-representation.md) | Which in-memory value representation? | `O-03`, ADR-0003 |
| [S2](S2-interpreter-throughput.md) | What does an interpreter cost against native code? | `O-01`, ADR-0002 |
| [S3](S3-cranelift.md) | Is Cranelift good enough as the first AOT backend? | ADR-0008 (reserved) |
| [S4](S4-garbage-collection.md) | Non-moving mark-sweep, or moving compaction? | `O-04`, ADR-0003 |
| [S5](S5-startup-and-abi-cost.md) | What do start-up and an ABI call cost? | performance budgets |
| [S6](S6-handle-representation-cost.md) | What does a handle representation cost? | ADR-0016 |

## Shared method

Every spike follows the same rules, so the numbers can be compared and audited:

* **One variable per experiment.** The same workload runs against every
  candidate; nothing else changes.
* **Repetition.** Each configuration runs several times; the median and the
  minimum are both reported. The minimum is the least noisy estimate of the
  cost; the median shows the spread.
* **Correctness before speed.** Every kernel checks its own result against a
  closed form or a reference implementation. A benchmark of a wrong answer is
  worthless.
* **Raw output committed.** `spikes/results/*.txt` holds the exact stdout of each
  run, including the environment header. The reports quote those files.
* **Limitations written down.** Each report ends with what the experiment does
  *not* prove.

## Shared environment

All measurements were taken on the same machine, on a shared virtual host:

| Item | Value |
| --- | --- |
| CPU | AMD EPYC 9B14, 4 vCPU visible to the guest |
| Memory | 15 GiB |
| Kernel | Linux 6.8.0-1055-gke x86_64 |
| Rust | 1.100.1 (2026-11-25) |
| C | gcc 14.2.0 (Debian 14.2.0-19) |
| Build | `cargo --release` (opt-level 3, lto off, codegen-units 16); C with `-O2` |

The host is shared, so absolute times vary between runs by up to roughly 25% for
the noisier kernels. Differences smaller than that are not treated as real in the
conclusions.

## Reproducing

```bash
cd spikes/s1-value-repr && ./run.sh    # writes ../results/s1.txt
cd spikes/s2-interpreter && ./run.sh
cd spikes/s3-cranelift && ./run.sh
cd spikes/s4-gc && ./run.sh
cd spikes/s5-startup-abi && ./run.sh
```

Each script prints its environment header, builds, runs, and tees the output into
`spikes/results/`. S3 needs to fetch Cranelift from crates.io; the others need
nothing beyond the pinned toolchain and a C compiler.

One extra measurement lives outside the spike directories, because it needs the
.NET SDK and the spikes deliberately do not:

```bash
bindings/csharp/measure-startup.sh    # writes spikes/results/s5-dotnet.txt
```

It measures the start-up of an empty .NET 8 process, for comparison with S5's
Rust and C numbers. Its result is why no language is routed through .NET
([ADR-0015](../03-decisions/ADR-0015-language-bridge-scope.md)).
