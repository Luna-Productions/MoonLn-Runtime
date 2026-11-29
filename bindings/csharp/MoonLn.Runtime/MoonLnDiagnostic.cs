using System;
using System.Runtime.InteropServices;
using System.Text;

namespace MoonLn
{
    /// <summary>
    /// The reason the last operation on a context failed.
    /// </summary>
    /// <remarks>
    /// The runtime copies this into caller storage, so it has no lifetime of its
    /// own and a host may keep it indefinitely (ADR-0014). The message is UTF-8 and
    /// is not NUL-terminated: use <see cref="MessageLength"/>, or
    /// <see cref="MessageText"/> which does it for you.
    /// </remarks>
    [StructLayout(LayoutKind.Sequential)]
    public struct MoonLnDiagnostic
    {
        /// <summary>Bytes reserved for the message, as fixed by the ABI.</summary>
        public const int MessageCapacity = 512;

        /// <summary>Size of this struct, set by the caller before the call.</summary>
        public uint StructSize;

        /// <summary>The status this diagnostic explains.</summary>
        public MoonLnStatus Code;

        /// <summary>Who is expected to fix the failure.</summary>
        public MoonLnStatusClass FailureClass;

        /// <summary>Source line, or 0 when unknown.</summary>
        public uint Line;

        /// <summary>Source column, or 0 when unknown.</summary>
        public uint Column;

        /// <summary>Bytes of UTF-8 in <see cref="Message"/>.</summary>
        public uint MessageLength;

        /// <summary>Byte offset in the module's IR, or 0 when unknown.</summary>
        public ulong IrOffset;

        /// <summary>The message bytes, not NUL-terminated; only the first
        /// <see cref="MessageLength"/> are meaningful.</summary>
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = MessageCapacity)]
        public byte[] Message;

        /// <summary>Total size of the native struct: header plus message.</summary>
        public static int SizeInBytes => 32 + MessageCapacity;

        /// <summary>
        /// Creates a diagnostic ready to be filled by the runtime: the caller must
        /// set <see cref="StructSize"/> before passing it, which is why this exists
        /// rather than a bare <c>default</c>.
        /// </summary>
        /// <returns>A diagnostic with its size and buffer initialised.</returns>
        public static MoonLnDiagnostic Create() => new MoonLnDiagnostic
        {
            StructSize = (uint)SizeInBytes,
            Message = new byte[MessageCapacity],
        };

        /// <summary>The message decoded as UTF-8.</summary>
        public string MessageText
        {
            get
            {
                if (Message == null || MessageLength == 0)
                {
                    return string.Empty;
                }

                int length = (int)Math.Min(MessageLength, (uint)MessageCapacity);
                return Encoding.UTF8.GetString(Message, 0, length);
            }
        }
    }
}
