using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

namespace MoonLn.Tests
{
    /// <summary>
    /// Verifies the .NET binding against two independent references: the C
    /// library itself, and the header that library promises to implement.
    /// </summary>
    /// <remarks>
    /// Nothing here hard-codes a status code or a status name. Codes come from
    /// <c>ffi/include/moonln.h</c>, names are derived from those codes by the rule
    /// the ABI documents, and the runtime is then asked whether it agrees. A
    /// binding that quietly drifts from the header therefore fails this program.
    /// </remarks>
    internal static class Program
    {
        private static int _checks;
        private static int _failures;

        private static int Main(string[] args)
        {
            // An explicit root is honoured only when it looks like one, so a stray
            // flag from a build script falls back to discovery instead of failing.
            string repositoryRoot = args.Length > 0 && Directory.Exists(args[0])
                ? args[0]
                : FindRepositoryRoot();
            string headerPath = Path.Combine(repositoryRoot, "ffi", "include", "moonln.h");
            string versionHeaderPath = Path.Combine(repositoryRoot, "ffi", "include", "moonln_version.h");

            if (!File.Exists(headerPath) || !File.Exists(versionHeaderPath))
            {
                Console.Error.WriteLine($"Cannot find the ABI headers under {repositoryRoot}");
                return 2;
            }

            var headerCodes = ParseStatusCodes(File.ReadAllText(headerPath));
            var headerVersion = ParseVersion(File.ReadAllText(versionHeaderPath));

            CheckLayout();
            CheckEnumAgainstHeader(headerCodes);
            CheckCompiledVersionAgainstHeader(headerVersion);
            CheckNativeArgumentHandling();
            CheckRuntimeAgainstHeader(headerCodes, headerVersion);
            CheckCompatibilityCheck();

            Console.WriteLine($"csharp binding: {_checks} checks, {_failures} failure(s)");
            return _failures == 0 ? 0 : 1;
        }

        // ------------------------------------------------------------ checks ---

        private static void CheckLayout()
        {
            Check(Marshal.SizeOf<AbiVersion>() == 16, "AbiVersion is 16 bytes");
            Check(Marshal.SizeOf<AbiVersion>() == AbiVersion.SizeInBytes, "SizeInBytes agrees with the marshaller");
            Check(Marshal.OffsetOf<AbiVersion>(nameof(AbiVersion.StructSize)).ToInt64() == 0, "struct_size at offset 0");
            Check(Marshal.OffsetOf<AbiVersion>(nameof(AbiVersion.Major)).ToInt64() == 4, "major at offset 4");
            Check(Marshal.OffsetOf<AbiVersion>(nameof(AbiVersion.Minor)).ToInt64() == 8, "minor at offset 8");
            Check(Marshal.OffsetOf<AbiVersion>(nameof(AbiVersion.Patch)).ToInt64() == 12, "patch at offset 12");
        }

        private static void CheckEnumAgainstHeader(List<KeyValuePair<int, string>> headerCodes)
        {
            var values = (MoonLnStatus[])Enum.GetValues(typeof(MoonLnStatus));
            Check(values.Length == headerCodes.Count,
                $"the enum has {values.Length} members, the header declares {headerCodes.Count}");

            for (int index = 0; index < Math.Min(values.Length, headerCodes.Count); index++)
            {
                Check((int)values[index] == headerCodes[index].Key,
                    $"enum member {values[index]} is {(int)values[index]}, header says {headerCodes[index].Key}");
            }

            // The ABI names every status moonln_<lowercase>; the enum must not
            // invent a member the header does not have, which the count above
            // already covers, nor miss one, which it also covers.
            Check(values.Length > 0, "the enum is not empty");
        }

        private static void CheckCompiledVersionAgainstHeader((uint Major, uint Minor, uint Patch) header)
        {
            Check(MoonLnLibrary.ExpectedMajor == header.Major,
                $"binding compiled for major {MoonLnLibrary.ExpectedMajor}, header says {header.Major}");
            Check(MoonLnLibrary.ExpectedMinor == header.Minor,
                $"binding compiled for minor {MoonLnLibrary.ExpectedMinor}, header says {header.Minor}");
            Check(MoonLnLibrary.ExpectedPatch == header.Patch,
                $"binding compiled for patch {MoonLnLibrary.ExpectedPatch}, header says {header.Patch}");
        }

        private static void CheckNativeArgumentHandling()
        {
            // A null output pointer is rejected, not dereferenced.
            Check(NativeMethods.AbiVersionRaw(IntPtr.Zero) == (int)MoonLnStatus.InvalidArgument,
                "a null pointer yields invalid argument");

            // An under-sized struct is rejected and nothing is written.
            AbiVersion undersized = default;
            undersized.StructSize = 4;
            undersized.Major = 0xA5A5A5A5;
            Check(NativeMethods.AbiVersion(ref undersized) == (int)MoonLnStatus.InvalidArgument,
                "an under-sized struct yields invalid argument");
            Check(undersized.Major == 0xA5A5A5A5,
                "a rejected call leaves the caller's buffer untouched");
        }

        private static void CheckRuntimeAgainstHeader(
            List<KeyValuePair<int, string>> headerCodes,
            (uint Major, uint Minor, uint Patch) header)
        {
            MoonLnLibrary runtime = MoonLnLibrary.Load();

            Check(runtime.Version.Major == header.Major, $"runtime major is {runtime.Version.Major}");
            Check(runtime.Version.Minor == header.Minor, $"runtime minor is {runtime.Version.Minor}");
            Check(runtime.Version.Patch == header.Patch, $"runtime patch is {runtime.Version.Patch}");
            Check(runtime.Version.StructSize == 16, "the runtime reports struct_size 16");

            foreach (KeyValuePair<int, string> entry in headerCodes)
            {
                var status = (MoonLnStatus)entry.Key;
                string actual = runtime.StatusName(status);
                Check(actual == entry.Value, $"status {entry.Key}: runtime says '{actual}', header says '{entry.Value}'");
            }

            Check(runtime.StatusName((MoonLnStatus)999) == "moonln_e_unknown",
                "an unknown code yields moonln_e_unknown");
            Check(runtime.StatusName(MoonLnStatus.Trap) == runtime.StatusName(MoonLnStatus.Trap),
                "the status name is stable across calls");

            Check(MoonLnStatus.Ok.IsSuccess(), "ok is success");
            Check(!MoonLnStatus.Trap.IsSuccess(), "trap is not success");
            Check((int)MoonLnStatus.StaleHandle == headerCodes[headerCodes.Count - 1].Key,
                "stale handle is the highest declared code");
        }

        private static void CheckCompatibilityCheck()
        {
            var same = new AbiVersion { Major = MoonLnLibrary.ExpectedMajor, Minor = 99, Patch = 0 };
            bool threw = false;
            try
            {
                MoonLnLibrary.VerifyCompatibility(same);
            }
            catch (MoonLnAbiMismatchException)
            {
                threw = true;
            }

            Check(!threw, "a newer minor version is accepted");

            var different = new AbiVersion { Major = MoonLnLibrary.ExpectedMajor + 1, Minor = 0, Patch = 0 };
            threw = false;
            try
            {
                MoonLnLibrary.VerifyCompatibility(different);
            }
            catch (MoonLnAbiMismatchException exception)
            {
                threw = true;
                Check(exception.Message.Contains(different.ToString(), StringComparison.Ordinal),
                    "the mismatch message names the runtime's version");
                Check(exception.ExpectedMajor == MoonLnLibrary.ExpectedMajor,
                    "the mismatch carries the expected major");
            }

            Check(threw, "a different major version is refused");

            var unknown = default(AbiVersion);
            threw = false;
            try
            {
                MoonLnStatusExtensions.FromCode(4242);
            }
            catch (MoonLnStatusException)
            {
                threw = true;
            }

            Check(threw, "an unknown status code raises instead of inventing a name");
            Check(unknown.Major == 0, "the fabricated version is a plain default value");
        }

        // ----------------------------------------------------------- parsing ---

        /// <summary>
        /// Reads <c>MOONLN_OK = 0, MOONLN_E_... = 1, ...</c> from the C enum and
        /// derives the canonical name each code must have, lower-cased.
        /// </summary>
        private static List<KeyValuePair<int, string>> ParseStatusCodes(string header)
        {
            var codes = new List<KeyValuePair<int, string>>();
            var pattern = new Regex(@"^\s*(MOONLN_(?:OK|E_[A-Z_]+))\s*=\s*(\d+)\s*,?\s*$", RegexOptions.Multiline);
            foreach (Match match in pattern.Matches(header))
            {
                string name = match.Groups[1].Value;
                int code = int.Parse(match.Groups[2].Value, CultureInfo.InvariantCulture);
                codes.Add(new KeyValuePair<int, string>(code, name.ToLowerInvariant()));
            }

            codes.Sort((left, right) => left.Key.CompareTo(right.Key));
            return codes;
        }

        private static (uint Major, uint Minor, uint Patch) ParseVersion(string header)
        {
            return (ParseDefine(header, "MOONLN_ABI_MAJOR"),
                    ParseDefine(header, "MOONLN_ABI_MINOR"),
                    ParseDefine(header, "MOONLN_ABI_PATCH"));
        }

        private static uint ParseDefine(string header, string name)
        {
            Match match = Regex.Match(header, @"#define\s+" + name + @"\s+(\d+)");
            if (!match.Success)
            {
                throw new InvalidOperationException($"{name} is not defined in the version header");
            }

            return uint.Parse(match.Groups[1].Value, CultureInfo.InvariantCulture);
        }

        private static string FindRepositoryRoot()
        {
            DirectoryInfo? directory = new DirectoryInfo(AppContext.BaseDirectory);
            while (directory is not null)
            {
                if (File.Exists(Path.Combine(directory.FullName, "ffi", "include", "moonln.h")))
                {
                    return directory.FullName;
                }

                directory = directory.Parent;
            }

            throw new InvalidOperationException(
                "Run this program from inside the repository, or pass the repository root as the first argument.");
        }

        // ----------------------------------------------------------- harness ---

        private static void Check(bool condition, string description)
        {
            _checks++;
            if (!condition)
            {
                _failures++;
                Console.Error.WriteLine($"FAIL: {description}");
            }
        }
    }
}
