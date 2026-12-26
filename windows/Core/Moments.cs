namespace Messagerie;

/// <summary>Choisir quand un message partira. Les heures sont celles de cet ordinateur.</summary>
public static class Moments
{
    /// <summary>Avant, la nuit d'hier n'est pas finie.</summary>
    private const int Dawn = 5;

    /// <summary>Après, « ce soir » serait trop proche.</summary>
    private static readonly TimeSpan LatestForTonight = new(19, 31, 0);

    private const int Furthest = 366 * 24 * 3_600;

    /// <summary>Les heures à proposer, de la plus proche à la plus lointaine.</summary>
    public static (string Name, DateTime At)[] Near(DateTime now)
    {
        DateTime On(int days, int hour) => now.Date.AddDays(days).AddHours(hour);
        // De 1 à 7 jours. Le dimanche, lundi est déjà « demain ».
        var toMonday = now.DayOfWeek == DayOfWeek.Sunday ? 1 : 8 - (int)now.DayOfWeek;
        var night = now.Hour < Dawn;
        List<(string, DateTime)> near = [];
        if (night) near.Add((Words.ThisMorning, On(0, 8)));
        if (now.TimeOfDay < LatestForTonight) near.Add((Words.Tonight, On(0, 20)));
        if (!night) near.Add((Words.Tomorrow, On(1, 8)));
        if (toMonday > 1) near.Add((now.DayOfWeek == DayOfWeek.Monday ? Words.NextMonday : Words.Monday, On(toMonday, 8)));
        return [.. near];
    }

    public static long Seconds(DateTime here) => new DateTimeOffset(DateTime.SpecifyKind(here, DateTimeKind.Local)).ToUnixTimeSeconds();

    public static DateTime Here(long at) => DateTimeOffset.FromUnixTimeSeconds(at).LocalDateTime;

    /// <summary>Le dernier jour qu'on peut choisir.</summary>
    public static DateTime LastDay(DateTime now) => now.AddSeconds(Furthest);

    /// <summary>Pourquoi cette heure est impossible, ou rien.</summary>
    public static string? Refusal(long at, long now) => (at - now) switch
    {
        <= 0 => Words.Past,
        > Furthest => Words.TooFar,
        _ => null,
    };
}
