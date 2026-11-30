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
        // ------------------------------------------------ conformance suite ---

        private const string ConformanceSection = "## 2. The suite";
        private const string ConformanceHeader = "| Vector | Image (hex) | Outcome |";
        private const string ConformanceSeparator = "| --- | --- | --- |";

        /// <summary>
        /// Replays <c>docs/02-interop/moir-v0-conformance.md</c> through the binding.
        /// </summary>
        /// <remarks>
        /// The reader is written independently of the two Rust readers
        /// (<c>crates/moonln-core/tests/support/conformance.rs</c> and the ABI test
        /// that includes it), because a second implementation is only useful if it
        /// can disagree. It is strict: a row it cannot read is an error, never a
        /// skipped line. A suite that reports success while ignoring half its input
        /// is worse than a suite that fails to parse.
        /// </remarks>
        private static void CheckConformanceVectors(string repositoryRoot)
        {
            string documentPath = Path.Combine(repositoryRoot, "docs", "02-interop", "moir-v0-conformance.md");
            string ledgerPath = Path.Combine(repositoryRoot, "docs", "02-interop", "moir-v0-conformance.baseline");
            Check(File.Exists(documentPath), "the conformance document exists");
            Check(File.Exists(ledgerPath), "the conformance ledger exists");
            if (!File.Exists(documentPath) || !File.Exists(ledgerPath))
            {
                return;
            }

            List<ConformanceRow> rows;
            try
            {
                rows = ParseConformanceTable(File.ReadAllText(documentPath));
            }
            catch (ConformanceFormatException error)
            {
                Check(false, $"the published table parses: {error.Message}");
                return;
            }

            Check(true, $"the published table parses ({rows.Count} rows)");
            Check(rows.Count >= 16, $"the published suite has {rows.Count} vectors; the ledger had 16");

            List<string> ledger;
            try
            {
                ledger = ParseLedger(File.ReadAllText(ledgerPath));
            }
            catch (ConformanceFormatException error)
            {
                Check(false, $"the ledger parses: {error.Message}");
                return;
            }

            var missing = new List<string>();
            foreach (string id in ledger)
            {
                if (!rows.Exists(row => row.Id == id))
                {
                    missing.Add(id);
                }
            }

            Check(missing.Count == 0,
                $"every ledger id is still published (missing: {string.Join(", ", missing)})");

            var unreviewed = new List<string>();
            foreach (ConformanceRow row in rows)
            {
                if (!ledger.Contains(row.Id))
                {
                    unreviewed.Add(row.Id);
                }
            }

            Check(unreviewed.Count == 0,
                $"every published id is in the ledger (unreviewed: {string.Join(", ", unreviewed)})");

            List<string> problems = RunConformanceVectors(rows);
            foreach (string problem in problems)
            {
                Console.Error.WriteLine("  " + problem);
            }

            Check(problems.Count == 0, $"every published vector holds ({problems.Count} problem(s))");

            CheckConformanceRejections();
            CheckConformanceCatchesMutation(rows, ledger);
        }

        /// <summary>Runs the suite; returns one line per disagreement, never throws.</summary>
        private static List<string> RunConformanceVectors(List<ConformanceRow> rows)
        {
            var problems = new List<string>();
            foreach (ConformanceRow row in rows)
            {
                string observed;
                using (var context = MoonLnContext.Create())
                {
                    try
                    {
                        MoonLnHandle module = context.Load(row.Image);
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
                        if (exception.Status != MoonLnStatus.Verify)
                        {
                            problems.Add($"vector {row.Id}: a rejection is VERIFY, not {exception.Status}");
                            continue;
                        }

                        MoonLnDiagnostic diagnostic = context.Diagnostic();
                        if (diagnostic.Code != MoonLnStatus.Verify)
                        {
                            problems.Add($"vector {row.Id}: the rejection is not recorded in the diagnostic");
                        }

                        if (diagnostic.MessageText.Length == 0)
                        {
                            problems.Add($"vector {row.Id}: the diagnostic does not say what is wrong");
                        }

                        observed = "rejected";
                    }
                }

                if (observed != row.Outcome)
                {
                    problems.Add($"vector {row.Id}: the document says {row.Outcome}, the binding observed {observed}");
                }
            }

            return problems;
        }

        /// <summary>
        /// The negative cases: input the reader must reject. Each is built in
        /// memory; the document on disk is never touched.
        /// </summary>
        private static void CheckConformanceRejections()
        {
            const string image = "4d4c495200000000040000000102000000000000000103000000000000000208";

            CheckRejects("a missing section", "# Nothing here\n");
            CheckRejects("an empty suite", ConformanceTable());
            CheckRejects("a duplicate id",
                ConformanceTable(Row("same", image, "`5`"), Row("same", image, "`5`")));
            CheckRejects("an invalid hex character",
                ConformanceTable(Row("bad", image.Replace('4', 'z'), "`5`")));
            CheckRejects("an odd number of hex digits",
                ConformanceTable(Row("odd", image.Substring(1), "`5`")));
            CheckRejects("an invalid outcome", ConformanceTable(Row("bad", image, "maybe")));
            CheckRejects("a non-canonical integer outcome",
                ConformanceTable(Row("bad", image, "`+5`")));
            CheckRejects("a missing column", ConformanceTable($"| `two` | `{image}` |"));
            CheckRejects("an extra column",
                ConformanceTable($"| `four` | `{image}` | `5` | extra |"));
            CheckRejects("a row without backticks", ConformanceTable($"| plain | {image} | 5 |"));
            CheckRejects("a prose line inside the table",
                ConformanceTable(Row("one", image, "`5`"), "Some prose."));
            CheckRejects("a truncated table", $"{ConformanceSection}\n\n{ConformanceHeader}\n");
        }

        private static void CheckRejects(string what, string document)
        {
            bool rejected = false;
            try
            {
                ParseConformanceTable(document);
            }
            catch (ConformanceFormatException)
            {
                rejected = true;
            }
            catch (Exception error)
            {
                // A crash is not a rejection: the reader must say what is wrong,
                // not fall over on the input it was given.
                Check(false, $"the reader rejects {what}: it threw {error.GetType().Name} instead");
                return;
            }

            Check(rejected, $"the reader rejects {what}");
        }

        /// <summary>
        /// A removal and a changed image must be caught by the same code the real
        /// suite uses, on an in-memory copy of the rows.
        /// </summary>
        private static void CheckConformanceCatchesMutation(List<ConformanceRow> rows, List<string> ledger)
        {
            if (rows.Count < 2)
            {
                Check(false, "the suite is large enough to mutate");
                return;
            }

            var withoutFirst = new List<ConformanceRow>(rows);
            withoutFirst.RemoveAt(0);
            bool removed = false;
            foreach (string id in ledger)
            {
                if (!withoutFirst.Exists(row => row.Id == id))
                {
                    removed = true;
                    break;
                }
            }

            Check(removed, "a removed vector is detected against the ledger");

            int donor = rows.FindIndex(row => row.Id == "mul");
            int victim = rows.FindIndex(row => row.Id == "add_two_values");
            if (donor < 0 || victim < 0)
            {
                Check(false, "the vectors the mutation test needs are published");
                return;
            }

            var changed = new List<ConformanceRow>(rows.Count);
            foreach (ConformanceRow row in rows)
            {
                changed.Add(new ConformanceRow(row.Id, row.Image, row.Outcome));
            }

            changed[victim].Image = rows[donor].Image;
            Check(RunConformanceVectors(changed).Count == 1,
                "a changed image is detected, and only that row fails");
        }

        private static string ConformanceTable(params string[] rows)
        {
            return ConformanceSection + "\n\n" + ConformanceHeader + "\n" + ConformanceSeparator + "\n" +
                   string.Join("\n", rows) + "\n\n## 3. Next\n";
        }

        private static string Row(string id, string hex, string outcome)
        {
            return $"| `{id}` | `{hex}` | {outcome} |";
        }

        /// <summary>Reads the published table, or explains why it cannot.</summary>
        private static List<ConformanceRow> ParseConformanceTable(string text)
        {
            var rows = new List<ConformanceRow>();
            State state = State.BeforeSection;
            string[] lines = text.Split('\n');
            for (int index = 0; index < lines.Length; index++)
            {
                string line = lines[index].TrimEnd('\r');
                switch (state)
                {
                    case State.BeforeSection:
                        if (line == ConformanceSection)
                        {
                            state = State.BeforeHeader;
                        }

                        break;
                    case State.BeforeHeader:
                        if (line.Length == 0)
                        {
                            break;
                        }

                        if (line != ConformanceHeader)
                        {
                            throw new ConformanceFormatException(
                                $"line {index + 1}: expected the table header, found '{line}'");
                        }

                        state = State.BeforeSeparator;
                        break;
                    case State.BeforeSeparator:
                        if (line.Length == 0)
                        {
                            break;
                        }

                        if (line != ConformanceSeparator)
                        {
                            throw new ConformanceFormatException(
                                $"line {index + 1}: expected the separator, found '{line}'");
                        }

                        state = State.Rows;
                        break;
                    case State.Rows:
                        if (line.Length == 0)
                        {
                            break;
                        }

                        if (line.StartsWith("#", StringComparison.Ordinal))
                        {
                            state = State.Done;
                            break;
                        }

                        ConformanceRow row = ParseConformanceRow(line, index + 1);
                        if (rows.Exists(seen => seen.Id == row.Id))
                        {
                            throw new ConformanceFormatException(
                                $"line {index + 1}: the id '{row.Id}' is published twice");
                        }

                        rows.Add(row);
                        break;
                    case State.Done:
                        break;
                }

                if (state == State.Done)
                {
                    break;
                }
            }

            if (state == State.BeforeSection)
            {
                throw new ConformanceFormatException($"the document has no '{ConformanceSection}' section");
            }

            if (state == State.BeforeHeader || state == State.BeforeSeparator)
            {
                throw new ConformanceFormatException("the table is truncated");
            }

            if (rows.Count == 0)
            {
                throw new ConformanceFormatException("the suite publishes no vectors");
            }

            return rows;
        }

        private enum State
        {
            BeforeSection,
            BeforeHeader,
            BeforeSeparator,
            Rows,
            Done,
        }

        private static ConformanceRow ParseConformanceRow(string line, int number)
        {
            if (!line.StartsWith("|", StringComparison.Ordinal) || !line.EndsWith("|", StringComparison.Ordinal))
            {
                throw new ConformanceFormatException($"line {number}: not a table row: '{line}'");
            }

            string[] cells = line.Substring(1, line.Length - 2).Split('|');
            if (cells.Length != 3)
            {
                throw new ConformanceFormatException(
                    $"line {number}: a row has three columns, this one has {cells.Length}");
            }

            string id = Backticked(cells[0]);
            if (id == null || id.Length == 0 || !Regex.IsMatch(id, "^[a-z0-9_]+$"))
            {
                throw new ConformanceFormatException(
                    $"line {number}: the id cell '{cells[0]}' must be `code` matching [a-z0-9_]+");
            }

            string hex = Backticked(cells[1]);
            if (hex == null || hex.Length < 16 || hex.Length % 2 != 0 || !Regex.IsMatch(hex, "^[0-9a-f]+$"))
            {
                throw new ConformanceFormatException(
                    $"line {number}: the image cell '{cells[1]}' must be `code` of lower-case hex with an even count");
            }

            var image = new byte[hex.Length / 2];
            for (int index = 0; index < image.Length; index++)
            {
                image[index] = byte.Parse(hex.Substring(index * 2, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture);
            }

            string outcome = cells[2].Trim();
            if (outcome != "trap" && outcome != "rejected")
            {
                string value = Backticked(outcome);
                if (value == null ||
                    !long.TryParse(value, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out long parsed) ||
                    "`" + parsed.ToString(CultureInfo.InvariantCulture) + "`" != outcome)
                {
                    throw new ConformanceFormatException(
                        $"line {number}: the outcome '{outcome}' must be `N`, \"trap\" or \"rejected\"");
                }
            }

            return new ConformanceRow(id, image, outcome);
        }

        /// <summary>The interior of a single-backtick code span, or null.</summary>
        private static string Backticked(string cell)
        {
            string trimmed = cell.Trim();
            if (trimmed.Length < 2 || trimmed[0] != '`' || trimmed[trimmed.Length - 1] != '`')
            {
                return null!;
            }

            string inner = trimmed.Substring(1, trimmed.Length - 2);
            return inner.IndexOf('`') >= 0 ? null! : inner;
        }

        private static List<string> ParseLedger(string text)
        {
            var ids = new List<string>();
            string[] lines = text.Split('\n');
            for (int index = 0; index < lines.Length; index++)
            {
                string line = lines[index].Trim();
                if (line.Length == 0 || line.StartsWith("#", StringComparison.Ordinal))
                {
                    continue;
                }

                if (!Regex.IsMatch(line, "^[a-z0-9_]+$"))
                {
                    throw new ConformanceFormatException(
                        $"line {index + 1}: the ledger entry '{line}' must match [a-z0-9_]+");
                }

                if (ids.Contains(line))
                {
                    throw new ConformanceFormatException($"line {index + 1}: the ledger entry '{line}' appears twice");
                }

                ids.Add(line);
            }

            if (ids.Count == 0)
            {
                throw new ConformanceFormatException("the ledger is empty");
            }

            return ids;
        }

        private sealed class ConformanceRow
        {
            public ConformanceRow(string id, byte[] image, string outcome)
            {
                Id = id;
                Image = image;
                Outcome = outcome;
            }

            public string Id { get; }

            public byte[] Image { get; set; }

            public string Outcome { get; }
        }

        private sealed class ConformanceFormatException : Exception
        {
            public ConformanceFormatException(string message)
                : base(message)
            {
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
