/*
 * abi_call.c — conformance test for the implemented Tier-1 surface.
 *
 * Unlike abi_smoke.c, which only compiles the header, this program links against
 * the built library and calls it. It is the proof that the ABI toolchain works
 * end to end: Rust builds a C-callable library, C calls it, and the values that
 * cross the boundary are the ones the contract promises. It also builds MoIR v0
 * images by hand and runs them, so the first executable slice is exercised from
 * outside Rust.
 *
 * Build and run:
 *   cargo build -p moonln-abi --release
 *   cc -std=c11 -Wall -Wextra -Wpedantic -Werror -I ffi/include \
 *      ffi/tests/abi_call.c target/release/libmoonln_abi.a -lpthread -ldl -lm \
 *      -o /tmp/abi_call && /tmp/abi_call
 */

#include <pthread.h>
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

/* ---------------------------------------------------------------------------
 * Context and module operations
 *
 * The module images below are built by hand, in C, with no compiler and no
 * tooling: that is the point. A host that can emit these bytes can run code, and
 * the format is small enough to read in the source (docs/02-interop/moir-v0.md).
 * ------------------------------------------------------------------------- */

enum {
    OP_CONST = 0x01,
    OP_ADD = 0x02,
    OP_SUB = 0x03,
    OP_MUL = 0x04,
    OP_DIV = 0x05,
    OP_DUP = 0x06,
    OP_DROP = 0x07,
    OP_RET = 0x08
};

typedef struct {
    uint8_t bytes[64];
    size_t len;
    uint32_t count;
} module_builder;

static void put_u32(uint8_t *out, uint32_t value)
{
    out[0] = (uint8_t)(value & 0xFFu);
    out[1] = (uint8_t)((value >> 8) & 0xFFu);
    out[2] = (uint8_t)((value >> 16) & 0xFFu);
    out[3] = (uint8_t)((value >> 24) & 0xFFu);
}

static void builder_init(module_builder *builder)
{
    memset(builder, 0, sizeof *builder);
    builder->bytes[0] = 'M';
    builder->bytes[1] = 'L';
    builder->bytes[2] = 'I';
    builder->bytes[3] = 'R';
    /* version 0, flags 0 */
    builder->len = 12;
}

static void builder_op(module_builder *builder, uint8_t opcode)
{
    builder->bytes[builder->len++] = opcode;
    builder->count++;
}

static void builder_const(module_builder *builder, int64_t value)
{
    uint64_t bits = (uint64_t)value;
    int shift;

    builder->bytes[builder->len++] = OP_CONST;
    for (shift = 0; shift < 64; shift += 8) {
        builder->bytes[builder->len++] = (uint8_t)((bits >> shift) & 0xFFu);
    }
    builder->count++;
}

static void builder_finish(module_builder *builder)
{
    put_u32(&builder->bytes[8], builder->count);
}

static moonln_context_t *new_context(void)
{
    moonln_context_t *context = NULL;
    CHECK(moonln_context_create(&context) == MOONLN_OK);
    CHECK(context != NULL);
    return context;
}

static void test_status_classes(void)
{
    CHECK(moonln_status_class(MOONLN_OK) == MOONLN_CLASS_NONE);
    CHECK(moonln_status_class(MOONLN_E_INVALID_ARGUMENT) == MOONLN_CLASS_HOST);
    CHECK(moonln_status_class(MOONLN_E_STALE_HANDLE) == MOONLN_CLASS_HOST);
    CHECK(moonln_status_class(MOONLN_E_VERIFY) == MOONLN_CLASS_GUEST);
    CHECK(moonln_status_class(MOONLN_E_TRAP) == MOONLN_CLASS_GUEST);
    CHECK(moonln_status_class(MOONLN_E_BUDGET_EXCEEDED) == MOONLN_CLASS_ENVIRONMENT);
    CHECK(moonln_status_class(MOONLN_E_PANIC) == MOONLN_CLASS_RUNTIME);
    /* A code this build does not know is not a reason to trust the Context. */
    CHECK(moonln_status_class((moonln_status_t)999) == MOONLN_CLASS_RUNTIME);
}

static void test_slice_runs_a_module(void)
{
    module_builder builder;
    moonln_context_t *context;
    moonln_handle_t module;
    int64_t value = -1;

    builder_init(&builder);
    builder_const(&builder, 2);
    builder_const(&builder, 3);
    builder_op(&builder, OP_ADD);
    builder_const(&builder, 4);
    builder_op(&builder, OP_MUL);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);

    context = new_context();
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_run(context, module, &value) == MOONLN_OK);
    CHECK(value == 20);
    CHECK(moonln_module_unload(context, module) == MOONLN_OK);
    CHECK(moonln_context_destroy(context) == MOONLN_OK);
}

static void test_slice_rejects_an_invalid_module(void)
{
    module_builder builder;
    moonln_context_t *context;
    moonln_handle_t module;
    moonln_diagnostic_t diagnostic;

    /* Decodes, but ends without `ret`: the verifier must refuse it. */
    builder_init(&builder);
    builder_const(&builder, 1);
    builder_const(&builder, 2);
    builder_op(&builder, OP_ADD);
    builder_finish(&builder);

    context = new_context();
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_E_VERIFY);

    memset(&diagnostic, 0, sizeof diagnostic);
    diagnostic.struct_size = (uint32_t)sizeof diagnostic;
    CHECK(moonln_context_diagnostic(context, &diagnostic) == MOONLN_OK);
    CHECK(diagnostic.code == MOONLN_E_VERIFY);
    CHECK(diagnostic.failure_class == MOONLN_CLASS_GUEST);
    CHECK(diagnostic.message_len > 0);
    CHECK(diagnostic.ir_offset > 0);

    /* A rejected module left no trace: the Context is still usable. */
    builder_init(&builder);
    builder_const(&builder, 7);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_context_destroy(context) == MOONLN_OK);
}

static void test_slice_trap_leaves_the_context_usable(void)
{
    module_builder builder;
    moonln_context_t *context;
    moonln_handle_t bad;
    moonln_handle_t good;
    int64_t value = -1;

    context = new_context();

    builder_init(&builder);
    builder_const(&builder, 1);
    builder_const(&builder, 0);
    builder_op(&builder, OP_DIV);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &bad) ==
          MOONLN_OK);

    builder_init(&builder);
    builder_const(&builder, 2);
    builder_const(&builder, 2);
    builder_op(&builder, OP_ADD);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &good) ==
          MOONLN_OK);

    CHECK(moonln_module_run(context, bad, &value) == MOONLN_E_TRAP);
    CHECK(value == -1); /* a failed run writes nothing */

    CHECK(moonln_module_run(context, good, &value) == MOONLN_OK);
    CHECK(value == 4);
    CHECK(moonln_context_destroy(context) == MOONLN_OK);
}

static void test_slice_arithmetic_edges_trap(void)
{
    module_builder builder;
    moonln_context_t *context;
    moonln_handle_t module;
    moonln_handle_t good;
    int64_t value = -1;

    context = new_context();

    /* The header promises a trap, not a wrapped result, and an external
     * implementer needs that promise to hold through the boundary: the Rust
     * suite covers every operator, this covers the edges a C host can reach. */
    builder_init(&builder);
    builder_const(&builder, INT64_MAX);
    builder_const(&builder, 1);
    builder_op(&builder, OP_ADD);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_run(context, module, &value) == MOONLN_E_TRAP);
    CHECK(value == -1);
    CHECK(moonln_module_unload(context, module) == MOONLN_OK);

    builder_init(&builder);
    builder_const(&builder, INT64_MIN);
    builder_const(&builder, 1);
    builder_op(&builder, OP_SUB);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_run(context, module, &value) == MOONLN_E_TRAP);
    CHECK(value == -1);
    CHECK(moonln_module_unload(context, module) == MOONLN_OK);

    builder_init(&builder);
    builder_const(&builder, INT64_MAX);
    builder_const(&builder, 2);
    builder_op(&builder, OP_MUL);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_run(context, module, &value) == MOONLN_E_TRAP);
    CHECK(value == -1);
    CHECK(moonln_module_unload(context, module) == MOONLN_OK);

    builder_init(&builder);
    builder_const(&builder, INT64_MIN);
    builder_const(&builder, -1);
    builder_op(&builder, OP_DIV);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_run(context, module, &value) == MOONLN_E_TRAP);
    CHECK(value == -1);
    CHECK(moonln_module_unload(context, module) == MOONLN_OK);

    /* Four traps in a row must not poison the Context: only a panic does. */
    builder_init(&builder);
    builder_const(&builder, 7);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &good) ==
          MOONLN_OK);
    CHECK(moonln_module_run(context, good, &value) == MOONLN_OK);
    CHECK(value == 7);
    CHECK(moonln_context_destroy(context) == MOONLN_OK);
}

static void test_slice_stale_handle(void)
{
    module_builder builder;
    moonln_context_t *context;
    moonln_handle_t module;
    int64_t value = 0;

    builder_init(&builder);
    builder_const(&builder, 1);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);

    context = new_context();
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_unload(context, module) == MOONLN_OK);
    CHECK(moonln_module_run(context, module, &value) == MOONLN_E_STALE_HANDLE);
    CHECK(moonln_module_unload(context, module) == MOONLN_E_STALE_HANDLE);
    CHECK(moonln_context_destroy(context) == MOONLN_OK);
}

static void test_slice_rejects_null_arguments(void)
{
    moonln_context_t *context;
    moonln_handle_t module;
    moonln_diagnostic_t diagnostic;
    int64_t value = 0;
    const uint8_t *no_bytes = NULL;

    CHECK(moonln_context_create(NULL) == MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_context_destroy(NULL) == MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_module_load(NULL, NULL, 0, NULL) == MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_module_unload(NULL, module) == MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_module_run(NULL, module, &value) == MOONLN_E_INVALID_ARGUMENT);

    context = new_context();
    CHECK(moonln_module_load(context, no_bytes, 4, &module) ==
          MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_module_load(context, no_bytes, 0, NULL) ==
          MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_module_run(context, module, NULL) == MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_context_diagnostic(context, NULL) == MOONLN_E_INVALID_ARGUMENT);

    memset(&diagnostic, 0, sizeof diagnostic);
    diagnostic.struct_size = 8;
    CHECK(moonln_context_diagnostic(context, &diagnostic) ==
          MOONLN_E_INVALID_ARGUMENT);
    CHECK(moonln_context_destroy(context) == MOONLN_OK);
}

/*
 * The mistakes a host can make that the runtime must survive: an impossible
 * length, a failed load, a handle used after unload, and a handle carried between
 * contexts. None of them may crash, corrupt the Context or write a caller's
 * output on failure.
 */
static void test_slice_host_mistakes(void)
{
    module_builder builder;
    moonln_context_t *first;
    moonln_context_t *second;
    moonln_handle_t module;
    moonln_handle_t other;
    moonln_handle_t untouched;
    moonln_diagnostic_t diagnostic;
    int64_t value = -1;

    builder_init(&builder);
    builder_const(&builder, 1);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);

    first = new_context();
    second = new_context();

    /* An impossible length is a quota failure, decided before the bytes are read.
     * The handle must not be written: a host that ignores the status would
     * otherwise run whatever was in its uninitialised variable. */
    untouched.index = 0xDEADBEEFu;
    untouched.generation = 0xDEADBEEFu;
    module = untouched;
    CHECK(moonln_module_load(first, builder.bytes, SIZE_MAX, &module) ==
          MOONLN_E_BUDGET_EXCEEDED);
    CHECK(module.index == untouched.index);
    CHECK(module.generation == untouched.generation);
    CHECK(moonln_module_load(first, builder.bytes,
                             (size_t)1048576 + 1, &module) ==
          MOONLN_E_BUDGET_EXCEEDED);
    CHECK(module.index == untouched.index);

    /* A rejected image writes nothing either. */
    builder_init(&builder);
    builder_const(&builder, 1);
    builder_const(&builder, 2);
    builder_op(&builder, OP_ADD);
    builder_finish(&builder);
    module = untouched;
    CHECK(moonln_module_load(first, builder.bytes, builder.len, &module) ==
          MOONLN_E_VERIFY);
    CHECK(module.index == untouched.index);
    CHECK(module.generation == untouched.generation);

    /* Two loads of the same image are two modules; unloading one leaves the other. */
    builder_init(&builder);
    builder_const(&builder, 6);
    builder_const(&builder, 7);
    builder_op(&builder, OP_MUL);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(first, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_load(first, builder.bytes, builder.len, &other) ==
          MOONLN_OK);
    CHECK(!(module.index == other.index &&
            module.generation == other.generation));
    CHECK(moonln_module_unload(first, module) == MOONLN_OK);
    CHECK(moonln_module_run(first, module, &value) == MOONLN_E_STALE_HANDLE);
    value = -1;
    CHECK(moonln_module_run(first, other, &value) == MOONLN_OK);
    CHECK(value == 42);
    /* Running twice is allowed and gives the same answer: a module holds no state. */
    CHECK(moonln_module_run(first, other, &value) == MOONLN_OK);
    CHECK(value == 42);

    /* A handle is scoped to its Context: {index, generation} carries no context
     * tag, so a handle from one Context can name a *different* module in another.
     * Every Context issues {0, 1} for its first module and {1, 1} for its second,
     * so `other` - which is {1, 1} in `first` - names whatever is second in
     * `second`. The runtime cannot detect this; it is a host error. Recorded here
     * so the behaviour is documented by a test rather than discovered later. */
    CHECK(moonln_module_load(second, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    builder_init(&builder);
    builder_const(&builder, 5);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);
    CHECK(moonln_module_load(second, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    value = -1;
    CHECK(moonln_module_run(second, other, &value) == MOONLN_OK);
    CHECK(value == 5);

    /* A struct larger than this build knows is accepted: the host may be newer. */
    memset(&diagnostic, 0, sizeof diagnostic);
    diagnostic.struct_size = UINT32_MAX;
    CHECK(moonln_context_diagnostic(first, &diagnostic) == MOONLN_OK);

    /*
     * ...and the bytes past this build's struct are left alone. That is what makes
     * struct_size a negotiation rather than a claim the runtime may overshoot: a
     * newer host that appends fields must be able to trust that this build did not
     * write them.
     */
    {
        struct padded_diagnostic {
            moonln_diagnostic_t diagnostic;
            unsigned char sentinel[64];
        } padded;
        size_t i;
        int untouched = 1;

        memset(&padded, 0xAB, sizeof padded);
        padded.diagnostic.struct_size = (uint32_t)sizeof padded;
        CHECK(moonln_context_diagnostic(first, &padded.diagnostic) == MOONLN_OK);
        for (i = 0; i < sizeof padded.sentinel; i++) {
            if (padded.sentinel[i] != 0xAB) {
                untouched = 0;
            }
        }
        CHECK(untouched);
    }

    CHECK(moonln_context_destroy(first) == MOONLN_OK);
    CHECK(moonln_context_destroy(second) == MOONLN_OK);
}

/* --------------------------------------------------------------- threads --- */

/*
 * The ABI documents a Context as usable from any thread but not concurrently. The
 * two halves are different claims: "any thread" is checked here by handing a live
 * Context to a worker, and "not concurrently" is a rule the host must keep (the
 * runtime cannot police it without a lock it deliberately does not have).
 */
struct worker_job {
    moonln_context_t *context;
    moonln_handle_t module;
    int64_t value;
    moonln_status_t run_status;
    moonln_status_t unload_status;
};

static void *run_on_worker(void *argument)
{
    struct worker_job *job = argument;

    job->run_status = moonln_module_run(job->context, job->module, &job->value);
    job->unload_status = moonln_module_unload(job->context, job->module);
    return NULL;
}

static void test_context_migrates_between_threads(void)
{
    module_builder builder;
    moonln_context_t *context;
    moonln_handle_t module;
    struct worker_job job;
    pthread_t thread;

    builder_init(&builder);
    builder_const(&builder, 6);
    builder_const(&builder, 7);
    builder_op(&builder, OP_MUL);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);

    context = new_context();
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);

    memset(&job, 0, sizeof job);
    job.context = context;
    job.module = module;
    job.value = -1;
    CHECK(pthread_create(&thread, NULL, run_on_worker, &job) == 0);
    CHECK(pthread_join(thread, NULL) == 0);

    CHECK(job.run_status == MOONLN_OK);
    CHECK(job.value == 42);
    CHECK(job.unload_status == MOONLN_OK);

    /* The Context itself is still owned by this thread and still works. */
    CHECK(moonln_module_load(context, builder.bytes, builder.len, &module) ==
          MOONLN_OK);
    CHECK(moonln_module_run(context, module, &job.value) == MOONLN_OK);
    CHECK(job.value == 42);
    CHECK(moonln_context_destroy(context) == MOONLN_OK);
}

struct parallel_job {
    int worker;
    int failures;
};

static void *run_in_parallel(void *argument)
{
    struct parallel_job *job = argument;
    module_builder builder;
    moonln_context_t *context;
    moonln_handle_t module;
    int64_t value = -1;
    int round;

    builder_init(&builder);
    builder_const(&builder, job->worker + 1);
    builder_const(&builder, 3);
    builder_op(&builder, OP_MUL);
    builder_op(&builder, OP_RET);
    builder_finish(&builder);

    for (round = 0; round < 200; round++) {
        context = NULL;
        if (moonln_context_create(&context) != MOONLN_OK) {
            job->failures++;
            continue;
        }
        if (moonln_module_load(context, builder.bytes, builder.len, &module) !=
            MOONLN_OK) {
            job->failures++;
        } else if (moonln_module_run(context, module, &value) != MOONLN_OK ||
                   value != (int64_t)(job->worker + 1) * 3) {
            job->failures++;
        } else if (moonln_module_unload(context, module) != MOONLN_OK) {
            job->failures++;
        }
        if (moonln_context_destroy(context) != MOONLN_OK) {
            job->failures++;
        }
    }
    return NULL;
}

static void test_independent_contexts_run_in_parallel(void)
{
    enum { k_workers = 4 };
    struct parallel_job jobs[k_workers];
    pthread_t threads[k_workers];
    int worker;

    memset(jobs, 0, sizeof jobs);
    for (worker = 0; worker < k_workers; worker++) {
        jobs[worker].worker = worker;
        CHECK(pthread_create(&threads[worker], NULL, run_in_parallel,
                             &jobs[worker]) == 0);
    }
    for (worker = 0; worker < k_workers; worker++) {
        CHECK(pthread_join(threads[worker], NULL) == 0);
        CHECK(jobs[worker].failures == 0);
    }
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
    test_status_classes();
    test_slice_runs_a_module();
    test_slice_rejects_an_invalid_module();
    test_slice_trap_leaves_the_context_usable();
    test_slice_arithmetic_edges_trap();
    test_slice_stale_handle();
    test_slice_rejects_null_arguments();
    test_slice_host_mistakes();
    test_context_migrates_between_threads();
    test_independent_contexts_run_in_parallel();

    printf("abi_call: %d checks, %d failure(s)\n", checks, failures);
    return failures == 0 ? 0 : 1;
}
