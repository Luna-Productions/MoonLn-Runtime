/*
 * moonln.h — MoonLn Tier-1 C ABI.
 *
 * STATUS: design proposal under review, with a partial implementation. The two
 * operations below (moonln_abi_version, moonln_status_name) are implemented in
 * crates/moonln-abi and exercised by ffi/tests/abi_call.c, which links against
 * the built library. Context, module, value and capability operations are not
 * declared yet: they belong to Phase 2 and depend on O-03 and O-04.
 *
 * The header is compile-tested on every push (ffi/tests/abi_smoke.c) and its
 * symbol set is compared with the library's exports (tools/archcheck).
 *
 * Governing documents:
 *   docs/03-decisions/ADR-0004-c-abi-boundary.md   (the boundary rules)
 *   docs/02-interop/error-model.md                 (codes, traps, diagnostics)
 *   docs/02-interop/interoperability-design.md     (handles, marshalling)
 *
 * Rules this header obeys:
 *   - every symbol is prefixed moonln_ and declared extern "C";
 *   - every type is POD with fixed layout on tier-1 targets;
 *   - no Rust type, no allocation, no exception and no global state crosses;
 *   - fallible operations return moonln_status_t, outputs go through pointers;
 *   - every struct passed by pointer begins with a caller-set struct_size;
 *   - ownership is carried by the verb: create/destroy, borrow/release.
 *
 * Requires C11 or C++11.
 *
 * Thread-safety classes used below:
 *   context-affine  may be called from any thread, but not concurrently with
 *                   another call on the same Context;
 *   runtime-affine  serialised per Runtime handle;
 *   thread-safe     safe to call concurrently from any thread.
 */

#ifndef MOONLN_H
#define MOONLN_H

#include <stddef.h>
#include <stdint.h>

#include "moonln_version.h"

#if defined(__cplusplus)
#  define MOONLN_STATIC_ASSERT(condition, message) static_assert(condition, message)
#elif defined(__STDC_VERSION__) && (__STDC_VERSION__ >= 201112L)
#  define MOONLN_STATIC_ASSERT(condition, message) _Static_assert(condition, message)
#else
#  error "MoonLn headers require C11 or C++11"
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* ---------------------------------------------------------------------------
 * Status codes
 *
 * Codes are append-only: a released value is never reused or renumbered
 * (ADR-0004 A11). Codes 0-12 are fixed by ADR-0004 §3.1.
 * ------------------------------------------------------------------------- */

typedef int32_t moonln_status_t;

enum {
  MOONLN_OK = 0,
  MOONLN_E_INVALID_ARGUMENT = 1,
  MOONLN_E_ABI_MISMATCH = 2,
  MOONLN_E_OUT_OF_MEMORY = 3,
  MOONLN_E_VERIFY = 4,
  MOONLN_E_MISSING_DEP = 5,
  MOONLN_E_CAPABILITY_DENIED = 6,
  MOONLN_E_UNKNOWN_CAPABILITY = 7,
  MOONLN_E_TRAP = 8,
  MOONLN_E_BUDGET_EXCEEDED = 9,
  MOONLN_E_CANCELLED = 10,
  MOONLN_E_PANIC = 11,
  MOONLN_E_STALE_HANDLE = 12
};

/*
 * Failure class: tells the host who is expected to fix the failure, which
 * decides whether retrying is meaningful. See docs/02-interop/error-model.md §2.
 */
enum {
  MOONLN_CLASS_NONE = 0,
  MOONLN_CLASS_HOST = 1,        /* caller misuse: a bug in the embedding host */
  MOONLN_CLASS_GUEST = 2,       /* the guest program faulted: deterministic */
  MOONLN_CLASS_ENVIRONMENT = 3, /* quota, policy, cancellation or OS condition */
  MOONLN_CLASS_RUNTIME = 4      /* runtime defect, contained at the boundary */
};

/* ---------------------------------------------------------------------------
 * Opaque runtime objects
 *
 * Never dereferenced by a host, never allocated by a host. Lifetime is owned by
 * the runtime; the matching destroy function is the only way to release one.
 * ------------------------------------------------------------------------- */

typedef struct moonln_runtime moonln_runtime_t;
typedef struct moonln_context moonln_context_t;
typedef struct moonln_module moonln_module_t;

/* ---------------------------------------------------------------------------
 * Value types
 * ------------------------------------------------------------------------- */

/*
 * A generation-checked reference to a runtime object. 8 bytes, passed by value.
 * Resolved through the Context's handle table; a stale generation yields
 * MOONLN_E_STALE_HANDLE instead of a use-after-free.
 */
typedef struct moonln_handle {
  uint32_t index;
  uint32_t generation;
} moonln_handle_t;

/*
 * A borrowed UTF-8 string. The bytes are not owned by the receiver and stay
 * valid only for the duration of the call that received them, unless the
 * function documents otherwise.
 */
typedef struct moonln_str {
  const uint8_t *ptr;
  size_t len;
} moonln_str_t;

/* ---------------------------------------------------------------------------
 * Version negotiation
 * ------------------------------------------------------------------------- */

/*
 * Filled by moonln_abi_version(). The caller must set struct_size to
 * sizeof(moonln_abi_version_t) before the call; a newer runtime uses it to
 * detect an older host and truncate instead of overrunning.
 */
typedef struct moonln_abi_version {
  uint32_t struct_size;
  uint32_t major;
  uint32_t minor;
  uint32_t patch;
} moonln_abi_version_t;

/* ---------------------------------------------------------------------------
 * Diagnostics
 * ------------------------------------------------------------------------- */

#define MOONLN_DIAGNOSTIC_MESSAGE_CAP 512u

/*
 * The reason the last operation on a Context failed. Copied into caller
 * storage, so it has no lifetime of its own: a host may keep it indefinitely.
 *
 * message is UTF-8, not NUL-terminated; use message_len. When a message is
 * longer than the capacity it is truncated at a UTF-8 boundary and
 * message_len equals the capacity.
 */
typedef struct moonln_diagnostic {
  uint32_t struct_size;
  moonln_status_t code;
  uint32_t failure_class; /* MOONLN_CLASS_* */
  uint32_t line;          /* 0 when unknown */
  uint32_t column;        /* 0 when unknown */
  uint32_t message_len;
  uint64_t ir_offset;     /* byte offset in the module's IR; 0 when unknown */
  char message[MOONLN_DIAGNOSTIC_MESSAGE_CAP];
} moonln_diagnostic_t;

/* ---------------------------------------------------------------------------
 * Operations
 *
 * This revision declares the version-negotiation surface and the status-name
 * helper only. Context, module, value and capability operations are declared in
 * Phase 2, once the value representation (O-03) and GC (O-04) are settled.
 * ------------------------------------------------------------------------- */

/*
 * Writes the ABI version implemented by the loaded runtime.
 *
 * Thread safety: thread-safe.
 * Errors: MOONLN_E_INVALID_ARGUMENT when out is NULL or struct_size is smaller
 *         than sizeof(moonln_abi_version_t). A larger struct_size is accepted and
 *         the trailing bytes are left untouched, so a host built against a newer
 *         minor version keeps working; a rejected call writes nothing.
 *
 * This function cannot detect a major-version mismatch, because the host never
 * transmits its own version: the host compares the returned major with the
 * MOONLN_ABI_MAJOR it was compiled against and stops on a difference.
 * MOONLN_E_ABI_MISMATCH is returned by operations that take a negotiated
 * version, which are declared in Phase 2.
 */
moonln_status_t moonln_abi_version(moonln_abi_version_t *out);

/*
 * Returns a static, NUL-terminated, lower-case identifier for a status code,
 * e.g. "moonln_e_trap". Never returns NULL: unknown codes yield
 * "moonln_e_unknown". The returned string is valid for the lifetime of the
 * process and must not be freed.
 *
 * Thread safety: thread-safe, no Context required.
 */
const char *moonln_status_name(moonln_status_t code);

/* ---------------------------------------------------------------------------
 * Layout guarantees, asserted at compile time on every build
 * ------------------------------------------------------------------------- */

MOONLN_STATIC_ASSERT(sizeof(moonln_status_t) == 4,
                     "moonln_status_t must be a 32-bit code");
MOONLN_STATIC_ASSERT(sizeof(moonln_handle_t) == 8,
                     "moonln_handle_t must be 8 bytes");
MOONLN_STATIC_ASSERT(offsetof(moonln_handle_t, index) == 0,
                     "handle layout is part of the ABI");
MOONLN_STATIC_ASSERT(sizeof(moonln_str_t) == sizeof(void *) + sizeof(size_t),
                     "moonln_str_t is a pointer plus a length");
MOONLN_STATIC_ASSERT(offsetof(moonln_str_t, len) == sizeof(void *),
                     "moonln_str_t is a pointer plus a length");
MOONLN_STATIC_ASSERT(sizeof(moonln_abi_version_t) == 16,
                     "moonln_abi_version_t must not grow");
MOONLN_STATIC_ASSERT(offsetof(moonln_abi_version_t, struct_size) == 0,
                     "struct_size must be the first field");
MOONLN_STATIC_ASSERT(sizeof(moonln_diagnostic_t) == 544,
                     "moonln_diagnostic_t must not grow");
MOONLN_STATIC_ASSERT(offsetof(moonln_diagnostic_t, struct_size) == 0,
                     "struct_size must be the first field");
MOONLN_STATIC_ASSERT(MOONLN_E_STALE_HANDLE == 12,
                     "status codes are append-only");
MOONLN_STATIC_ASSERT(MOONLN_CLASS_RUNTIME == 4,
                     "failure classes are append-only");

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* MOONLN_H */
