#!/bin/sh
# Reproduces spike S1 and writes the raw output to ../results/s1.txt.
set -eu
cd "$(dirname "$0")"
{
  echo "# S1 value representation"
  echo
  echo "## Environment"
  uname -srm
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "cores: $(nproc)"
  echo "rustc: $(rustc -vV | head -1)"
  echo "build: cargo --release (opt-level=3, lto=false, codegen-units=16)"
  echo "note: single machine, 7 repetitions, median and min reported"
  echo
  echo "## Raw output"
  cargo run --release --quiet 2>/dev/null
} | tee ../results/s1.txt
