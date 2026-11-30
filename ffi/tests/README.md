# ABI contract and conformance programs

Three programs, two different jobs. Keeping them apart matters: a compile-only
check proves the header is valid, a conformance program proves the library
behaves as the header says.

| File | Kind | Invocation | What it proves |
| --- | --- | --- | --- |
| `abi_smoke.c` | Compile only, `-fsyntax-only` | `cc -std=c11 -Wall -Wextra -Wpedantic -Werror -fsyntax-only -I ffi/include ffi/tests/abi_smoke.c` | The header is valid C11 **and** C++17, and the layout, offsets and status values are what the contract claims. No library needed. |
| `abi_call.c` | Link and run | `cc -std=c11 -I ffi/include ffi/tests/abi_call.c target/release/libmoonln_abi.a -lpthread -ldl -lm -o /tmp/abi_call && /tmp/abi_call` | The real library returns the documented values: version negotiation, status names, invalid-argument handling, Context and module lifecycle, and every published conformance vector. 176 checks. |
| `abi_call_cpp.cpp` | Link and run | Same, with `c++ -std=c++17` | The header is usable from C++ without casts or warnings. 10 checks. |

All three must exit 0. `scripts/check.sh` runs them in this order, and CI runs
the same commands.

## Why `abi_smoke.c` also compiles as C++

The header is consumed by C and C++ hosts, and a C-only header that fails in C++
is a broken contract for half its audience. The check is free, so it is always
run. Two rules follow from it:

* a C struct field must never be named `class`, `new`, `delete`, `template`,
  `operator`, `namespace`, `this` or `bool`;
* a `typedef` name must not collide with a C++ standard type.

## Adding a function to the ABI

1. Declare it in `ffi/include/moonln.h`, with its status codes and ownership
   rules in the comment.
2. Implement it in `crates/moonln-abi`, wrapped in `catch_unwind`, validating
   arguments before writing anything.
3. Add a check to `abi_call.c`. A function without a check is a function whose
   behaviour is unverified.
4. If the .NET binding should expose it, add the P/Invoke in
   `bindings/csharp/MoonLn.Runtime/NativeMethods.cs` and a check in
   `MoonLn.Runtime.Tests`. `archcheck` fails the build if you declare a symbol the
   header does not have.

`tools/archcheck --lib` compares the header's declarations with the library's
exported symbols, so a declaration without an implementation, or an export
without a declaration, fails the build.
