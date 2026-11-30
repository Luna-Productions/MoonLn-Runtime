using System;
using Microsoft.Win32.SafeHandles;

namespace MoonLn
{
    /// <summary>
    /// A runtime context: the unit of isolation a host embeds.
    /// </summary>
    /// <remarks>
    /// <para>
    /// The context is owned by the runtime; this class owns the pointer and releases
    /// it exactly once through <c>moonln_context_destroy</c>. Because it derives from
    /// <c>SafeHandle</c>, the marshaller keeps the native object alive for the
    /// duration of every call even if another thread disposes it, which is what makes
    /// <see cref="IDisposable"/> safe here.
    /// </para>
    /// <para>
    /// Operations are context-affine: they may be called from any thread, but not
    /// concurrently on the same context. This binding does not add a lock, because a
    /// lock would hide a host bug instead of reporting it.
    /// </para>
    /// <para>
    /// After <c>MOONLN_E_PANIC</c> the native context is poisoned and every later
    /// call fails. Dispose it and create a new one; there is no reset (ADR-0014).
    /// </para>
    /// </remarks>
    public sealed class MoonLnContext : SafeHandleZeroOrMinusOneIsInvalid
    {
        private MoonLnContext(IntPtr handle)
            : base(ownsHandle: true)
        {
            SetHandle(handle);
        }

        /// <summary>
        /// Creates a context.
        /// </summary>
        /// <returns>A context that must be disposed.</returns>
        /// <exception cref="MoonLnStatusException">The runtime rejected the call.</exception>
        public static MoonLnContext Create()
        {
            int status = NativeMethods.ContextCreate(out IntPtr handle);
            MoonLnStatus result = MoonLnStatusExtensions.FromCode(status);
            if (!result.IsSuccess())
            {
                throw new MoonLnStatusException(
                    result,
                    NativeMethods.StatusNameText(status),
                    "moonln_context_create failed.");
            }

            return new MoonLnContext(handle);
        }

        /// <summary>
        /// Decodes, verifies and loads a module image.
        /// </summary>
        /// <param name="image">A MoIR v0 image; see docs/02-interop/moir-v0.md.</param>
        /// <returns>A handle valid in this context until it is unloaded.</returns>
        /// <exception cref="MoonLnStatusException">
        /// <see cref="MoonLnStatus.Verify"/> when the image is rejected, or another
        /// status the runtime reported. The diagnostic explains which.
        /// </exception>
        public MoonLnHandle Load(byte[] image)
        {
            if (image == null)
            {
                throw new ArgumentNullException(nameof(image));
            }

            int status = NativeMethods.ModuleLoad(this, image, (UIntPtr)image.Length, out MoonLnHandle module);
            ThrowIfFailed(status, "moonln_module_load failed.");
            return module;
        }

        /// <summary>
        /// Unloads a module and invalidates its handle.
        /// </summary>
        /// <param name="module">A handle returned by <see cref="Load"/>.</param>
        /// <exception cref="MoonLnStatusException">
        /// <see cref="MoonLnStatus.StaleHandle"/> when the handle is already gone.
        /// </exception>
        public void Unload(MoonLnHandle module)
        {
            int status = NativeMethods.ModuleUnload(this, module);
            ThrowIfFailed(status, "moonln_module_unload failed.");
        }

        /// <summary>
        /// Runs a module and returns its result.
        /// </summary>
        /// <param name="module">A handle returned by <see cref="Load"/>.</param>
        /// <returns>The value the module returned.</returns>
        /// <exception cref="MoonLnStatusException">
        /// <see cref="MoonLnStatus.Trap"/> when the guest faulted, or another status
        /// the runtime reported. A trap does not invalidate the context.
        /// </exception>
        public long Run(MoonLnHandle module)
        {
            int status = NativeMethods.ModuleRun(this, module, out long value);
            ThrowIfFailed(status, "moonln_module_run failed.");
            return value;
        }

        /// <summary>
        /// Returns the diagnostic for the most recent failure, or an all-zero
        /// diagnostic with <see cref="MoonLnStatus.Ok"/> when nothing has failed.
        /// A later success does not clear it, so the exception thrown by a failing
        /// call already carries the same detail.
        /// </summary>
        /// <returns>A copy of the runtime's diagnostic.</returns>
        /// <exception cref="MoonLnStatusException">The runtime rejected the call.</exception>
        public MoonLnDiagnostic Diagnostic()
        {
            MoonLnDiagnostic diagnostic = MoonLnDiagnostic.Create();
            int status = NativeMethods.ContextDiagnostic(this, ref diagnostic);
            ThrowIfFailed(status, "moonln_context_diagnostic failed.");
            return diagnostic;
        }

        /// <summary>Releases the native context.</summary>
        /// <returns>Always <c>true</c>: the context is gone either way.</returns>
        protected override bool ReleaseHandle()
        {
            // A status cannot be reported from a finaliser path, and a failure here
            // means the runtime panicked while destroying; the object is released
            // either way, so there is nothing useful to do with the result.
            NativeMethods.ContextDestroy(handle);
            return true;
        }

        private void ThrowIfFailed(int status, string message)
        {
            MoonLnStatus result = MoonLnStatusExtensions.FromCode(status);
            if (result.IsSuccess())
            {
                return;
            }

            // The diagnostic is the ABI's detail channel, so it belongs on the
            // exception. Its own status is ignored: a failure while reading it must
            // not replace the failure being reported.
            MoonLnDiagnostic diagnostic = MoonLnDiagnostic.Create();
            NativeMethods.ContextDiagnostic(this, ref diagnostic);
            throw new MoonLnStatusException(
                result,
                NativeMethods.StatusNameText(status),
                message,
                diagnostic);
        }
    }
}
