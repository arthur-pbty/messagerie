namespace Messagerie;

/// <summary>Les barres et les durées d'un son, les mêmes que sur Android et sur le site.</summary>
public static class Voice
{
    public const int Bars = 48;

    /// <summary>En secondes.</summary>
    public const int Longest = 15 * 60;

    /// <summary>Plus court, c'est un clic par erreur.</summary>
    public const double Shortest = 0.5;

    /// <param name="peak">Le son le plus fort de ce moment, de 0 à 1.</param>
    public static byte Level(float peak) =>
        peak > 0 ? (byte)Math.Min(255, Math.Round(255 * 0.86 * Math.Sqrt(peak))) : (byte)0;

    /// <summary>Le plus fort de chaque morceau, pour que tout tienne en quelques barres.</summary>
    public static byte[] Summarized(IReadOnlyList<byte> levels) =>
    [
        .. Enumerable.Range(0, Bars).Select(bar =>
        {
            var (from, to) = (bar * levels.Count / Bars, (bar + 1) * levels.Count / Bars);
            return levels.Skip(from).Take(Math.Max(1, to - from)).DefaultIfEmpty().Max();
        }),
    ];

    /// <summary>« 1:05 »</summary>
    public static string Clock(double seconds)
    {
        var whole = seconds > 0 ? (long)seconds : 0;
        return whole < 3_600 ? $"{whole / 60}:{whole % 60:00}" : $"{whole / 3_600}:{whole / 60 % 60:00}:{whole % 60:00}";
    }
}
