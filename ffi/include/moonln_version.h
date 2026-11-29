/*
 * moonln_version.h — MoonLn ABI version constants.
 *
 * The ABI version is independent of the runtime's product version: it changes
 * only when the Tier-1 contract changes (see docs/01-architecture/
 * architecture-specification.md §11 and ADR-0004).
 *
 * Status: proposal for review. No implementation exists yet.
 */

#ifndef MOONLN_VERSION_H
#define MOONLN_VERSION_H

/*
 * Major: incompatible change. A host built for a different major version must
 *        refuse to load the runtime.
 * Minor: additive change. Older hosts keep working against newer runtimes.
 * Patch: documentation or bug fixes with no layout or behavioural change.
 */
#define MOONLN_ABI_MAJOR 0
#define MOONLN_ABI_MINOR 1
#define MOONLN_ABI_PATCH 0

#define MOONLN_ABI_VERSION_STRING "0.1.0"

#endif /* MOONLN_VERSION_H */
