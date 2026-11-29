# S2 — Register-interpreter throughput

**Status:** complete. Raw output: `spikes/results/s2.txt`.
**Feeds:** `O-01`, ADR-0002.

## 1. Hypothesis

A register-based interpreter is 10–50× slower than optimized native code on
arithmetic loops, and the dispatch strategy is a second-order effect: `match`
dispatch in Rust should be at least as fast as a table of function pointers.

## 2. Method

One instruction set (eight opcodes: `load`, `add`, `add-imm`, `lt-imm`,
`jmp-if-false`, `jmp`, `mov`, `ret`), three kernels, two dispatch loops:

| Kernel | Work |
| --- | --- |
| `sum` | `sum(1..=20,000,000)` |
| `fib` | iterative `fib(3,000,000)` |
| `nested` | `3000 × 3000` accumulate `i + j` |

* **`match`** — `match` on an enum, the natural Rust interpreter shape.
* **`table`** — an array of handler function pointers indexed by an opcode
  resolved once at load time.

The native baseline is the same three kernels in C, compiled with `cc -O2`
(`spikes/s2-interpreter/bench.c`). Each configuration runs 5 times; every run
asserts its result against a closed form before it is timed.

## 3. Results

| Kernel | Interpreter `match` | Interpreter `table` | Native C `-O2` | `match` / C |
| --- | --- | --- | --- | --- |
| `sum` median ms | 184.5 | 339.3 | 5.90 | 31× |
| `sum` min ms | 172.7 | 338.3 | 5.87 | 29× |
| `fib` median ms | 38.9 | 67.4 | 0.92 | 42× |
| `fib` min ms | 38.4 | 67.0 | 0.91 | 42× |
| `nested` median ms | 94.8 | 178.2 | 2.66 | 36× |
| `nested` min ms | 94.4 | 177.7 | 2.64 | 36× |

Table dispatch is 1.8× to 2.5× slower than `match` on every kernel.

## 4. Limitations

* The kernels are pure arithmetic: no calls, no object access, no bounds checks,
  no garbage collection. A real workload will be slower per operation and will
  spend more time outside the dispatch loop.
* The C baseline is auto-vectorized for `sum` and `nested`. That is the honest
  comparison — a user compares against a native program, not against scalar C —
  but it means part of the gap is "the interpreter does not vectorize", which no
  dispatch strategy can fix.
* The instruction set is minimal. Production interpreters use superinstructions,
  inline caches and specialized opcodes; each narrows the gap, and none is
  measured here.
* The `sum` kernel's median varied between runs by up to 25% (135 ms to 185 ms)
  on this shared host. The minimum is the more stable figure and is reported
  alongside.

## 5. Conclusion

* The interpreter is **29–42× slower** than optimized native code on these
  kernels. That is the expected order of magnitude for a bytecode interpreter
  without superinstructions, and it is compatible with the architecture's plan:
  the interpreter is the correctness baseline, and the AOT path exists for
  throughput.
* **Dispatch strategy matters and is cheap to get right.** A function-pointer
  table is consistently ~2× slower than `match`. Rust's `match` compiles to a jump
  table with the opcode in a register; the table version adds an indirect call and
  defeats inlining of the handler bodies.
* Nothing here justifies a JIT. A 30× gap on tight arithmetic is a reason to
  compile hot modules ahead of time, not to add a runtime compiler to the core.

## 6. Recommendation

For `O-01`: **interpreter first, `match` dispatch, with superinstructions added in
Phase 2**. Record the measured ratio as the baseline that any future execution
engine must beat, and require a real workload before revisiting JIT.
