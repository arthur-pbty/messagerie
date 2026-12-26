using System.Globalization;

namespace Messagerie;

/// <summary>Le nom d'un fichier reçu. Il vient de l'ami, ou de quelqu'un qui a pris sa place.</summary>
public static class Names
{
    /// <summary>Windows en accepte 255, mais le chemin entier compte aussi.</summary>
    private const int Longest = 200;

    /// <summary>Plus longue, une fin comme « .jpeg » n'en est pas une.</summary>
    private const int LongestEnding = 20;

    /// <summary>Colle les morceaux d'un émoji, et ne cache rien.</summary>
    private const char Joiner = '\u200D';

    private static readonly HashSet<char> Forbidden = [.. "<>:\"|?*"];

    /// <summary>Windows y voit des appareils, quelle que soit la suite du nom.</summary>
    private static readonly HashSet<string> Devices = new(
        [
            "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$",
            .. "0123456789¹²³".SelectMany(one => new[] { $"COM{one}", $"LPT{one}" }),
        ],
        StringComparer.OrdinalIgnoreCase);

    /// <summary>À l'écran. Un caractère invisible peut retourner le texte et cacher la vraie fin du nom.</summary>
    public static string Shown(string told) => string.Concat(told
        .Where(one => one == Joiner || char.GetUnicodeCategory(one) != UnicodeCategory.Format)
        .Select(one => char.IsControl(one) || one is '\u2028' or '\u2029' ? '_' : one));

    /// <summary>Sur le disque : jamais un chemin, ni un nom que Windows changerait ou comprendrait autrement.</summary>
    public static string Safe(string told)
    {
        var name = Shown(told).Split('/', '\\')[^1];
        // Un nom de lecteur, comme « C:x.dll », n'est pas un dossier : le « : » suffit à le casser.
        name = Trimmed(string.Concat(name.Select(one => Forbidden.Contains(one) ? '_' : one)));
        if (name.Length > Longest)
        {
            var ending = Path.GetExtension(name) is { Length: <= LongestEnding } last ? last : "";
            var cut = Longest - ending.Length;
            if (char.IsHighSurrogate(name[cut - 1])) cut--;
            name = Trimmed(name[..cut] + ending);
        }
        if (name.Length == 0) return "fichier";
        return Devices.Contains(name.Split('.')[0].TrimEnd()) ? "_" + name : name;
    }

    /// <summary>Windows retire lui-même les points et les espaces de la fin.</summary>
    private static string Trimmed(string name) => name.TrimStart(' ').TrimEnd(' ', '.');
}
