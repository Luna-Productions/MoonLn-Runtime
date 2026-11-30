#!/bin/sh
# Reproduces spike S6 into ../results/s6.txt.
set -eu
cd "$(dirname "$0")"
{
  echo "# S6 handle representation cost"
  echo
  echo "## Environment"
  uname -srm
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "cores: $(nproc)"
  echo "rustc: $(rustc -vV | head -1)"
  echo "note: 20M calls per round, 7 rounds, min and median reported; table of 1024 live objects"
  echo
  echo "## Measurements"
  cargo build --release --quiet
  ./target/release/s6-handle-cost
} | tee ../results/s6.txt
