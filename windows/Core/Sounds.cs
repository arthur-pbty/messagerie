using System.Buffers.Binary;

namespace Messagerie;

/// <summary>Du son brut, sur une seule voie, tel que Windows le lit.</summary>
internal static class Sounds
{
    public const int HeaderSize = 44;

    /// <summary>Écrit le début d'un WAV de `size` octets de son.</summary>
    public static void Header(Span<byte> about, int rate, int size)
    {
        "RIFF"u8.CopyTo(about);
        BinaryPrimitives.WriteInt32LittleEndian(about[4..], HeaderSize - 8 + size);
        "WAVEfmt "u8.CopyTo(about[8..]);
        BinaryPrimitives.WriteInt32LittleEndian(about[16..], 16);
        BinaryPrimitives.WriteInt16LittleEndian(about[20..], 1);
        BinaryPrimitives.WriteInt16LittleEndian(about[22..], 1);
        BinaryPrimitives.WriteInt32LittleEndian(about[24..], rate);
        BinaryPrimitives.WriteInt32LittleEndian(about[28..], rate * 2);
        BinaryPrimitives.WriteInt16LittleEndian(about[32..], 2);
        BinaryPrimitives.WriteInt16LittleEndian(about[34..], 16);
        "data"u8.CopyTo(about[36..]);
        BinaryPrimitives.WriteInt32LittleEndian(about[40..], size);
    }
}
