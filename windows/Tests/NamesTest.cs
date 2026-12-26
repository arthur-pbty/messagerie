namespace Messagerie.Tests;

/// <summary>Le nom d'un fichier vient de l'ami, ou de quelqu'un qui a pris sa place.</summary>
public class NamesTest
{
    [Theory]
    [InlineData("photo.jpg", "photo.jpg")]
    [InlineData("Facture n°3 (été).pdf", "Facture n°3 (été).pdf")]
    // Il ne sort pas du dossier choisi.
    [InlineData(@"..\..\Démarrage\x.exe", "x.exe")]
    [InlineData("../../etc/passwd", "passwd")]
    [InlineData(@"C:\Windows\x.dll", "x.dll")]
    [InlineData("a:b*c?d\"e<f>g|h.txt", "a_b_c_d_e_f_g_h.txt")]
    [InlineData("ligne\r\nautre\0.txt", "ligne__autre_.txt")]
    // Windows les prendrait pour des appareils.
    [InlineData("CON", "_CON")]
    [InlineData("nul.txt", "_nul.txt")]
    [InlineData("com1.tar.gz", "_com1.tar.gz")]
    [InlineData("COM¹.txt", "_COM¹.txt")]
    [InlineData("conte.txt", "conte.txt")]
    // Il les retire en silence : le nom montré ne serait plus le bon.
    [InlineData("x.exe. . ", "x.exe")]
    [InlineData("  x.txt", "x.txt")]
    [InlineData("", "fichier")]
    [InlineData("..", "fichier")]
    [InlineData("///", "fichier")]
    public void AFileKeepsAHarmlessName(string told, string kept) => Assert.Equal(kept, Names.Safe(told));

    /// <summary>« facture‮fdp.exe » s'affiche « factureexe.pdf ».</summary>
    [Theory]
    [InlineData("facture\u202Efdp.exe", "facturefdp.exe")]
    [InlineData("a\u200Bb\u2066c\uFEFF.pdf", "abc.pdf")]
    public void NothingHidesInAName(string told, string shown)
    {
        Assert.Equal(shown, Names.Shown(told));
        Assert.Equal(shown, Names.Safe(told));
    }

    [Fact]
    public void ALongNameKeepsItsEnding()
    {
        var kept = Names.Safe(new string('é', 400) + ".jpeg");
        Assert.Equal(200, kept.Length);
        Assert.EndsWith("é.jpeg", kept);
        // Une fin démesurée n'en est pas une.
        Assert.Equal(200, Names.Safe("a." + new string('b', 400)).Length);
        // Un émoji ne se coupe pas en deux.
        var thumbs = string.Concat(Enumerable.Repeat("👍", 200));
        Assert.True(Whole(Names.Safe(thumbs + ".txt")));
        Assert.True(Whole(Names.Safe("a" + thumbs + ".txt")));
        // Coupé, il ne finit pas par une espace que Windows retirerait.
        Assert.Equal(199, Names.Safe(new string('a', 199) + " " + new string('b', 100)).Length);
    }

    private static bool Whole(string text) => !text.EnumerateRunes().Contains(System.Text.Rune.ReplacementChar);
}
