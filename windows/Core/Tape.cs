using System.Buffers.Binary;

namespace Messagerie;

/// <summary>
/// Un message vocal pendant qu'on le dit, gardé en mémoire et jamais sur le disque. Le micro
/// l'écrit depuis un autre fil que celui de l'écran.
/// </summary>
public sealed class Tape
{
    /// <summary>Mesures par seconde.</summary>
    public const int Rate = 48_000;

    /// <summary>Une barre par dixième de seconde.</summary>
    private const int Moment = Rate / 10;
    private const int Longest = Voice.Longest * Rate;
    private readonly Lock turn = new();
    private readonly List<byte> levels = [];
    private readonly MemoryStream kept = new();
    private int heard;
    private float peak;
    private bool closed;

    public Tape() => kept.Write(new byte[Sounds.HeaderSize]);

    public double Seconds
    {
        get
        {
            lock (turn) return (double)heard / Rate;
        }
    }

    /// <summary>Les derniers niveaux entendus, de 0 à 255.</summary>
    public IReadOnlyList<byte> Latest
    {
        get
        {
            lock (turn) return [.. levels.TakeLast(Voice.Bars)];
        }
    }

    /// <summary>Tout le message en quelques barres.</summary>
    public int[] Bars
    {
        get
        {
            lock (turn) return [.. Voice.Summarized(levels)];
        }
    }

    /// <param name="sound">De -1 à 1.</param>
    /// <returns>`false` : c'est fini, il ne garde plus rien.</returns>
    public bool Hear(ReadOnlySpan<float> sound)
    {
        lock (turn)
        {
            if (closed) return false;
            var room = Math.Min(sound.Length, Longest - heard);
            Span<byte> sample = stackalloc byte[2];
            foreach (var one in sound[..room])
            {
                var level = float.IsNaN(one) ? 0 : Math.Clamp(one, -1, 1);
                BinaryPrimitives.WriteInt16LittleEndian(sample, (short)Math.Round(level * short.MaxValue));
                kept.Write(sample);
                peak = Math.Max(peak, Math.Abs(level));
                if (++heard % Moment != 0) continue;
                levels.Add(Voice.Level(peak));
                peak = 0;
            }
            return heard < Longest;
        }
    }

    /// <summary>L'arrête, et rend le son entier.</summary>
    public Stream Wav()
    {
        lock (turn)
        {
            closed = true;
            var size = heard * 2;
            Sounds.Header(kept.GetBuffer(), Rate, size);
            kept.Position = 0;
            return kept;
        }
    }
}
