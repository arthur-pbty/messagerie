using System.Text.RegularExpressions;

namespace Messagerie;

/// <summary>Les liens dans un message.</summary>
public static partial class Links
{
    /// <summary>Ni espace, ni chevron, ni caractère qui retourne le sens de l'écriture.</summary>
    [GeneratedRegex("""(?<![\p{L}\p{N}])https?://[^\s<>"«»\u202A-\u202E\u2066-\u2069]+""", RegexOptions.IgnoreCase)]
    private static partial Regex Candidate { get; }

    private const string Punctuation = ".,;:!?…'’*_";
    private static readonly Dictionary<char, char> Brackets = new() { [')'] = '(', [']'] = '[', ['}'] = '{' };

    /// <summary>Où ils sont.</summary>
    public static IEnumerable<Range> In(string text)
    {
        foreach (Match found in Candidate.Matches(text))
        {
            var link = WithoutEnd(found.Value);
            if (Uri.TryCreate(link, UriKind.Absolute, out var address) && address.Host.Length > 0)
            {
                yield return found.Index..(found.Index + link.Length);
            }
        }
    }

    /// <summary>La ponctuation de la phrase, ou la parenthèse qui entoure le lien, n'en est pas.</summary>
    private static string WithoutEnd(string link)
    {
        var kept = link.AsSpan();
        while (kept.Length > 0)
        {
            var last = kept[^1];
            var ends = Brackets.TryGetValue(last, out var opening)
                ? kept.Count(last) > kept.Count(opening)
                : Punctuation.Contains(last);
            if (!ends) break;
            kept = kept[..^1];
        }
        return kept.ToString();
    }

    /// <summary>Le secret d'un lien d'ami de ce serveur, s'il y en a un dans ce texte.</summary>
    public static string? Invitation(string text, string server)
    {
        var start = $"{server}/#ami/";
        var links = In(text).Select(one => text[one]);
        return links.FirstOrDefault(link => link.StartsWith(start, StringComparison.OrdinalIgnoreCase) && link.Length > start.Length)
            ?[start.Length..];
    }
}
