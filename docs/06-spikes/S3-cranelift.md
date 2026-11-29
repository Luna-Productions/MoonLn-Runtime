# S3 — Cranelift as the initial AOT backend

**Status:** complete. Raw output: `spikes/results/s3.txt`.
**Feeds:** ADR-0008 (reserved), ADR-0002.

## 1. Hypothesis

Cranelift generates code within about 2× of a C compiler for a scalar loop, and
compiles a small function in well under a millisecond — fast enough to compile on
demand and to serve as the first AOT backend.

## 2. Method

The `sum` kernel from S2, expressed as Cranelift IR through
`cranelift-frontend`, compiled with `cranelift-jit` for the host ISA, then called
20,000,000 times through a function pointer.

Two optimisation levels are measured, because Cranelift's default is `none`:

* `opt_level=none` — what a careless integration gets;
* `opt_level=speed` — what the backend should use.

The native baseline is the same kernel in C (`cc -O2`, from
`spikes/s2-interpreter/bench.c`).

## 3. Results

| Configuration | Compile time | Run, median | Run, min |
| --- | --- | --- | --- |
| Cranelift, `opt_level=none` | 288 µs | 12.08 ms | 11.83 ms |
| Cranelift, `opt_level=speed` | 256 µs | 11.98 ms | 11.82 ms |
| C, `cc -O2` | — | 5.92 ms | 5.88 ms |

Cranelift is **2.0× slower than C** on this kernel, and the optimisation level
makes no measurable difference.

## 4. Limitations

* One function, one shape. A loop with a single induction variable and one
  accumulator is the best case for a code generator and says little about call
  overhead, register pressure or large function bodies.
* The C baseline is auto-vectorized; Cranelift does not auto-vectorize. The 2×
  gap is best explained by that, but this experiment does not prove it — proving
  it needs the generated assembly inspected, which was not done.
* The measured compile time excludes ISA construction and module creation, which
  happen once per process outside the timer. A cold start pays them.
* Only JIT is measured. AOT object emission (`cranelift-object`) is a different
  path and was not exercised.
* Cranelift was pinned at 0.118 because that is what resolved at the time; the
  API moves between minor versions.

## 5. Conclusion

* Compilation is fast: **under 300 µs** for this function. That is compatible with
  compiling a module during load.
* Generated code is **2× slower than C** on a vectorizable loop. For scalar code
  the gap should be much smaller; the measured gap is consistent with missing
  vectorization rather than poor instruction selection.
* `opt_level` is not a knob that can be left at its default; the integration must
  set it explicitly, even though this kernel does not show a difference.

## 6. Recommendation

Cranelift is **viable as the first AOT backend**, with three conditions:

1. set `opt_level=speed` explicitly in the compiler configuration;
2. benchmark a representative function (calls, branches, memory access) before
   ADR-0008 is accepted, not just a reduction loop;
3. keep the backend behind the architecture's engine boundary, so a slower or
   better backend can replace it without touching the runtime.

This spike does not decide ADR-0008. It removes "Cranelift is too slow to compile"
as an objection and leaves "Cranelift's code is 2× off C" on the table.
