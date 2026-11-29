#!/bin/sh
# Reproduces spike S2 (interpreter and C baseline) into ../results/s2.txt.
set -eu
cd "$(dirname "$0")"
{
  echo "# S2 register-interpreter dispatch throughput"
  echo
  echo "## Environment"
  uname -srm
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "cores: $(nproc)"
  echo "rustc: $(rustc -vV | head -1)"
  echo "cc: $(cc --version | head -1)"
  echo "build: rust cargo --release (opt-level=3); C cc -O2"
  echo "note: 5 repetitions, median and min reported"
  echo
  echo "## Interpreter (Rust)"
  cargo run --release --quiet 2>/dev/null
  echo
  echo "## Native baseline (C, -O2)"
  cc -std=c11 -O2 -o /tmp/s2_bench bench.c
  /tmp/s2_bench
} | tee ../results/s2.txt
