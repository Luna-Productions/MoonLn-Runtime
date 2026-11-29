#!/bin/sh
# Reproduces spike S3 into ../results/s3.txt.
set -eu
cd "$(dirname "$0")"
{
  echo "# S3 Cranelift as the initial AOT backend"
  echo
  echo "## Environment"
  uname -srm
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "cores: $(nproc)"
  echo "rustc: $(rustc -vV | head -1)"
  echo "cranelift: $(grep -m1 '^cranelift-codegen' Cargo.lock | sed 's/.*= //')"
  echo "build: cargo --release (opt-level=3)"
  echo "note: JIT, default flags (opt_level=none), one function, 5 runs"
  echo
  echo "## Raw output"
  cargo run --release --quiet 2>/dev/null
  echo
  echo "## Native C baseline, same kernel (cc -O2)"
  cc -std=c11 -O2 -fno-tree-vectorize -o /tmp/s3_scalar ../s2-interpreter/bench.c
  /tmp/s3_scalar | grep -E 'sum'
} | tee ../results/s3.txt
