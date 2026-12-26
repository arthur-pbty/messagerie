using System.Buffers.Binary;

namespace Messagerie;

/// <summary>La sonnerie d'un appel. Les mêmes airs que ceux du site.</summary>
public sealed class Tune
{
    /// <summary>Mesures par seconde.</summary>
    public const int Rate = 22_050;

    /// <summary>Le temps d'arriver à pleine force : plus vite, on entendrait un claquement.</summary>
    private const double Rise = 0.02;

    /// <summary>Quelqu'un nous appelle.</summary>
    public static Tune Incoming { get; } = new(2.6, 0.5, new(659, 0, 0.5), new(880, 0.18, 0.5), new(1_109, 0.36, 0.9), new(880, 0.9, 0.9));

    /// <summary>Ça sonne chez l'autre.</summary>
    public static Tune Outgoing { get; } = new(4, 0.12, new Note(440, 0, 1.4));

    private readonly double every;
    private readonly double volume;
    private readonly Note[] notes;

    private Tune(double every, double volume, params Note[] notes) => (this.every, this.volume, this.notes) = (every, volume, notes);

    /// <summary>En secondes, sauf `Hertz`.</summary>
    private sealed record Note(int Hertz, double At, double Lasts);

    /// <summary>Un tour de cet air, à répéter.</summary>
    public byte[] Wav()
    {
        var all = new double[(int)(every * Rate)];
        foreach (var note in notes)
        {
            var start = (int)(note.At * Rate);
            var count = Math.Min((int)(note.Lasts * Rate), all.Length - start);
            for (var place = 0; place < count; place++)
            {
                var at = (double)place / Rate;
                // Monte vite, puis s'éteint comme une cloche.
                var level = at < Rise ? at / Rise : Math.Pow(0.0005, (at - Rise) / (note.Lasts - Rise));
                all[start + place] += volume * level * Math.Sin(2 * Math.PI * note.Hertz * at);
            }
        }
        var wav = new byte[Sounds.HeaderSize + all.Length * 2];
        Sounds.Header(wav, Rate, all.Length * 2);
        for (var at = 0; at < all.Length; at++)
        {
            var one = (short)(Math.Clamp(all[at], -1, 1) * short.MaxValue);
            BinaryPrimitives.WriteInt16LittleEndian(wav.AsSpan(Sounds.HeaderSize + at * 2), one);
        }
        return wav;
    }
}
