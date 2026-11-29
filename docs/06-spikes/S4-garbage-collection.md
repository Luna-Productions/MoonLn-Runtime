# S4 — Non-moving mark-sweep versus moving compaction

**Status:** complete. Raw output: `spikes/results/s4.txt`.
**Feeds:** `O-04`, ADR-0003.

## 1. Hypothesis

A non-moving mark-sweep collector is the right first choice: its pauses are in the
same order of magnitude as compaction's, it never invalidates a pointer or a
handle, and it needs no forwarding table. Moving compaction will allocate faster
and use less memory, but not by enough to pay for pointer invalidation.

## 2. Method

Two collectors over the same object graph and the same workload, in one crate,
addressed by index rather than by pointer so the measurement is of the collector
and not of pointer chasing:

| Collector | Allocation | Collection |
| --- | --- | --- |
| `marksweep` | free list of reclaimed slots, then bump | mark from roots, sweep unmarked into the free list |
| `compact` | bump into the active semispace | mark, copy survivors in address order into the other semispace, fix links and roots |

Workload: a forest of 128 binary trees × 1,000 nodes (32 bytes each). Each round
allocates the whole forest, keeps half the trees as roots (the halves alternate),
and collects. Exactly 50% of the heap is garbage at every collection. Eight
rounds, single-threaded, no concurrent or incremental marking.

Both collectors reach a steady state after round 1, which is the state that is
reported.

## 3. Results

| Metric | mark-sweep | compaction |
| --- | --- | --- |
| Allocation cost | 6.0 ns/object | 4.9 ns/object |
| Pause, median | 546 µs | 462 µs |
| Pause, worst | 555 µs | 898 µs |
| Live objects | 64,000 | 64,000 |
| Heap after steady state | 6.14 MB (192k slots) | 8.19 MB (both semispaces) |
| Pointer stability | objects never move | every surviving object moves |

## 4. Limitations

* Pauses are **stop-the-world full-heap marks**. No incremental marking, no write
  barriers, no card table, no generational split. The numbers are a floor, not a
  prediction of a production collector.
* The graph is a forest of trees with no cycles, no mutation between collections
  and no finalizers. Real programs allocate short-lived objects, which is where a
  generational design earns its complexity — and which this experiment does not
  model.
* Allocation is measured with the tree construction included; a pure allocation
  loop would show a larger advantage for bump allocation.
* Compaction's worst pause (898 µs) is on the first rounds, before the semispaces
  reach steady state. It is reported because that is what a cold start looks like.

## 5. Conclusion

* Allocation: compaction is **18% faster** (4.9 vs 6.0 ns). Real, but not the
  order-of-magnitude difference that is often assumed, because the mark-sweep free
  list is a single pop.
* Pauses: the medians are within 15% of each other; compaction's worst case is
  **62% higher** because it copies every survivor and then fixes every link.
* Memory: compaction uses about a third more memory at steady state in this
  prototype, because both semispaces exist at once.
* The decisive difference is not speed. Compaction **moves objects**, which means
  every handle, every cached pointer and every in-flight FFI borrow has to be
  updated or forbidden. Mark-sweep keeps addresses stable, which is exactly what
  the C ABI and the handle design in ADR-0003 assume.

## 6. Recommendation

**Non-moving mark-sweep for `O-04`**, with these conditions:

1. the sweep must be able to run incrementally before the pause budget in the
   architecture spec is at risk;
2. the heap must be able to return whole spans to the operating system, or a
   long-lived context will never shrink;
3. compaction stays on the table as a fallback if fragmentation — not pause — turns
   out to be the real problem, and the decision is revisited with a workload that
   has short-lived objects.

The moving design is not rejected on principle. It is rejected for v0 because it
adds pointer invalidation to a runtime whose main selling point is a stable C ABI.
