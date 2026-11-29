/*
 * abi_call_cpp.cpp — the same conformance checks compiled as C++17.
 *
 * The header must be usable from both languages, and the symbols must link from
 * both. This file is deliberately not a superset of abi_call.c: it proves that
 * `extern "C"` linkage, the static_assert macro and the POD layout all behave
 * under C++ name mangling rules.
 *
 * Build and run:
 *   c++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -I ffi/include \
 *       ffi/tests/abi_call_cpp.cpp target/release/libmoonln_abi.a \
 *       -lpthread -ldl -lm -o /tmp/abi_call_cpp && /tmp/abi_call_cpp
 */

#include <cstdint>
#include <cstring>
#include <iostream>

#include "moonln.h"

namespace {

int failures = 0;
int checks = 0;

void check(bool condition, const char *text, int line)
{
    ++checks;
    if (!condition) {
        ++failures;
        std::cerr << "FAIL " << __FILE__ << ':' << line << ": " << text << '\n';
    }
}

#define CHECK(condition) check((condition), #condition, __LINE__)

void test_version()
{
    moonln_abi_version_t version{};
    version.struct_size = static_cast<std::uint32_t>(sizeof version);

    CHECK(moonln_abi_version(&version) == MOONLN_OK);
    CHECK(version.major == MOONLN_ABI_MAJOR);
    CHECK(version.minor == MOONLN_ABI_MINOR);
    CHECK(version.patch == MOONLN_ABI_PATCH);
}

void test_invalid_arguments()
{
    CHECK(moonln_abi_version(nullptr) == MOONLN_E_INVALID_ARGUMENT);

    moonln_abi_version_t version{};
    version.struct_size = 1;
    CHECK(moonln_abi_version(&version) == MOONLN_E_INVALID_ARGUMENT);
}

void test_status_names()
{
    CHECK(std::strcmp(moonln_status_name(MOONLN_OK), "moonln_ok") == 0);
    CHECK(std::strcmp(moonln_status_name(MOONLN_E_TRAP), "moonln_e_trap") == 0);
    CHECK(std::strcmp(moonln_status_name(static_cast<moonln_status_t>(77)),
                      "moonln_e_unknown") == 0);
    CHECK(moonln_status_name(MOONLN_E_PANIC) != nullptr);
}

} // namespace

int main()
{
    test_version();
    test_invalid_arguments();
    test_status_names();

    std::cout << "abi_call_cpp: " << checks << " checks, " << failures
              << " failure(s)\n";
    return failures == 0 ? 0 : 1;
}
