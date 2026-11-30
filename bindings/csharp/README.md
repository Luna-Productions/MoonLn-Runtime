# MoonLn .NET binding

A thin P/Invoke layer over the MoonLn Tier-1 C ABI. It is the bridge for C#,
F#, VB.NET and PowerShell, and it is **not** .NetMoon: .NetMoon is the Phase 6
project that adds .NET-side runtime services. This assembly only wraps what the
runtime already exports.

Read [docs/02-interop/language-bridges.md](../../docs/02-interop/language-bridges.md)
first — it explains what is deliberately not here and why.

## What it exposes

| Member | Purpose |
| --- | --- |
| `MoonLnLibrary.Load()` | Loads the runtime and negotiates the ABI major version |
| `MoonLnLibrary.Version` | The version the runtime reports |
| `MoonLnLibrary.StatusName(status)` | The canonical name of a status code |
| `MoonLnStatus`, `MoonLnStatusClass` | The status enum and failure classes, with the numeric values the ABI freezes |
| `MoonLnContext` | A `SafeHandle` over `moonln_context_t`: `Create`, `Load`, `Unload`, `Run`, `Diagnostic` |
| `MoonLnHandle` | A generation-checked module handle; a value, not a pointer |
| `MoonLnDiagnostic` | The runtime's account of the last failure: code, class, IR offset, message |
| `MoonLnAbiMismatchException` | Major-version disagreement; never continue past it |
| `MoonLnLoadException` | Missing library, wrong architecture, missing symbols |
| `MoonLnStatusException` | A call returned a non-`Ok` status; carries the diagnostic when there is one |

`MoonLnContext` derives from `SafeHandle`, so the runtime object is released
exactly once and the marshaller keeps it alive for the duration of every call.
There is no `Module` or `Value` type yet: modules are handles into a context,
and the only value type the instruction set has is `i64`.

A failing call throws, and the exception carries what the diagnostic holds, so
the usual pattern is one `try`/`catch` rather than a status check followed by a
second call:

```csharp
try
{
    MoonLnHandle module = context.Load(image);
    long value = context.Run(module);
}
catch (MoonLnStatusException error) when (error.Status == MoonLnStatus.Verify)
{
    Console.Error.WriteLine($"{error.DiagnosticMessage} at IR offset {error.IrOffset}");
}
```

## Build and test

Requires the .NET SDK 8.0 or later. The library itself targets `netstandard2.0`
and `net8.0`; the tests run on `net8.0`.

```bash
# 1. Build the runtime library the binding calls.
cargo build -p moonln-abi --release

# 2. Build the binding.
dotnet build bindings/csharp/MoonLn.Runtime/MoonLn.Runtime.csproj -c Release

# 3. Run the conformance tests against that library.
MOONLN_ABI_PATH="$PWD/target/release/libmoonln_abi.so" \
  dotnet run --project bindings/csharp/MoonLn.Runtime.Tests -c Release
```

Exit code 0 means every check passed. The tests parse
`ffi/include/moonln.h` and derive the expected codes and names from it, so they
fail if the binding and the contract drift apart — not only if the runtime
misbehaves.

## Finding the library

| Target | Resolution |
| --- | --- |
| `net8.0` | `MOONLN_ABI_PATH` if set, otherwise `libmoonln_abi.so` / `libmoonln_abi.dylib` / `moonln_abi.dll` on the loader path |
| `netstandard2.0` | The operating system resolves `moonln_abi`; `MOONLN_ABI_PATH` is ignored |

`netstandard2.0` is what lets PowerShell 5.1 and .NET Framework 4.8 consume the
binding. Whether both targets are kept is still open (`O-10`).

## Rules that are enforced, not requested

* every import must name an `EntryPoint` declared in `ffi/include/moonln.h`;
* the projects must not take a `PackageReference`.

Both are checked by `cargo run -p archcheck`, which reads these files. Adding a
native call that the header does not declare fails the build.

## Measuring the cost of the .NET layer

```bash
./bindings/csharp/measure-startup.sh
```

Writes `spikes/results/s5-dotnet.txt`: the start-up cost of an empty .NET 8
process, next to the Rust and C numbers from spike S5. This is the measurement
behind the decision that .NET is never in the path of a non-.NET host.
