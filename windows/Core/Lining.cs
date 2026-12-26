using System.Globalization;
using System.Text;

namespace Messagerie;

/// <summary>
/// La doublure de l'enveloppe, comme celles qui cachent le contenu d'une lettre. Elle est
/// dessinée à partir de l'ID : chaque caractère donne une colonne de cinq carreaux, un par
/// bit. Deux personnes du même nom n'ont pas la même.
/// </summary>
public static class Lining
{
    /// <summary>Le même que dans crates/proto/src/code.rs.</summary>
    private const string Alphabet = "23456789ABCDEFGHJKMNPQRSTVWXYZ";
    public const int Rows = 5;
    public const int Columns = 8;
    public const int Size = 24;
    public const int Width = Columns * Size;
    public const int Height = Rows * Size;

    /// <summary>Quand il n'y a pas encore de compte.</summary>
    public const string ExampleId = "K7Q4-9MTX";

    /// <summary>L'orientation de chaque carreau, colonne par colonne.</summary>
    public static bool[] Tiles(string id) =>
    [
        .. from letter in id.Replace("-", "")
           let value = Alphabet.IndexOf(letter)
           from bit in Enumerable.Range(0, Rows)
           select (value >> bit & 1) == 1,
    ];

    /// <summary>
    /// Des arcs autour de deux coins opposés, qui se raccordent d'un carreau à l'autre. En
    /// langage de tracé, celui de SVG et de XAML. `copies` : combien de fois en largeur et en
    /// hauteur, à partir de `left`.
    /// </summary>
    public static string Draw(bool[] tiles, int across = 1, int down = 1, double left = 0)
    {
        var path = new StringBuilder();
        for (var copy = 0; copy < across * down; copy++)
        {
            for (var index = 0; index < tiles.Length; index++)
            {
                var x = left + copy % across * Width + index / Rows * Size;
                double y = copy / across * Height + index % Rows * Size;
                foreach (var r in (int[])[Size / 3, 2 * Size / 3])
                {
                    var (far, low) = (x + Size, y + Size);
                    path.Append(tiles[index]
                        ? string.Create(CultureInfo.InvariantCulture, $"M{x + r},{y}A{r},{r} 0 0 1 {x},{y + r}M{far},{low - r}A{r},{r} 0 0 0 {far - r},{low}")
                        : string.Create(CultureInfo.InvariantCulture, $"M{far - r},{y}A{r},{r} 0 0 0 {far},{y + r}M{x},{low - r}A{r},{r} 0 0 1 {x + r},{low}"));
                }
            }
        }
        return path.ToString();
    }
}
