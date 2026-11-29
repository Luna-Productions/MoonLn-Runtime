#!/bin/sh
# Reproduces spike S5 into ../results/s5.txt.
set -eu
cd "$(dirname "$0")"
root=$(cd ../.. && pwd)
{
  echo "# S5 start-up cost and C ABI round-trip cost"
  echo
  echo "## Environment"
  uname -srm
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "cores: $(nproc)"
  echo "rustc: $(rustc -vV | head -1)"
  echo "cc: $(cc --version | head -1)"
  echo "note: 200 process spawns per binary; 20M ABI calls per measurement"
  echo
  echo "## Process start-up (Rust vs C, empty main)"
  cargo build --release --quiet
  cc -std=c11 -O2 -o /tmp/s5_startup_c startup.c
  ./target/release/s5 ./target/release/startup_rust /tmp/s5_startup_c
  echo
  echo "## C ABI round-trip"
  ( cd "$root" && cargo build -p moonln-abi --release --quiet )
  cc -std=c11 -O2 -I "$root/ffi/include" -o /tmp/s5_abi_bench abi_bench.c \
     "$root/target/release/libmoonln_abi.a" -lpthread -ldl -lm
  /tmp/s5_abi_bench "$root/target/release/libmoonln_abi.so"
} | tee ../results/s5.txt
