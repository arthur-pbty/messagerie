using System.Globalization;
using System.Text;

namespace Messagerie;

public static class Emojis
{
    /// <summary>Proposés pour réagir, les mêmes partout.</summary>
    public static readonly string[] Usual = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

    /// <summary>Un chiffre dans son carré n'est pas un symbole, mais ceci oui.</summary>
    private const int Keycap = 0x20E3;

    /// <summary>Un emoji, et un seul. Le moteur vérifie aussi, à sa façon.</summary>
    public static bool IsOne(string text) =>
        text.Length > 0 && StringInfo.GetNextTextElementLength(text) == text.Length &&
        text.EnumerateRunes().Any(one =>
            one.Value == Keycap || Rune.GetUnicodeCategory(one) is UnicodeCategory.OtherSymbol or UnicodeCategory.ModifierSymbol);
}
