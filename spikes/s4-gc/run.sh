#!/bin/sh
# Reproduces spike S4 into ../results/s4.txt.
set -eu
cd "$(dirname "$0")"
{
  echo "# S4 collector shape: non-moving mark-sweep vs moving compaction"
  echo
  echo "## Environment"
  uname -srm
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "cores: $(nproc)"
  echo "rustc: $(rustc -vV | head -1)"
  echo "build: cargo --release (opt-level=3, lto=false, codegen-units=16)"
  echo "note: 8 rounds, 50% garbage per round, single-threaded, no concurrent marking"
  echo
  echo "## Raw output"
  cargo run --release --quiet 2>/dev/null
} | tee ../results/s4.txt
