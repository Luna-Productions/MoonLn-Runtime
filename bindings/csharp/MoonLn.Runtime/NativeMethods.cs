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
    }
}
