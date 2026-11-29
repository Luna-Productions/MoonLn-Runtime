using System;

namespace MoonLn
{
    /// <summary>Base class for every error raised by the MoonLn binding.</summary>
    public class MoonLnException : Exception
    {
        /// <summary>Creates an exception with a message.</summary>
        /// <param name="message">Human-readable description.</param>
        public MoonLnException(string message)
            : base(message)
        {
        }

        /// <summary>Creates an exception with a message and an inner cause.</summary>
        /// <param name="message">Human-readable description.</param>
        /// <param name="inner">The underlying failure.</param>
        public MoonLnException(string message, Exception inner)
            : base(message, inner)
        {
        }
    }

    /// <summary>
    /// The runtime could not be loaded: the shared library is missing, has the
    /// wrong architecture, or is not a MoonLn runtime.
    /// </summary>
    public sealed class MoonLnLoadException : MoonLnException
    {
        /// <summary>Creates the exception.</summary>
        /// <param name="message">Human-readable description.</param>
        /// <param name="inner">The underlying loader failure.</param>
        public MoonLnLoadException(string message, Exception inner)
            : base(message, inner)
        {
        }
    }

    /// <summary>
    /// The host and the runtime disagree on the ABI major version. Continuing
    /// would mean calling through a layout the host was not compiled against.
    /// </summary>
    public sealed class MoonLnAbiMismatchException : MoonLnException
    {
        /// <summary>Creates the exception.</summary>
        /// <param name="expectedMajor">Major version the binding was compiled against.</param>
        /// <param name="actual">Version reported by the runtime.</param>
        public MoonLnAbiMismatchException(uint expectedMajor, AbiVersion actual)
            : base(
                $"MoonLn ABI major version mismatch: the binding expects {expectedMajor}, " +
                $"the runtime reports {actual}. Load a runtime with the same major version.")
        {
            ExpectedMajor = expectedMajor;
            Actual = actual;
        }

        /// <summary>Major version this binding was compiled against.</summary>
        public uint ExpectedMajor { get; }

        /// <summary>Version reported by the runtime.</summary>
        public AbiVersion Actual { get; }
    }

    /// <summary>
    /// A native call returned a status other than <see cref="MoonLnStatus.Ok"/>.
    /// The status and its canonical name are carried unchanged, so a caller can
    /// log exactly what the runtime said.
    /// </summary>
    public sealed class MoonLnStatusException : MoonLnException
    {
        /// <summary>Creates the exception from a status and its canonical name.</summary>
        /// <param name="status">The status the runtime returned.</param>
        /// <param name="statusName">The canonical name, as reported by the runtime.</param>
        /// <param name="message">Additional context from the call site.</param>
        public MoonLnStatusException(MoonLnStatus status, string statusName, string message)
            : base($"{statusName} ({status}): {message}")
        {
            Status = status;
            StatusName = statusName;
        }

        /// <summary>The status the runtime returned.</summary>
        public MoonLnStatus Status { get; }

        /// <summary>The canonical name the runtime gave that status.</summary>
        public string StatusName { get; }
    }
}
