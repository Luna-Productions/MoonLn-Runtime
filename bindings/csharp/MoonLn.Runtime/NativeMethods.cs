using System;
using System.Runtime.InteropServices;

namespace MoonLn
{
    /// <summary>
    /// The P/Invoke surface: one declaration per symbol the C ABI exports today.
    /// </summary>
    /// <remarks>
    /// This file must contain nothing that <c>ffi/include/moonln.h</c> does not
    /// declare. <c>tools/archcheck</c> reads the <c>EntryPoint</c> names below and
    /// fails the build when one is missing from the header, so the binding cannot
    /// drift ahead of the contract.
    /// </remarks>
    internal static class NativeMethods
    {
        /// <summary>
        /// Logical library name. The platform maps it to
        /// <c>libmoonln_abi.so</c>, <c>libmoonln_abi.dylib</c> or
        /// <c>moonln_abi.dll</c>; on .NET 8 <c>MOONLN_ABI_PATH</c> overrides it.
        /// </summary>
        internal const string LibraryName = "moonln_abi";

        /// <summary>
        /// Runs before the first native call, which is the only point at which a
        /// resolver can still be installed. Putting it on this type, rather than
        /// on <see cref="MoonLnLibrary"/>, means it applies to every entry point
        /// even when a caller reaches one directly.
        /// </summary>
        static NativeMethods()
        {
            MoonLnLibrary.RegisterResolver();
        }

        /// <summary>
        /// Calls <c>moonln_abi_version</c>. The caller must set
        /// <see cref="AbiVersion.StructSize"/> before the call, which is why this
        /// takes <c>ref</c> and not <c>out</c>: the runtime validates the size the
        /// caller declares, so the caller has to be able to declare it.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_abi_version", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int AbiVersion(ref AbiVersion version);

        /// <summary>
        /// Calls <c>moonln_abi_version</c> with a raw pointer, so the null and
        /// under-sized cases can be exercised without lying to the marshaller.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_abi_version", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int AbiVersionRaw(IntPtr version);

        /// <summary>
        /// Calls <c>moonln_status_name</c>. Returns a borrowed, process-lifetime
        /// pointer; the caller must not free it.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_status_name", CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr StatusName(int code);

        /// <summary>Decodes the borrowed name pointer into a managed string.</summary>
        /// <param name="code">A status code.</param>
        /// <returns>The canonical name, or an empty string if the runtime returned null.</returns>
        internal static string StatusNameText(int code)
        {
            IntPtr pointer = StatusName(code);
            if (pointer == IntPtr.Zero)
            {
                return string.Empty;
            }

#if NET8_0_OR_GREATER
            return Marshal.PtrToStringUTF8(pointer) ?? string.Empty;
#else
            // The names are ASCII by contract, so ANSI is exact on netstandard2.0.
            return Marshal.PtrToStringAnsi(pointer) ?? string.Empty;
#endif
        }

        /// <summary>
        /// Calls <c>moonln_status_class</c>: who is expected to fix the failure.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_status_class", CallingConvention = CallingConvention.Cdecl)]
        internal static extern uint StatusClass(int code);

        /// <summary>
        /// Calls <c>moonln_context_create</c>. The returned pointer is owned by the
        /// caller and must be released with <c>moonln_context_destroy</c>.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_context_create", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int ContextCreate(out IntPtr context);

        /// <summary>
        /// Calls <c>moonln_context_destroy</c> with a raw pointer, for the release
        /// path where no marshalling is available.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_context_destroy", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int ContextDestroy(IntPtr context);

        /// <summary>
        /// Calls <c>moonln_module_load</c>. Passing the context as a
        /// <see cref="System.Runtime.InteropServices.SafeHandle"/> makes the marshaller
        /// keep it alive for the duration of the call.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_module_load", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int ModuleLoad(
            MoonLnContext context,
            [In] byte[] bytes,
            UIntPtr len,
            out MoonLnHandle module);

        /// <summary>Calls <c>moonln_module_unload</c>.</summary>
        [DllImport(LibraryName, EntryPoint = "moonln_module_unload", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int ModuleUnload(MoonLnContext context, MoonLnHandle module);

        /// <summary>Calls <c>moonln_module_run</c>.</summary>
        [DllImport(LibraryName, EntryPoint = "moonln_module_run", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int ModuleRun(MoonLnContext context, MoonLnHandle module, out long value);

        /// <summary>
        /// Calls <c>moonln_context_diagnostic</c>. The struct must carry its own size,
        /// which <see cref="MoonLnDiagnostic.Create"/> sets.
        /// </summary>
        [DllImport(LibraryName, EntryPoint = "moonln_context_diagnostic", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int ContextDiagnostic(MoonLnContext context, ref MoonLnDiagnostic diagnostic);
    }
}
