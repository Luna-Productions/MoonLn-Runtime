using System;
using System.Reflection;
using System.Runtime.InteropServices;

namespace MoonLn
{
    /// <summary>
    /// Entry point of the .NET binding: loads the runtime, negotiates the ABI
    /// version, and exposes the two operations the runtime implements today.
    /// </summary>
    /// <remarks>
    /// <para>
    /// This type is intentionally thin. It does not own a context, a module or a
    /// value, because the runtime does not expose any of those yet. When it does,
    /// they will be added here as <c>SafeHandle</c>-based types — not modelled in
    /// C#, but borrowed from the runtime (ADR-0015).
    /// </para>
    /// <para>
    /// The major-version check happens here, on the host side, because the ABI
    /// cannot perform it: the host never transmits the version it was compiled
    /// against, so only the host can compare.
    /// </para>
    /// </remarks>
    public sealed class MoonLnLibrary
    {
        /// <summary>ABI major version this binding was compiled against.</summary>
        public const uint ExpectedMajor = 0;

        /// <summary>ABI minor version this binding was compiled against.</summary>
        public const uint ExpectedMinor = 1;

        /// <summary>ABI patch version this binding was compiled against.</summary>
        public const uint ExpectedPatch = 0;

        /// <summary>
        /// Environment variable that overrides library resolution on .NET 8 and
        /// later. Ignored on .NET Framework, where the operating system resolves
        /// <c>moonln_abi</c>.
        /// </summary>
        public const string PathVariable = "MOONLN_ABI_PATH";

        private static bool _resolverRegistered;

        private MoonLnLibrary(AbiVersion version)
        {
            Version = version;
        }

        /// <summary>Version reported by the loaded runtime.</summary>
        public AbiVersion Version { get; }

        /// <summary>
        /// Loads the runtime and negotiates the ABI version.
        /// </summary>
        /// <returns>A handle to the loaded runtime.</returns>
        /// <exception cref="MoonLnLoadException">
        /// The library is missing, has the wrong architecture, or does not export
        /// the ABI symbols.
        /// </exception>
        /// <exception cref="MoonLnStatusException">The runtime rejected the call.</exception>
        /// <exception cref="MoonLnAbiMismatchException">
        /// The runtime's major version differs from <see cref="ExpectedMajor"/>.
        /// </exception>
        public static MoonLnLibrary Load()
        {
            AbiVersion version = default;
            version.StructSize = (uint)Marshal.SizeOf<AbiVersion>();

            int status;
            try
            {
                status = NativeMethods.AbiVersion(ref version);
            }
            catch (DllNotFoundException exception)
            {
                throw new MoonLnLoadException(
                    $"The MoonLn runtime was not found. Set {PathVariable} to the full path of " +
                    "libmoonln_abi.so, libmoonln_abi.dylib or moonln_abi.dll, or place it where " +
                    "the loader searches.",
                    exception);
            }
            catch (EntryPointNotFoundException exception)
            {
                throw new MoonLnLoadException(
                    "The library was found but does not export the MoonLn ABI symbols. " +
                    "It is not a MoonLn runtime, or it is an incompatible build.",
                    exception);
            }
            catch (BadImageFormatException exception)
            {
                throw new MoonLnLoadException(
                    "The MoonLn runtime has the wrong architecture for this process.",
                    exception);
            }

            MoonLnStatus result = MoonLnStatusExtensions.FromCode(status);
            if (!result.IsSuccess())
            {
                throw new MoonLnStatusException(
                    result,
                    RawStatusName(status),
                    "moonln_abi_version failed during load.");
            }

            VerifyCompatibility(version);
            return new MoonLnLibrary(version);
        }

        /// <summary>
        /// Returns the canonical name of a status code, as the runtime spells it.
        /// </summary>
        /// <param name="status">The status to name.</param>
        /// <returns>A lower-case identifier such as <c>"moonln_e_trap"</c>.</returns>
        /// <exception cref="MoonLnStatusException">The native call failed.</exception>
        public string StatusName(MoonLnStatus status)
        {
            string name = RawStatusName((int)status);
            if (name.Length == 0)
            {
                throw new MoonLnStatusException(
                    status,
                    "moonln_e_unknown",
                    "moonln_status_name returned an empty string, which the ABI forbids.");
            }

            return name;
        }

        /// <summary>
        /// Throws when the runtime's major version differs from the version this
        /// binding was compiled against. Exposed to tests so the check can be
        /// exercised without a second runtime.
        /// </summary>
        /// <param name="actual">Version reported by the runtime.</param>
        /// <exception cref="MoonLnAbiMismatchException">The major versions differ.</exception>
        internal static void VerifyCompatibility(AbiVersion actual)
        {
            if (actual.Major != ExpectedMajor)
            {
                throw new MoonLnAbiMismatchException(ExpectedMajor, actual);
            }
        }

        private static string RawStatusName(int code)
        {
            IntPtr pointer = NativeMethods.StatusName(code);
            if (pointer == IntPtr.Zero)
            {
                // The ABI promises this never happens; treat it as a contract
                // violation rather than returning null to the caller.
                return string.Empty;
            }

#if NET8_0_OR_GREATER
            return Marshal.PtrToStringUTF8(pointer) ?? string.Empty;
#else
            // netstandard2.0 has no PtrToStringUTF8. The names are ASCII by
            // contract (lower-case identifiers), so ANSI is exact here.
            return Marshal.PtrToStringAnsi(pointer) ?? string.Empty;
#endif
        }

        internal static void RegisterResolver()
        {
            if (_resolverRegistered)
            {
                return;
            }

            _resolverRegistered = true;
#if NET8_0_OR_GREATER
            try
            {
                NativeLibrary.SetDllImportResolver(typeof(MoonLnLibrary).Assembly, Resolve);
            }
            catch (InvalidOperationException)
            {
                // A resolver is already installed for this assembly; the default
                // resolution still works, so this is not an error.
            }
#endif
        }

#if NET8_0_OR_GREATER
        private static IntPtr Resolve(
            string libraryName,
            Assembly assembly,
            DllImportSearchPath? searchPath)
        {
            if (!string.Equals(libraryName, NativeMethods.LibraryName, StringComparison.Ordinal))
            {
                return IntPtr.Zero;
            }

            string? explicitPath = Environment.GetEnvironmentVariable(PathVariable);
            if (!string.IsNullOrEmpty(explicitPath))
            {
                return NativeLibrary.Load(explicitPath);
            }

            foreach (string candidate in PlatformCandidates())
            {
                if (NativeLibrary.TryLoad(candidate, out IntPtr handle))
                {
                    return handle;
                }
            }

            return IntPtr.Zero;
        }
#endif

        private static string[] PlatformCandidates()
        {
            if (RuntimeInformation.IsOSPlatform(OSPlatform.Windows))
            {
                return new[] { "moonln_abi.dll" };
            }

            if (RuntimeInformation.IsOSPlatform(OSPlatform.OSX))
            {
                return new[] { "libmoonln_abi.dylib" };
            }

            return new[] { "libmoonln_abi.so" };
        }
    }
}
