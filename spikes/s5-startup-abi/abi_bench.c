/*
 * abi_bench.c — cost of crossing the MoonLn C ABI.
 *
 * Three measurements:
 *   1. a statically linked call to moonln_abi_version;
 *   2. a statically linked call to moonln_status_name;
 *   3. the same calls through dlopen/dlsym, which is how a plugin host loads
 *      the runtime;
 *   4. the cost of one dlopen+dlclose cycle.
 *
 * Every loop is `volatile`-guarded so the compiler cannot delete it.
 */

#define _POSIX_C_SOURCE 200809L

#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

#include "moonln.h"

#define CALLS 20000000
#define DLOPEN_CYCLES 200

static volatile int64_t sink;

static double now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1e3 + (double)ts.tv_nsec / 1e6;
}

int main(int argc, char **argv)
{
    moonln_abi_version_t version;
    double start, elapsed;
    long i;

    if (argc < 2) {
        fprintf(stderr, "usage: %s <path-to-libmoonln_abi.so>\n", argv[0]);
        return 2;
    }

    version.struct_size = (uint32_t)sizeof version;

    /* 1. direct call, version negotiation */
    start = now_ms();
    for (i = 0; i < CALLS; i++) {
        sink = moonln_abi_version(&version);
    }
    elapsed = now_ms() - start;
    printf("S5 direct abi_version calls=%d ns_per_call=%.2f\n", CALLS,
           elapsed * 1e6 / CALLS);

    /* 2. direct call, status naming */
    start = now_ms();
    for (i = 0; i < CALLS; i++) {
        sink = (int64_t)(uintptr_t)moonln_status_name((moonln_status_t)(i & 12));
    }
    elapsed = now_ms() - start;
    printf("S5 direct status_name calls=%d ns_per_call=%.2f\n", CALLS,
           elapsed * 1e6 / CALLS);

    /* 3. through the dynamic loader */
    void *handle = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (handle == NULL) {
        fprintf(stderr, "dlopen failed: %s\n", dlerror());
        return 1;
    }
    moonln_status_t (*abi_version)(moonln_abi_version_t *) =
        (moonln_status_t (*)(moonln_abi_version_t *))dlsym(handle,
                                                           "moonln_abi_version");
    const char *(*status_name)(moonln_status_t) =
        (const char *(*)(moonln_status_t))dlsym(handle, "moonln_status_name");
    if (abi_version == NULL || status_name == NULL) {
        fprintf(stderr, "dlsym failed: %s\n", dlerror());
        return 1;
    }

    start = now_ms();
    for (i = 0; i < CALLS; i++) {
        sink = abi_version(&version);
    }
    elapsed = now_ms() - start;
    printf("S5 dlsym abi_version calls=%d ns_per_call=%.2f\n", CALLS,
           elapsed * 1e6 / CALLS);

    start = now_ms();
    for (i = 0; i < CALLS; i++) {
        sink = (int64_t)(uintptr_t)status_name((moonln_status_t)(i & 12));
    }
    elapsed = now_ms() - start;
    printf("S5 dlsym status_name calls=%d ns_per_call=%.2f\n", CALLS,
           elapsed * 1e6 / CALLS);
    dlclose(handle);

    /* 4. load/unload cost */
    start = now_ms();
    for (i = 0; i < DLOPEN_CYCLES; i++) {
        void *cycle = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
        if (cycle == NULL) {
            fprintf(stderr, "dlopen failed: %s\n", dlerror());
            return 1;
        }
        dlclose(cycle);
    }
    elapsed = now_ms() - start;
    printf("S5 dlopen_cycle cycles=%d us_per_cycle=%.1f\n", DLOPEN_CYCLES,
           elapsed * 1e3 / DLOPEN_CYCLES);

    return sink == 42 ? 1 : 0;
}
