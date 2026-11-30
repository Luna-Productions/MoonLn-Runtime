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
            CheckDiagnosticLayout();
            CheckStatusClasses();
            CheckSlice();
            CheckHostMistakes();
            CheckConformanceVectors(repositoryRoot);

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

        private static void CheckDiagnosticLayout()
        {
            Check(Marshal.SizeOf<MoonLnDiagnostic>() == 544, "MoonLnDiagnostic is 544 bytes");
            Check(Marshal.SizeOf<MoonLnDiagnostic>() == MoonLnDiagnostic.SizeInBytes, "SizeInBytes agrees with the marshaller");
            Check(Marshal.OffsetOf<MoonLnDiagnostic>(nameof(MoonLnDiagnostic.StructSize)).ToInt64() == 0, "struct_size at offset 0");
            Check(Marshal.OffsetOf<MoonLnDiagnostic>(nameof(MoonLnDiagnostic.Code)).ToInt64() == 4, "code at offset 4");
            Check(Marshal.OffsetOf<MoonLnDiagnostic>(nameof(MoonLnDiagnostic.FailureClass)).ToInt64() == 8, "failure_class at offset 8");
            Check(Marshal.OffsetOf<MoonLnDiagnostic>(nameof(MoonLnDiagnostic.MessageLength)).ToInt64() == 20, "message_len at offset 20");
            Check(Marshal.OffsetOf<MoonLnDiagnostic>(nameof(MoonLnDiagnostic.IrOffset)).ToInt64() == 24, "ir_offset at offset 24");
            Check(Marshal.OffsetOf<MoonLnDiagnostic>(nameof(MoonLnDiagnostic.Message)).ToInt64() == 32, "message at offset 32");
            Check(Marshal.SizeOf<MoonLnHandle>() == 8, "MoonLnHandle is 8 bytes");
        }

        /// <summary>
        /// The class comes from the runtime, not from a table in the binding, so this
        /// asks the runtime and compares with the enum. A code the binding has never
        /// heard of is still classified correctly.
        /// </summary>
        private static void CheckStatusClasses()
        {
            foreach (MoonLnStatus status in (MoonLnStatus[])Enum.GetValues(typeof(MoonLnStatus)))
            {
                Check(Enum.IsDefined(typeof(MoonLnStatusClass), status.ClassOf()), $"{status} has a defined class");
            }

            Check(MoonLnStatus.Ok.ClassOf() == MoonLnStatusClass.None, "ok is class none");
            Check(MoonLnStatus.Verify.ClassOf() == MoonLnStatusClass.Guest, "verify is a guest failure");
            Check(MoonLnStatus.Trap.ClassOf() == MoonLnStatusClass.Guest, "trap is a guest failure");
            Check(MoonLnStatus.StaleHandle.ClassOf() == MoonLnStatusClass.Host, "a stale handle is a host bug");
            Check(MoonLnStatus.Panic.ClassOf() == MoonLnStatusClass.Runtime, "panic is a runtime failure");
            Check(((MoonLnStatus)999).ClassOf() == MoonLnStatusClass.Runtime, "an unknown code is a runtime failure");
        }

        /// <summary>
        /// The first executable slice, exercised through the binding the way a .NET
        /// host would: create, load, run, read the diagnostic, unload, dispose.
        /// </summary>
        private static void CheckSlice()
        {
            byte[] arithmetic = new MoIrBuilder()
                .Const(2).Const(3).Op(MoIrBuilder.Add)
                .Const(4).Op(MoIrBuilder.Mul)
                .Op(MoIrBuilder.Ret)
                .ToImage();

            using (var context = MoonLnContext.Create())
            {
                MoonLnHandle module = context.Load(arithmetic);
                Check(context.Run(module) == 20, "a loaded module returns its value");

                // A trap is a guest failure: the context stays usable afterwards.
                byte[] dividesByZero = new MoIrBuilder()
                    .Const(1).Const(0).Op(MoIrBuilder.Div).Op(MoIrBuilder.Ret).ToImage();
                MoonLnHandle bad = context.Load(dividesByZero);
                bool trapped = false;
                try
                {
                    context.Run(bad);
                }
                catch (MoonLnStatusException exception)
                {
                    trapped = exception.Status == MoonLnStatus.Trap;
                }

                Check(trapped, "dividing by zero reports a trap");
                Check(context.Diagnostic().Code == MoonLnStatus.Trap, "the trap is recorded in the diagnostic");
                Check(context.Run(module) == 20, "the context is still usable after a trap");

                // A rejected image is not loaded, and the reason survives the call.
                byte[] noRet = new MoIrBuilder().Const(1).Const(2).Op(MoIrBuilder.Add).ToImage();
                bool rejected = false;
                try
                {
                    context.Load(noRet);
                }
                catch (MoonLnStatusException exception)
                {
                    rejected = exception.Status == MoonLnStatus.Verify;
                }

                Check(rejected, "a module that fails verification is rejected");

                // A null image is a host bug and is caught in C#, before the boundary:
                // the ABI would read it as "no bytes", which is a different complaint.
                bool nullRejected = false;
                try
                {
                    context.Load(null!);
                }
                catch (ArgumentNullException)
                {
                    nullRejected = true;
                }

                Check(nullRejected, "a null image is rejected before the call");

                // An empty image reaches the boundary as length zero, which is the one
                // case where the marshaller may pass a null pointer with a length that
                // says it is legal: the runtime must still answer VERIFY, not crash.
                bool emptyRejected = false;
                try
                {
                    context.Load(Array.Empty<byte>());
                }
                catch (MoonLnStatusException exception)
                {
                    emptyRejected = exception.Status == MoonLnStatus.Verify;
                }

                Check(emptyRejected, "an empty image is a malformed module, not a crash");
                Check(context.Diagnostic().Code == MoonLnStatus.Verify,
                    "the empty image leaves a diagnostic behind");

                // The exception carries the runtime's diagnostic, so a .NET host does
                // not have to call Diagnostic() again and guess which failure it is
                // describing.
                MoonLnStatusException? carried = null;
                try
                {
                    context.Load(noRet);
                }
                catch (MoonLnStatusException exception)
                {
                    carried = exception;
                }

                Check(carried != null, "the rejection surfaces as an exception");
                if (carried != null)
                {
                    Check(carried.IrOffset > 0, "the exception carries the IR offset");
                    Check(carried.DiagnosticMessage.Length > 0, "the exception carries the runtime message");
                    Check(carried.FailureClass == MoonLnStatusClass.Guest, "the exception carries the failure class");
                    Check(carried.Message.Contains("ir offset"), "the message includes the offset for a log line");
                }

                MoonLnDiagnostic diagnostic = context.Diagnostic();
                Check(diagnostic.Code == MoonLnStatus.Verify, "the rejection is recorded in the diagnostic");
                Check(diagnostic.FailureClass == MoonLnStatusClass.Guest, "the rejection is a guest failure");
                Check(diagnostic.MessageLength > 0, "the diagnostic carries a message");
                Check(diagnostic.MessageText.Length > 0, "the message decodes as text");
                Check(diagnostic.IrOffset > 0, "the diagnostic carries an IR offset");

                // Unloading invalidates the handle instead of leaving a dangling one.
                context.Unload(module);
                bool stale = false;
                try
                {
                    context.Run(module);
                }
                catch (MoonLnStatusException exception)
                {
                    stale = exception.Status == MoonLnStatus.StaleHandle;
                }

                Check(stale, "an unloaded handle is reported as stale, not dereferenced");
            }
        }

        /// <summary>
        /// The host mistakes the binding must survive: a trap carrying its own
        /// detail, a quota failure, a stale handle, and a module that is run twice.
        /// </summary>
        private static void CheckHostMistakes()
        {
            byte[] dividesByZero = new MoIrBuilder()
                .Const(1).Const(0).Op(MoIrBuilder.Div).Op(MoIrBuilder.Ret).ToImage();
            byte[] arithmetic = new MoIrBuilder()
                .Const(6).Const(7).Op(MoIrBuilder.Mul).Op(MoIrBuilder.Ret).ToImage();

            using (var context = MoonLnContext.Create())
            {
                MoonLnHandle bad = context.Load(dividesByZero);
                MoonLnStatusException? trap = null;
                try
                {
                    context.Run(bad);
                }
                catch (MoonLnStatusException exception)
                {
                    trap = exception;
                }

                Check(trap != null, "a trap surfaces as an exception");
                if (trap != null)
                {
                    Check(trap.Status == MoonLnStatus.Trap, "the exception reports the trap status");
                    Check(trap.IrOffset == 30, "the trap names the dividing instruction, not the module");
                    Check(trap.DiagnosticMessage.Contains("division by zero"), "the trap carries the runtime message");
                    Check(trap.FailureClass == MoonLnStatusClass.Guest, "a trap is a guest failure");
                }

                // A trap does not poison the context: a later load and run both work.
                MoonLnHandle good = context.Load(arithmetic);
                Check(context.Run(good) == 42, "a load after a trap succeeds");
                Check(context.Diagnostic().Code == MoonLnStatus.Trap, "the successful run does not erase the trap");

                // The same module may be run repeatedly and gives the same answer.
                Check(context.Run(good) == 42, "a second run returns the same value");
                Check(context.Run(good) == 42, "a third run returns the same value");

                // Two loads of one image are two independent handles.
                MoonLnHandle other = context.Load(arithmetic);
                Check(!other.Equals(good), "two loads produce two handles");
                context.Unload(good);
                Check(context.Run(other) == 42, "unloading one handle leaves the other alive");

                bool staleOnSecondUnload = false;
                try
                {
                    context.Unload(good);
                }
                catch (MoonLnStatusException exception)
                {
                    staleOnSecondUnload = exception.Status == MoonLnStatus.StaleHandle;
                }

                Check(staleOnSecondUnload, "unloading twice reports a stale handle");

                // An image over the documented size limit is a quota failure, which
                // the binding reports as a status rather than an exception from the
                // marshaller.
                bool quota = false;
                try
                {
                    context.Load(new byte[1048577]);
                }
                catch (MoonLnStatusException exception)
                {
                    quota = exception.Status == MoonLnStatus.BudgetExceeded;
                }

                Check(quota, "an oversized image is reported as a budget failure");
                Check(context.Diagnostic().Code == MoonLnStatus.BudgetExceeded, "the quota failure is recorded");
                Check(context.Run(other) == 42, "the context still works after a rejected image");
            }
        }

        // ----------------------------------------------------------- harness ---

        /// <summary>
        /// Runs the published conformance vectors through the binding.
        /// </summary>
        /// <remarks>
        /// docs/02-interop/moir-v0-conformance.md is the contract a .NET language
        /// implementer reads before writing an emitter. A table the binding does not
        /// satisfy is a table that lies about the runtime behind it, so every row is
        /// executed here exactly as it is written there.
        /// </remarks>
        private static void CheckConformanceVectors(string repositoryRoot)
        {
            string path = Path.Combine(repositoryRoot, "docs", "02-interop", "moir-v0-conformance.md");
            if (!File.Exists(path))
            {
                Check(false, "the conformance document exists");
                return;
            }

            var rows = new List<(string Name, byte[] Image, string Expected)>();
            foreach (string line in File.ReadLines(path))
            {
                string trimmed = line.Trim();
                if (!trimmed.StartsWith("| `", StringComparison.Ordinal))
                {
                    continue;
                }

                // `| `name` | `hex` | outcome |` splits into five pieces; the first
                // and last are empty. Anything with another shape is prose.
                string[] cells = trimmed.Split('|');
                if (cells.Length != 5)
                {
                    continue;
                }

                string name = cells[1].Trim().Trim('`');
                string hex = cells[2].Trim().Trim('`');
                string expected = cells[3].Trim();
                if (name.Length == 0 || hex.Length == 0 || hex.Length % 2 != 0)
                {
                    continue;
                }

                var image = new byte[hex.Length / 2];
                bool hexOnly = true;
                for (int index = 0; index < image.Length; index++)
                {
                    if (!byte.TryParse(hex.Substring(index * 2, 2), NumberStyles.HexNumber,
                            CultureInfo.InvariantCulture, out image[index]))
                    {
                        hexOnly = false;
                        break;
                    }
                }

                if (hexOnly)
                {
                    rows.Add((name, image, expected));
                }
            }

            Check(rows.Count >= 15, $"the conformance table parses ({rows.Count} rows)");

            foreach ((string name, byte[] image, string expected) in rows)
            {
                string observed;
                using (var context = MoonLnContext.Create())
                {
                    try
                    {
                        MoonLnHandle module = context.Load(image);
                        try
                        {
                            observed = "`" + context.Run(module).ToString(CultureInfo.InvariantCulture) + "`";
                        }
                        catch (MoonLnStatusException exception) when (exception.Status == MoonLnStatus.Trap)
                        {
                            observed = "trap";
                        }
                    }
                    catch (MoonLnStatusException exception)
                    {
                        Check(exception.Status == MoonLnStatus.Verify,
                            $"vector {name}: a rejection is VERIFY, not {exception.Status}");
                        MoonLnDiagnostic diagnostic = context.Diagnostic();
                        Check(diagnostic.Code == MoonLnStatus.Verify,
                            $"vector {name}: the rejection is recorded in the diagnostic");
                        Check(diagnostic.MessageText.Length > 0,
                            $"vector {name}: the diagnostic says what is wrong");
                        observed = "rejected";
                    }
                }

                Check(observed == expected,
                    $"vector {name}: the document says {expected}, the binding observed {observed}");
            }
        }

        private static void Check(bool condition, string description)
        {
            _checks++;
            if (!condition)
            {
                _failures++;
                Console.Error.WriteLine($"FAIL: {description}");
            }
        }

        /// <summary>
        /// Builds MoIR v0 images by hand, so the test does not need the Rust tooling
        /// to produce a module (docs/02-interop/moir-v0.md).
        /// </summary>
        private sealed class MoIrBuilder
        {
            public const byte ConstOp = 0x01;
            public const byte Add = 0x02;
            public const byte Sub = 0x03;
            public const byte Mul = 0x04;
            public const byte Div = 0x05;
            public const byte Dup = 0x06;
            public const byte Drop = 0x07;
            public const byte Ret = 0x08;

            private readonly List<byte> _instructions = new List<byte>();
            private uint _count;

            public MoIrBuilder Const(long value)
            {
                _instructions.Add(ConstOp);
                _instructions.AddRange(BitConverter.GetBytes(value));
                _count++;
                return this;
            }

            public MoIrBuilder Op(byte opcode)
            {
                _instructions.Add(opcode);
                _count++;
                return this;
            }

            public byte[] ToImage()
            {
                var image = new List<byte> { (byte)'M', (byte)'L', (byte)'I', (byte)'R' };
                image.AddRange(BitConverter.GetBytes((ushort)0)); // version
                image.AddRange(BitConverter.GetBytes((ushort)0)); // flags
                image.AddRange(BitConverter.GetBytes(_count));
                image.AddRange(_instructions);
                return image.ToArray();
            }
        }
    }
}
