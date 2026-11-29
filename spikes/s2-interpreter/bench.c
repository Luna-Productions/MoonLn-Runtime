/*
 * bench.c — native baseline for spike S2.
 *
 * The same three kernels the interpreter runs, written directly in C and
 * compiled with -O2, so the interpreter ratio is against real code.
 *
 * Build and run: see run.sh
 */

#define _POSIX_C_SOURCE 200809L

#include <stdint.h>
#include <stdio.h>
#include <time.h>

#define REPS 5

static volatile int64_t sink;

static double now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1e3 + (double)ts.tv_nsec / 1e6;
}

static double median(double *values, int count)
{
    for (int i = 1; i < count; i++) {
        double key = values[i];
        int j = i - 1;
        while (j >= 0 && values[j] > key) {
            values[j + 1] = values[j];
            j--;
        }
        values[j + 1] = key;
    }
    return values[count / 2];
}

static int64_t kernel_sum(int64_t n)
{
    int64_t acc = 0;
    for (int64_t i = 1; i <= n; i++) {
        acc += i;
    }
    return acc;
}

static int64_t kernel_fib(int64_t n)
{
    int64_t a = 0;
    int64_t b = 1;
    for (int64_t i = 0; i < n; i++) {
        int64_t t = a + b;
        a = b;
        b = t;
    }
    return a;
}

static int64_t g_inner;

static int64_t kernel_nested(int64_t outer, int64_t inner)
{
    int64_t acc = 0;
    for (int64_t i = 0; i < outer; i++) {
        for (int64_t j = 0; j < inner; j++) {
            acc += i + j;
        }
    }
    return acc;
}

static void report(const char *name, int64_t (*kernel)(int64_t),
                   int64_t argument, int64_t expected)
{
    double samples[REPS];
    for (int rep = 0; rep < REPS; rep++) {
        double start = now_ms();
        sink = kernel(argument);
        samples[rep] = now_ms() - start;
    }
    if (sink != expected) {
        fprintf(stderr, "FAIL %s: got %lld expected %lld\n", name,
                (long long)sink, (long long)expected);
    }
    double best = samples[0];
    for (int i = 1; i < REPS; i++) {
        if (samples[i] < best) {
            best = samples[i];
        }
    }
    printf("S2C %s median_ms=%.3f min_ms=%.3f\n", name, median(samples, REPS),
           best);
}

static int64_t kernel_nested_one(int64_t outer)
{
    return kernel_nested(outer, g_inner);
}

static int64_t nested_expected(int64_t outer, int64_t inner)
{
    int64_t total = 0;
    for (int64_t i = 0; i < outer; i++) {
        for (int64_t j = 0; j < inner; j++) {
            total += i + j;
        }
    }
    return total;
}

int main(void)
{
    const int64_t sum_n = 20000000;
    const int64_t fib_n = 3000000;
    const int64_t outer = 3000;
    const int64_t inner = 3000;

    report("sum", kernel_sum, sum_n, sum_n * (sum_n + 1) / 2);
    report("fib", kernel_fib, fib_n, kernel_fib(fib_n));
    g_inner = inner;
    report("nested", kernel_nested_one, outer, nested_expected(outer, inner));
    return 0;
}
