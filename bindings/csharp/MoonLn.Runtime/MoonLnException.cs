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
    /// <remarks>
    /// When the failure came from a context operation, the runtime's diagnostic is
    /// carried too: the IR offset and the message are what make a rejection
    /// actionable, and a host that had to call <see cref="MoonLnContext.Diagnostic"/>
    /// again would have to guess which failure it was describing.
    /// </remarks>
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
            FailureClass = MoonLnStatusClass.None;
            DiagnosticMessage = string.Empty;
        }

        /// <summary>
        /// Creates the exception from a status and the diagnostic that explains it.
        /// </summary>
        /// <param name="status">The status the runtime returned.</param>
        /// <param name="statusName">The canonical name, as reported by the runtime.</param>
        /// <param name="message">Additional context from the call site.</param>
        /// <param name="diagnostic">The runtime's diagnostic for this failure.</param>
        public MoonLnStatusException(
            MoonLnStatus status,
            string statusName,
            string message,
            MoonLnDiagnostic diagnostic)
            : base(Compose(statusName, status, message, diagnostic))
        {
            Status = status;
            StatusName = statusName;
            FailureClass = diagnostic.FailureClass;
            IrOffset = diagnostic.IrOffset;
            DiagnosticMessage = diagnostic.MessageText;
        }

        /// <summary>The status the runtime returned.</summary>
        public MoonLnStatus Status { get; }

        /// <summary>The canonical name the runtime gave that status.</summary>
        public string StatusName { get; }

        /// <summary>Who is expected to fix the failure.</summary>
        public MoonLnStatusClass FailureClass { get; }

        /// <summary>Byte offset in the module's IR, or 0 when the failure has none.</summary>
        public ulong IrOffset { get; }

        /// <summary>The runtime's own message, or an empty string when there is none.</summary>
        public string DiagnosticMessage { get; }

        private static string Compose(
            string statusName,
            MoonLnStatus status,
            string message,
            MoonLnDiagnostic diagnostic)
        {
            string detail = diagnostic.MessageText;
            return detail.Length == 0
                ? $"{statusName} ({status}): {message}"
                : $"{statusName} ({status}): {message} (ir offset {diagnostic.IrOffset}: {detail})";
        }
    }
}
