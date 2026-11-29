# S5 — Start-up and ABI round-trip cost

**Status:** complete. Raw output: `spikes/results/s5.txt`.
**Feeds:** the performance budgets in the architecture spec.

## 1. Hypothesis

The cost of crossing the C ABI is a few nanoseconds, so it will never be the
bottleneck; process start-up dominates the latency of a short CLI invocation.

## 2. Method

Three measurements:

1. **Process start-up** — 200 spawns each of an empty Rust binary and an empty C
   binary, timed from `Command::spawn` to exit.
2. **Direct ABI call** — 20,000,000 calls to `moonln_abi_version` and to
   `moonln_status_name`, statically linked against the real
   `libmoonln_abi.a`, with the result stored through a `volatile` pointer so the
   loop cannot be deleted.
3. **Dynamic loading** — the same calls through `dlopen`/`dlsym`, plus 200
   `dlopen`/`dlclose` cycles to measure what a plugin host pays to load the
   runtime.

## 3. Results

| Measurement | Value |
| --- | --- |
| Empty Rust binary, median of 200 spawns | 0.775 ms |
| Empty C binary, median of 200 spawns | 0.551 ms |
| Rust start-up overhead | +0.224 ms |
| `moonln_abi_version`, direct call | 1.83 ns |
| `moonln_status_name`, direct call | 1.49 ns |
| `moonln_abi_version`, through `dlsym` | 2.68 ns |
| `moonln_status_name`, through `dlsym` | 2.36 ns |
| `dlopen` + `dlclose` | 155.5 µs |
| Empty .NET 8 console app, median of 40 spawns (added later) | 33 ms |

The .NET figure was measured after the report was first written, by
`bindings/csharp/measure-startup.sh`, raw output in
[`spikes/results/s5-dotnet.txt`](../../spikes/results/s5-dotnet.txt). It is
included here because it settles a design question the other rows cannot: whether
routing other languages through a .NET host is affordable. At 33 ms against
0.78 ms, it is not, which is the measurement behind
[ADR-0015](../03-decisions/ADR-0015-language-bridge-scope.md).

## 4. Limitations

* The page cache is warm and the binaries are small. A cold start on a spinning
  disk, or a large runtime image, would be slower — this is a lower bound.
* **Context creation, module loading and instance start-up are not measured,
  because they do not exist.** The only runtime operations available are the two
  Phase 1 functions, which read a constant and return a static pointer. These
  numbers say nothing about the cost of a real context.
* The ABI numbers include the loop overhead (compare, branch, store) which is a
  fraction of a nanosecond; the true call cost is slightly lower.
* `dlopen` cost depends on relocation count; a real runtime will have more symbols
  and a higher load cost than this two-symbol library.

## 5. Conclusion

* **An ABI call is cheap**: under 3 ns, and under 2 ns when statically linked. No
  design decision should be made to avoid ABI calls on performance grounds; the
  argument for fewer crossings is correctness and error handling, not speed.
* **Process start-up is the floor for CLI latency**: about 0.8 ms for a Rust
  binary, of which 0.22 ms is Rust-specific runtime initialization. A 5 ms
  end-to-end budget for `moonln run` is achievable and leaves room for real work.
* **Loading the runtime once matters**: 155 µs per `dlopen` means a host that
  loads per call pays 50,000× the cost of a call.

## 6. Recommendation

Adopt these as the Phase 2 budgets, to be revised with measurements rather than
estimates:

| Budget | Value | Basis |
| --- | --- | --- |
| Trivial ABI call | ≤ 5 ns | measured 1.5–2.7 ns, with headroom |
| Process start to `main` | ≤ 2 ms | measured 0.8 ms |
| `moonln run` end to end, hello world | ≤ 10 ms | start-up plus one context plus one module load, to be confirmed in Phase 2 |
| Runtime load (`dlopen`) | ≤ 1 ms | measured 156 µs for two symbols; more symbols will cost more |
