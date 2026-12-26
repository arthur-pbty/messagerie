using FlaUI.Core.WindowsAPI;
using Messagerie.Native;
using Messagerie.Tests;
using Microsoft.Win32;

namespace Messagerie.Screens;

/// <summary>Les réglages de Windows que l'app doit suivre.</summary>
public class ComfortTest
{
    [Fact]
    public async Task Dark()
    {
        using var friend = new Computer();
        using var dark = new Setting(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 0);
        using var desk = await Talk.With(friend, ["Coucou, regarde https://arthurp.fr/photos"]);
        desk.Write(Words.Write, "Très joli");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See("Très joli");
        desk.Until("le papier sombre", () => desk.Captured(across: 0.6, down: 0.4).GetBrightness() < 0.3 ? desk : null);
        desk.Picture("sombre-discussion");
        desk.Click(Words.Card);
        desk.Click(Words.FriendRemove("Paul"));
        desk.See(Words.FriendRemoveTitle("Paul"));
        desk.Picture("sombre-question");
    }

    /// <summary>Le texte agrandi au plus grand, dans une petite fenêtre : tout reste à portée.</summary>
    [Fact]
    public async Task HugeText()
    {
        using var friend = new Computer();
        using var huge = new Setting(@"Software\Microsoft\Accessibility", "TextScaleFactor", 225);
        using var desk = await Talk.With(friend, ["Coucou, tu viens demain ?"]);
        desk.Picture("grand-discussion");
        desk.Inside();
        Assert.False(desk.Button(Words.Send).IsOffscreen);
        desk.Resize(400, 640);
        desk.Until("la flèche de retour", () => desk.Button(Words.Back) is { IsOffscreen: false } back ? back : null);
        desk.Picture("grand-etroite");
        desk.Inside();
        desk.Write(Words.Write, "Oui");
        desk.Click(Words.Send);
        desk.OnScreen("Oui");
        desk.Click(Words.Back);
        desk.See(Words.Add);
        desk.Picture("grand-liste");
        desk.Inside();
        desk.Click(Words.Account);
        desk.See(Words.AccountCurrent);
        desk.Picture("grand-compte");
        desk.Inside();
    }
}

/// <summary>Un réglage de Windows, remis comme avant à la fin.</summary>
internal sealed class Setting : IDisposable
{
    private readonly RegistryKey key;
    private readonly string name;
    private readonly object? before;

    public Setting(string path, string name, int value)
    {
        key = Registry.CurrentUser.CreateSubKey(path);
        this.name = name;
        before = key.GetValue(name);
        key.SetValue(name, value, RegistryValueKind.DWord);
    }

    public void Dispose()
    {
        if (before == null) key.DeleteValue(name);
        else key.SetValue(name, before);
        key.Dispose();
    }
}
