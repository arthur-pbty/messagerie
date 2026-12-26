using System.Globalization;

namespace Messagerie;

/// <summary>Les dates et les durées, en français. Les dates sont en secondes depuis 1970.</summary>
public static class Dates
{
    private const int Minute = 60;
    private const int Hour = 60 * Minute;
    private const int ADay = 24 * Hour;
    private static readonly CultureInfo French = CultureInfo.GetCultureInfo("fr-FR");

    public static long Now => DateTimeOffset.UtcNow.ToUnixTimeSeconds();

    private static DateTime Here(long at) => DateTimeOffset.FromUnixTimeSeconds(at).LocalDateTime;

    /// <summary>Compte les minuits, pas les heures : hier soir n'est pas aujourd'hui.</summary>
    private static int Days(DateTime from, DateTime to) => (to.Date - from.Date).Days;

    internal static string Capitalized(string text) => string.Concat(char.ToUpper(text[0], French).ToString(), text.AsSpan(1));

    /// <summary>« 14:05 »</summary>
    public static string Time(long at) => Here(at).ToString("HH:mm", French);

    /// <summary>Le jour d'un message, en titre dans la discussion.</summary>
    public static string Day(long at, long now)
    {
        var (then, today) = (Here(at), Here(now));
        return Days(then, today) switch
        {
            <= 0 => Words.Today,
            1 => Words.YesterdayTitle,
            < 7 => Capitalized(then.ToString("dddd", French)),
            _ when then.Year == today.Year => Capitalized(then.ToString("dddd d MMMM", French)),
            _ => then.ToString("d MMMM yyyy", French),
        };
    }

    /// <summary>La même chose en quelques lettres, pour la liste.</summary>
    public static string Short(long at, long now)
    {
        var (then, today) = (Here(at), Here(now));
        return Days(then, today) switch
        {
            <= 0 => then.ToString("HH:mm", French),
            1 => Words.Yesterday,
            < 7 => then.ToString("dddd", French),
            _ when then.Year == today.Year => then.ToString("d MMM", French),
            _ => then.ToString("dd/MM/yyyy", French),
        };
    }

    /// <summary>« demain à 8:00 », « le lundi 28 décembre à 8:00 »</summary>
    public static string Moment(long at, long now)
    {
        var (then, today) = (Here(at), Here(now));
        var day = Days(today, then) switch
        {
            -1 => Words.Yesterday,
            0 => "aujourd'hui",
            1 => "demain",
            _ => "le " + then.ToString(then.Year == today.Year ? "dddd d MMMM" : "dddd d MMMM yyyy", French),
        };
        // L'heure ne va jamais seule à la ligne.
        return $"{day} à\u00A0{then.ToString("H:mm", French)}";
    }

    /// <summary>« 45 s », « 12 min », « 1 h 05 »</summary>
    public static string Length(long seconds) => (seconds / Minute) switch
    {
        0 => $"{seconds}\u00A0s",
        var minutes and < 60 => $"{minutes}\u00A0min",
        var minutes => $"{minutes / 60}\u00A0h\u00A0{minutes % 60:00}",
    };

    /// <summary>« 7 jours », « 1 heure »</summary>
    public static string Duration(long seconds)
    {
        (int Unit, string Word)[] units = [(ADay, "jour"), (Hour, "heure"), (Minute, "minute"), (1, "seconde")];
        var (unit, word) = units.First(one => seconds % one.Unit == 0);
        return Words.Count(seconds / unit, word, '\u00A0');
    }

    /// <summary>Depuis quand un appareil n'a pas servi.</summary>
    public static string LastSeen(long at, long now)
    {
        var elapsed = now - at;
        if (elapsed < 5 * Minute) return "Utilisé à l'instant";
        if (elapsed is >= ADay and < 2 * ADay) return $"Utilisé {Words.Yesterday}";
        (int Unit, string Word)[] units = [(365 * ADay, "an"), (30 * ADay, "mois"), (ADay, "jour"), (Hour, "heure"), (Minute, "minute")];
        var (unit, word) = units.First(one => elapsed >= one.Unit);
        return $"Utilisé il y a {Words.Count(elapsed / unit, word)}";
    }

    /// <summary>Le temps qui reste à un lien.</summary>
    public static string Remaining(int seconds) => (seconds / Minute, seconds % Minute) switch
    {
        (0, var rest) => $"Encore {rest} s",
        (var minutes, 0) => $"Encore {minutes} min",
        var (minutes, rest) => $"Encore {minutes} min {rest} s",
    };
}
