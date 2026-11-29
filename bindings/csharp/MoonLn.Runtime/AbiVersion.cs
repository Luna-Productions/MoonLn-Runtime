using System;
using System.Runtime.InteropServices;

namespace MoonLn
{
    /// <summary>
    /// Mirrors <c>moonln_abi_version_t</c> from <c>ffi/include/moonln.h</c>.
    /// </summary>
    /// <remarks>
    /// Four <c>uint32</c> fields, 16 bytes, no padding. The size and the offsets
    /// are asserted by the test project against the header, because a marshalling
    /// mistake here is silent corruption rather than an exception.
    /// </remarks>
    [StructLayout(LayoutKind.Sequential)]
    public struct AbiVersion : IEquatable<AbiVersion>
    {
        /// <summary>
        /// Size of this struct as the caller knows it. The caller must set it
        /// before the call; the runtime accepts a value at least as large as its
        /// own struct and leaves any trailing bytes untouched.
        /// </summary>
        public uint StructSize;

        /// <summary>Incompatible-change counter. A difference means refusal.</summary>
        public uint Major;

        /// <summary>Additive-change counter. A newer runtime is acceptable.</summary>
        public uint Minor;

        /// <summary>Documentation and bug-fix counter.</summary>
        public uint Patch;

        /// <summary>The number of bytes this struct occupies in memory.</summary>
        public const int SizeInBytes = 16;

        /// <summary>Returns the version as <c>"major.minor.patch"</c>.</summary>
        public override string ToString() => $"{Major}.{Minor}.{Patch}";

        /// <inheritdoc />
        public bool Equals(AbiVersion other) =>
            StructSize == other.StructSize &&
            Major == other.Major &&
            Minor == other.Minor &&
            Patch == other.Patch;

        /// <inheritdoc />
        public override bool Equals(object? obj) => obj is AbiVersion other && Equals(other);

        /// <inheritdoc />
        public override int GetHashCode()
        {
            // System.HashCode is not in netstandard2.0, so the combination is written out.
            unchecked
            {
                int hash = 17;
                hash = (hash * 31) + (int)StructSize;
                hash = (hash * 31) + (int)Major;
                hash = (hash * 31) + (int)Minor;
                hash = (hash * 31) + (int)Patch;
                return hash;
            }
        }

        /// <summary>Compares two versions for equality.</summary>
        /// <param name="left">Left operand.</param>
        /// <param name="right">Right operand.</param>
        public static bool operator ==(AbiVersion left, AbiVersion right) => left.Equals(right);

        /// <summary>Compares two versions for inequality.</summary>
        /// <param name="left">Left operand.</param>
        /// <param name="right">Right operand.</param>
        public static bool operator !=(AbiVersion left, AbiVersion right) => !left.Equals(right);
    }
}
