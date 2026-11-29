/*
 * abi_smoke.c — compile-time contract test for ffi/include/moonln.h.
 *
 * This file is compiled, never run, and never linked: the header declares
 * symbols that have no implementation yet. Its job is to fail the build when
 * the ABI stops being what ADR-0004 promises — a wrong struct size, a moved
 * field, a renumbered status code, a header that stops compiling as C++.
 *
 * Build (also run in CI, .github/workflows/checks.yml):
 *   cc  -std=c11   -Wall -Wextra -Wpedantic -Werror -fsyntax-only -I ffi/include ffi/tests/abi_smoke.c
 *   c++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -fsyntax-only -I ffi/include ffi/tests/abi_smoke.c
 */

#include <stddef.h>
#include <stdint.h>

#include "moonln.h"

/* Version constants are part of the contract, not of the build. */
MOONLN_STATIC_ASSERT(MOONLN_ABI_MAJOR == 0, "ABI major bump requires a new header");
MOONLN_STATIC_ASSERT(MOONLN_ABI_MINOR >= 1, "ABI minor must not go backwards");

/* Status codes are append-only: adding is fine, renumbering is not. */
MOONLN_STATIC_ASSERT(MOONLN_OK == 0, "MOONLN_OK must stay 0");
MOONLN_STATIC_ASSERT(MOONLN_E_INVALID_ARGUMENT == 1, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_ABI_MISMATCH == 2, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_OUT_OF_MEMORY == 3, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_VERIFY == 4, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_MISSING_DEP == 5, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_CAPABILITY_DENIED == 6, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_UNKNOWN_CAPABILITY == 7, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_TRAP == 8, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_BUDGET_EXCEEDED == 9, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_CANCELLED == 10, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_PANIC == 11, "code renumbered");
MOONLN_STATIC_ASSERT(MOONLN_E_STALE_HANDLE == 12, "code renumbered");

/* Every status is a distinct 32-bit value: no aliasing, no enum narrowing. */
MOONLN_STATIC_ASSERT(sizeof(moonln_status_t) == sizeof(int32_t),
                     "status must be a fixed-width 32-bit type");

/* Handles are index + generation, 8 bytes, passed by value. */
MOONLN_STATIC_ASSERT(sizeof(moonln_handle_t) == 8, "handle must stay 8 bytes");
MOONLN_STATIC_ASSERT(offsetof(moonln_handle_t, index) == 0, "index first");
MOONLN_STATIC_ASSERT(offsetof(moonln_handle_t, generation) == 4, "generation second");

/* Strings are a borrowed pointer plus a length, never NUL-terminated. */
MOONLN_STATIC_ASSERT(offsetof(moonln_str_t, ptr) == 0, "ptr first");
MOONLN_STATIC_ASSERT(offsetof(moonln_str_t, len) == sizeof(void *), "len second");

/* struct_size discipline (ADR-0004 A7): first field, exact total size. */
MOONLN_STATIC_ASSERT(offsetof(moonln_abi_version_t, struct_size) == 0,
                     "struct_size must be first");
MOONLN_STATIC_ASSERT(sizeof(moonln_abi_version_t) == 16, "version struct is 16 bytes");
MOONLN_STATIC_ASSERT(offsetof(moonln_diagnostic_t, struct_size) == 0,
                     "struct_size must be first");
MOONLN_STATIC_ASSERT(sizeof(moonln_diagnostic_t) == 544, "diagnostic is 544 bytes");
MOONLN_STATIC_ASSERT(MOONLN_DIAGNOSTIC_MESSAGE_CAP == 512u, "message capacity is ABI");

/* The diagnostic is self-contained: no pointer, no lifetime, safe to copy. */
MOONLN_STATIC_ASSERT(sizeof(((moonln_diagnostic_t *)0)->message) == MOONLN_DIAGNOSTIC_MESSAGE_CAP,
                     "message is an inline array, not a pointer");

/*
 * Prototype check. Taking the address of each function forces the compiler to
 * verify the declared signature against this expectation, without needing a
 * definition at link time. Non-static so -Wunused-function stays quiet.
 */
void moonln_abi_smoke(void)
{
    moonln_status_t (*const version_fn)(moonln_abi_version_t *) = &moonln_abi_version;
    const char *(*const status_name_fn)(moonln_status_t) = &moonln_status_name;

    moonln_abi_version_t version = {0, 0, 0, 0};
    version.struct_size = (uint32_t)sizeof version;

    (void)version_fn(&version);
    (void)status_name_fn(MOONLN_OK);
    (void)status_name_fn(MOONLN_E_PANIC);
}
