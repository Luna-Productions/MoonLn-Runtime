namespace MoonLn
{
    /// <summary>
    /// Who is expected to fix a failure, which decides whether retrying is
    /// meaningful.
    /// </summary>
    /// <remarks>
    /// The values are the ABI contract and are append-only, exactly like
    /// <see cref="MoonLnStatus"/>. The runtime is the authority: a host branches on
    /// the class returned by <c>moonln_status_class</c> instead of carrying the
    /// mapping itself, and the test project checks every value against the
    /// runtime's own answer.
    /// </remarks>
    public enum MoonLnStatusClass
    {
        /// <summary>No failure.</summary>
        None = 0,

        /// <summary>The embedding host called the API wrongly: a bug in the host.</summary>
        Host = 1,

        /// <summary>The guest program is invalid or faulted: deterministic.</summary>
        Guest = 2,

        /// <summary>Quota, policy, cancellation or an operating-system condition.</summary>
        Environment = 3,

        /// <summary>The runtime itself failed; the context cannot be trusted.</summary>
        Runtime = 4,
    }
}
