/*
 * abi_call.c — conformance test for the implemented Tier-1 surface.
 *
 * Unlike abi_smoke.c, which only compiles the header, this program links against
 * the built library and calls it. It is the proof that the ABI toolchain works
 * end to end: Rust builds a C-callable library, C calls it, and the values that
 * cross the boundary are the ones the contract promises.
 *
 * Build and run:
 *   cargo build -p moonln-abi --release
 *   cc -std=c11 -Wall -Wextra -Wpedantic -Werror -I ffi/include \
 *      ffi/tests/abi_call.c target/release/libmoonln_abi.a -lpthread -ldl -lm \
 *      -o /tmp/abi_call && /tmp/abi_call
 */

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "moonln.h"

static int failures;
static int checks;

#define CHECK(condition)                                                       \
    do {                                                                       \
        checks++;                                                              \
        if (!(condition)) {                                                    \
            failures++;                                                        \
            fprintf(stderr, "FAIL %s:%d: %s\n", __FILE__, __LINE__,            \
                    #condition);                                               \
        }                                                                      \
    } while (0)

static const struct {
    moonln_status_t code;
    const char *name;
} k_expected_names[] = {
    { MOONLN_OK, "moonln_ok" },
    { MOONLN_E_INVALID_ARGUMENT, "moonln_e_invalid_argument" },
    { MOONLN_E_ABI_MISMATCH, "moonln_e_abi_mismatch" },
    { MOONLN_E_OUT_OF_MEMORY, "moonln_e_out_of_memory" },
    { MOONLN_E_VERIFY, "moonln_e_verify" },
    { MOONLN_E_MISSING_DEP, "moonln_e_missing_dep" },
    { MOONLN_E_CAPABILITY_DENIED, "moonln_e_capability_denied" },
    { MOONLN_E_UNKNOWN_CAPABILITY, "moonln_e_unknown_capability" },
    { MOONLN_E_TRAP, "moonln_e_trap" },
    { MOONLN_E_BUDGET_EXCEEDED, "moonln_e_budget_exceeded" },
    { MOONLN_E_CANCELLED, "moonln_e_cancelled" },
    { MOONLN_E_PANIC, "moonln_e_panic" },
    { MOONLN_E_STALE_HANDLE, "moonln_e_stale_handle" },
};

static void test_version(void)
{
    moonln_abi_version_t version;

    /* Poison the buffer: every field must be written by the callee. */
    memset(&version, 0xA5, sizeof version);
    version.struct_size = (uint32_t)sizeof version;

    CHECK(moonln_abi_version(&version) == MOONLN_OK);
    CHECK(version.major == MOONLN_ABI_MAJOR);
    CHECK(version.minor == MOONLN_ABI_MINOR);
    CHECK(version.patch == MOONLN_ABI_PATCH);
    CHECK(version.struct_size == (uint32_t)sizeof version);
}

static void test_version_rejects_null(void)
{
    CHECK(moonln_abi_version(NULL) == MOONLN_E_INVALID_ARGUMENT);
}

static void test_version_rejects_small_struct(void)
{
    moonln_abi_version_t version;

    memset(&version, 0, sizeof version);
    version.struct_size = 4;
    CHECK(moonln_abi_version(&version) == MOONLN_E_INVALID_ARGUMENT);
    /* A rejected call must have no side effect. */
    CHECK(version.major == 0);
    CHECK(version.minor == 0);
    CHECK(version.patch == 0);
}

static void test_version_accepts_larger_struct(void)
{
    struct {
        moonln_abi_version_t version;
        uint32_t trailing[4];
    } extended;

    memset(&extended, 0x5A, sizeof extended);
    extended.version.struct_size = (uint32_t)sizeof extended;

    CHECK(moonln_abi_version(&extended.version) == MOONLN_OK);
    CHECK(extended.version.major == MOONLN_ABI_MAJOR);
    /* Bytes beyond the known struct belong to the caller and must be untouched. */
    CHECK(extended.trailing[0] == 0x5A5A5A5AU);
    CHECK(extended.trailing[3] == 0x5A5A5A5AU);
}

static void test_status_names(void)
{
    size_t index;

    for (index = 0; index < sizeof k_expected_names / sizeof k_expected_names[0];
         index++) {
        const char *name = moonln_status_name(k_expected_names[index].code);
        CHECK(name != NULL);
        if (name != NULL) {
            CHECK(strcmp(name, k_expected_names[index].name) == 0);
        }
    }
}

static void test_unknown_status_codes(void)
{
    const char *name;

    name = moonln_status_name((moonln_status_t)999);
    CHECK(name != NULL);
    CHECK(name != NULL && strcmp(name, "moonln_e_unknown") == 0);

    name = moonln_status_name((moonln_status_t)-1);
    CHECK(name != NULL);
    CHECK(name != NULL && strcmp(name, "moonln_e_unknown") == 0);
}

static void test_status_names_are_stable(void)
{
    /* The contract says the pointer is valid for the life of the process, so two
     * calls must return the same address, not two equal copies. */
    CHECK(moonln_status_name(MOONLN_E_TRAP) == moonln_status_name(MOONLN_E_TRAP));
    CHECK(moonln_status_name(MOONLN_OK) != moonln_status_name(MOONLN_E_TRAP));
}

int main(void)
{
    test_version();
    test_version_rejects_null();
    test_version_rejects_small_struct();
    test_version_accepts_larger_struct();
    test_status_names();
    test_unknown_status_codes();
    test_status_names_are_stable();

    printf("abi_call: %d checks, %d failure(s)\n", checks, failures);
    return failures == 0 ? 0 : 1;
}
