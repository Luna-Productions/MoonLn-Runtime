# S6 — Handle representation cost

**Status:** complete. Raw output: [`spikes/results/s6.txt`](../../spikes/results/s6.txt).
**Feeds:** [ADR-0016](../03-decisions/ADR-0016-cross-context-handle-identity.md), ADR-0003.

## 1. Hypothesis

A handle that carries a context identity will cost more than one that does not:
either more bytes on the wire, or an extra lookup. If the cost is negligible the
decision can be made on safety alone; if it is not, the cost belongs in the
decision record.

## 2. Method

Four kernels over a table of 1 024 live objects, 20 000 000 calls per round, seven
rounds, minimum and median reported:

1. **pass** — hand a handle by value to an `extern "C"` function that combines its
   fields. This is the calling-convention cost of 8 bytes against 16 bytes.
2. **resolve-index** — `{index, generation}` resolved by indexing the slot array
   and comparing the generation. This is the current design.
3. **resolve-context** — `{context, index, generation}` resolved by comparing the
   context first, then as above.
4. **resolve-id-map** — `{object, generation}` resolved through a hash map, which
   is what keeping the 8-byte layout *and* giving each object a process-wide id
   would cost.

Every kernel is checked against a reference computation before timing, and the
three rejections (foreign context, stale generation, unknown object) are asserted
as well as the acceptances. The current design's failure is asserted too: a
handle that a second Context would issue resolves successfully, which is the
defect ADR-0016 exists to fix.

## 3. Results

| Kernel | Minimum | Median |
| --- | --- | --- |
| `pass8` (8-byte handle by value) | 0.508 ns | 0.805 ns |
| `pass16` (16-byte handle by value) | 0.474 ns | 0.805 ns |
| `resolve_index` (current) | 0.878 ns | 0.885 ns |
| `resolve_context` (context id + slot) | 0.865 ns | 0.871 ns |
| `resolve_id_map` (hash map) | 7.734 ns | 7.807 ns |

| Difference | Minimum |
| --- | --- |
| 16-byte minus 8-byte, passing | −0.035 ns (below noise) |
| context check minus none | −0.013 ns (below noise) |
| hash map minus slot array | +6.856 ns |

## 4. Interpretation

* **Widening the handle is free on this target.** Passing 16 bytes instead of 8
  costs nothing measurable on Linux x86-64, and comparing one more field costs
  nothing measurable either. At ~0.9 ns per resolve against a 163 ns
  `moonln_module_run`, an explicit context identity would be invisible.
* **The cheap-looking alternative is the expensive one.** Keeping 8 bytes by
  giving objects process-wide ids requires a map from id to slot, and that costs
  ~6.9 ns per resolve — about eight times the current cost, and roughly 4% of a
  `module_run` on the benchmark baseline.
* The pass measurements are near the loop's own overhead (compare, branch,
  accumulate), which is why the minimum is used for the comparison: the median of
  both variants is identical at 0.805 ns.

## 5. Limitations

* **Linux x86-64 only.** The result does not transfer to Windows. The Microsoft
  x64 ABI passes an argument in a register only if it is 1, 2, 4 or 8 bytes:
  "Any argument that doesn't fit in 8 bytes, or isn't 1, 2, 4, or 8 bytes, must be
  passed by reference." A 16-byte handle would therefore cross the boundary as a
  pointer on Windows and in two registers on Linux, and no runner in this
  repository can measure the difference (`G-18` covers ARM64; there is no
  Windows benchmark job either). The ADR records this as an unmeasured cost.
* The table is small (1 024 slots, all live, no churn). Slot reuse, free-list
  behaviour and cache pressure at realistic sizes are not measured.
* The hash map is `std::collections::HashMap` with the default hasher. A faster
  hasher would narrow the gap, not close it: the gap is the indirection, not the
  hash function.
* The kernels are synthetic. They measure the resolution step, not a full
  `module_run` with a handle.

## 6. Conclusion

The safety property is affordable: an explicit context identity costs nothing
measurable on the reference target. The alternatives that try to buy it while
keeping the 8-byte layout pay 6.9 ns per resolve or cap the context space. That
reverses the intuitive ordering — the "compatible" option is the expensive one —
and it is the measurement [ADR-0016](../03-decisions/ADR-0016-cross-context-handle-identity.md)
rests on.
