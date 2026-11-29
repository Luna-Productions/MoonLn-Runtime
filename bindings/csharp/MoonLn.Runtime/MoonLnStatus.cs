using System;

namespace MoonLn
{
    /// <summary>
    /// Status codes returned by every MoonLn ABI entry point.
    /// </summary>
    /// <remarks>
    /// The numeric values are the ABI contract: they are append-only and are
    /// never renumbered or reused (ADR-0004 A11). They are checked against
    /// <c>ffi/include/moonln.h</c> by the test project, so a divergence between
    /// this enum and the header fails the build rather than surfacing at run
    /// time in a consumer.
    /// </remarks>
    public enum MoonLnStatus
    {
        /// <summary>The operation succeeded.</summary>
        Ok = 0,

        /// <summary>The caller passed an invalid argument; the runtime is unchanged.</summary>
        InvalidArgument = 1,

        /// <summary>The host and the runtime disagree on the ABI major version.</summary>
        AbiMismatch = 2,

        /// <summary>An allocation failed.</summary>
        OutOfMemory = 3,

        /// <summary>A module failed verification and was not executed.</summary>
        Verify = 4,

        /// <summary>A required dependency could not be resolved.</summary>
        MissingDependency = 5,

        /// <summary>A capability the module requested was denied by the host.</summary>
        CapabilityDenied = 6,

        /// <summary>The module requested a capability the runtime does not know.</summary>
        UnknownCapability = 7,

        /// <summary>
        /// Execution trapped: divide by zero, overflow, bad stack. The context stays
        /// usable; only <see cref="Panic"/> poisons it.
        /// </summary>
        Trap = 8,

        /// <summary>A resource budget was exceeded.</summary>
        BudgetExceeded = 9,

        /// <summary>The operation was cancelled by the host.</summary>
        Cancelled = 10,

        /// <summary>The implementation panicked; the call was contained.</summary>
        Panic = 11,

        /// <summary>A handle was used after the object it referred to was destroyed.</summary>
        StaleHandle = 12,
    }

    /// <summary>Helpers for <see cref="MoonLnStatus"/>.</summary>
    public static class MoonLnStatusExtensions
    {
        /// <summary>Returns <c>true</c> only for <see cref="MoonLnStatus.Ok"/>.</summary>
        /// <param name="status">The status to test.</param>
        public static bool IsSuccess(this MoonLnStatus status) => status == MoonLnStatus.Ok;

        /// <summary>
        /// Asks the runtime who is expected to fix this failure.
        /// </summary>
        /// <param name="status">The status to classify.</param>
        /// <returns>The class the runtime reports for the code.</returns>
        /// <remarks>
        /// Classification is runtime semantics, documented in
        /// docs/02-interop/error-model.md. The binding does not re-derive it: it asks
        /// <c>moonln_status_class</c>, so a code added to the runtime is classified
        /// correctly here without a change in C#.
        /// </remarks>
        public static MoonLnStatusClass ClassOf(this MoonLnStatus status) =>
            (MoonLnStatusClass)NativeMethods.StatusClass((int)status);

        internal static MoonLnStatus FromCode(int code)
        {
            // Unknown codes are a protocol error between a newer runtime and an
            // older binding; report them as a mismatch instead of inventing a name.
            if (code < 0 || code > (int)MoonLnStatus.StaleHandle)
            {
                throw new MoonLnStatusException(
                    (MoonLnStatus)code,
                    "moonln_e_unknown",
                    $"The runtime returned status code {code}, which this binding does not know. " +
                    "The binding is older than the runtime.");
            }

            return (MoonLnStatus)code;
        }
    }
}
