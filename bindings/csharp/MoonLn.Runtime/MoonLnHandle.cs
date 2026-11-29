using System;
using System.Runtime.InteropServices;

namespace MoonLn
{
    /// <summary>
    /// A generation-checked reference to a runtime object.
    /// </summary>
    /// <remarks>
    /// This is a value, not a pointer: the runtime resolves it through the
    /// context's handle table, so a handle kept past the object's life produces
    /// <see cref="MoonLnStatus.StaleHandle"/> instead of a dangling reference
    /// (ADR-0003). Handles are valid only in the context that issued them.
    /// </remarks>
    [StructLayout(LayoutKind.Sequential)]
    public readonly struct MoonLnHandle : IEquatable<MoonLnHandle>
    {
        /// <summary>Slot in the context's handle table.</summary>
        public readonly uint Index;

        /// <summary>Generation of the object that occupied the slot.</summary>
        public readonly uint Generation;

        /// <summary>Creates a handle from its two halves.</summary>
        /// <param name="index">Slot index.</param>
        /// <param name="generation">Object generation.</param>
        public MoonLnHandle(uint index, uint generation)
        {
            Index = index;
            Generation = generation;
        }

        /// <inheritdoc />
        public bool Equals(MoonLnHandle other) =>
            Index == other.Index && Generation == other.Generation;

        /// <inheritdoc />
        public override bool Equals(object? obj) => obj is MoonLnHandle other && Equals(other);

        /// <inheritdoc />
        public override int GetHashCode() => unchecked((int)(Index * 31 + Generation));

        /// <summary>Compares two handles.</summary>
        /// <param name="left">Left operand.</param>
        /// <param name="right">Right operand.</param>
        public static bool operator ==(MoonLnHandle left, MoonLnHandle right) => left.Equals(right);

        /// <summary>Compares two handles.</summary>
        /// <param name="left">Left operand.</param>
        /// <param name="right">Right operand.</param>
        public static bool operator !=(MoonLnHandle left, MoonLnHandle right) => !left.Equals(right);

        /// <inheritdoc />
        public override string ToString() =>
            string.Format(System.Globalization.CultureInfo.InvariantCulture, "{0}/{1}", Index, Generation);
    }
}
