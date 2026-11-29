# S1 — Value representation

**Status:** complete. Raw output: `spikes/results/s1.txt`.
**Feeds:** `O-03`, ADR-0003.

## 1. Hypothesis

A 64-bit NaN-boxed value is the best trade-off for MoonLn: it keeps every value
in one word, stores `f64` without a heap object, and costs nothing at the C
boundary. The 16-byte tagged struct will lose on memory and bulk copying, and a
tagged pointer will match NaN-boxing on speed but cannot hold a double.

## 2. Method

Three encodings, implemented in one crate, exercised by the same three workloads
with the same data (4,000,000 integers):

| Encoding | Size | Integers | Doubles | Pointers |
| --- | --- | --- | --- | --- |
| `nanbox` | 8 bytes | low 32 bits of a quiet-NaN pattern | stored directly | 48-bit payload in a NaN pattern |
| `tagged16` | 16 bytes | `{tag, payload}` pair | payload bits | payload word |
| `taggedptr` | 8 bytes | shifted left 3 bits | behind a pointer | low 3 bits as tag |

Workloads:

1. **copy** — append 4M encoded values into a preallocated vector, measuring
   write bandwidth;
2. **sum** — decode and accumulate 4M integer values, measuring decode cost;
3. **ffi** — pass each value through a `#[inline(never)] extern "C"` function,
   measuring what the boundary costs for that representation.

Each workload runs 7 times; the median and minimum are reported. Every encoding
is asserted correct before any timing starts (negative integers, `1.5` as a
double, a boxed pointer, nil, boolean).

## 3. Results

| Workload | nanbox | tagged16 | taggedptr |
| --- | --- | --- | --- |
| Size per value | 8 B | 16 B | 8 B |
| Array of 4M values | 32.0 MB | 64.0 MB | 32.0 MB |
| copy, median ns/value | 0.642 | 8.264 | 0.626 |
| sum, median ns/value | 0.410 | 0.487 | 0.411 |
| ffi, median ns/value | 1.487 | 1.498 | 1.480 |

## 4. Limitations

* The **copy** number for `tagged16` is not a pure 2× effect. The 8-byte loops are
  vectorized by LLVM into wide stores; the 16-byte loop is not, so part of the 13×
  gap is a missed optimization rather than the representation. The 2× memory
  footprint, however, is real and unavoidable.
* The **ffi** workload calls a trivial function. It measures the cost of passing
  the representation, not of marshalling a real value into a runtime call.
* No collector is involved, so this says nothing about how a representation
  interacts with marking or moving.
* The pointer payload of `nanbox` is limited to 48 bits; on a target with 57-bit
  virtual addresses that would need re-examination.

## 5. Conclusion

* Memory: `tagged16` doubles the footprint for every value, including the common
  integer and boolean cases.
* Decode: all three are within 20% of each other; decoding is not the
  discriminator.
* Copy: the two 8-byte encodings are indistinguishable; the 16-byte one is far
  behind in this loop.
* `taggedptr` matches `nanbox` on these workloads but cannot represent a double
  without allocating, which turns every floating-point operation into a potential
  allocation.

## 6. Recommendation

**NaN-boxed 64-bit values for `O-03`**, with two conditions recorded now:

1. the encoder must canonicalize NaNs, or a computed NaN would be read as a
   tagged value;
2. the implementation must document the 48-bit pointer payload limit and revisit
   it if a supported target needs wider addresses.

The 16-byte form is rejected for the value stack and object fields. It remains a
reasonable shape for an *object header*, which is a different question and is not
decided here.
