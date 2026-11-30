#!/bin/sh
# Every local check, in the same order as CI. Run this before committing.
#
# Design notes:
#   * it does not stop at the first failure, so one run reports every problem;
#   * the .NET steps are skipped with a note when no SDK is installed, which is
#     the supported state for a Rust-only checkout, and so is `cargo deny` when
#     the tool is absent -- CI is the authority in both cases;
#   * it needs nothing but cargo, a C compiler and (optionally) the .NET SDK.
set -u
cd "$(dirname "$0")/.." || exit 2

failures=0
skipped=0

run() {
    name=$1
    shift
    printf '\n== %s\n' "$name"
    if "$@"; then
        return 0
    fi
    printf 'FAILED: %s\n' "$name" >&2
    failures=$((failures + 1))
    return 1
}

skip() {
    printf '\n== %s\n   skipped: %s\n' "$1" "$2"
    skipped=$((skipped + 1))
}

run "formatting"        cargo fmt --all -- --check
# The redirection lives inside the shell so the step header still reaches stdout.
run "lockfile"          sh -c 'cargo metadata --locked --format-version 1 > /dev/null'
run "lints"             cargo clippy --locked --workspace --all-targets -- -D warnings
run "rust tests"        cargo test --locked --workspace
# Report-only: a shared machine is too noisy to gate on, so the 10% baseline gate
# (benches/baseline.txt) is for a developer's own machine, not for this script.
run "benchmarks"        cargo run --locked --release --quiet -p bench -- --report
run "documentation"     cargo run --locked --quiet -p doccheck
run "runtime library"   cargo build --locked -p moonln-abi --release
run "architecture"      cargo run --locked --quiet -p archcheck -- --lib target/release/libmoonln_abi.a

run "C header (C11)"    cc -std=c11 -Wall -Wextra -Wpedantic -Werror -fsyntax-only \
                            -I ffi/include ffi/tests/abi_smoke.c
run "C header (C++17)"  c++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -fsyntax-only \
                            -I ffi/include ffi/tests/abi_smoke.c
run "C conformance"     sh -c 'cc -std=c11 -I ffi/include ffi/tests/abi_call.c \
                            target/release/libmoonln_abi.a -lpthread -ldl -lm \
                            -o target/abi_call && ./target/abi_call'
run "C++ conformance"   sh -c 'c++ -std=c++17 -I ffi/include ffi/tests/abi_call_cpp.cpp \
                            target/release/libmoonln_abi.a -lpthread -ldl -lm \
                            -o target/abi_call_cpp && ./target/abi_call_cpp'

if command -v cargo-deny > /dev/null 2>&1; then
    run "dependency policy" cargo deny check
else
    skip "dependency policy" "cargo-deny not installed; CI still enforces it"
fi

if command -v dotnet > /dev/null 2>&1; then
    run ".NET binding build"  dotnet build bindings/csharp/MoonLn.Runtime/MoonLn.Runtime.csproj \
                                  -c Release --nologo -v quiet
    run ".NET conformance"    env MOONLN_ABI_PATH="$PWD/target/release/libmoonln_abi.so" \
                                  dotnet run --project bindings/csharp/MoonLn.Runtime.Tests -c Release
else
    skip ".NET binding" "no dotnet on PATH; the binding is optional by design"
fi

printf '\n'
if [ "$failures" -eq 0 ]; then
    printf 'all checks passed (%d skipped)\n' "$skipped"
    exit 0
fi

printf '%d check(s) failed (%d skipped)\n' "$failures" "$skipped" >&2
exit 1
