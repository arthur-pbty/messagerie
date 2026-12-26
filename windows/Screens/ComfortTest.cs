using System.Drawing;
using System.Runtime.InteropServices;
using FlaUI.Core.WindowsAPI;
using Messagerie.Native;
using Messagerie.Tests;
using Microsoft.Win32;

namespace Messagerie.Screens;

/// <summary>Les réglages de Windows que l'app doit suivre.</summary>
public class ComfortTest
{
    /// <summary>Une photo, un fichier et un vocal de Paul, puis le micro ouvert. Deux images.</summary>
    private static async Task Everything(Desk desk, Computer friend, string name)
    {
        var (_, answers) = friend.Talk(friend.Id());
        await FilesTest.Sends(friend, answers, "mer.jpg", FilesTest.Picture(400, 300), FilesTest.Asset("mer.jpg"), "La mer");
        desk.See("La mer");
        await FilesTest.Sends(friend, answers, "Recette de la tarte.pdf", new FileKind.Other(), new byte[2_000]);
        await VoicesTest.Says(friend, answers, VoicesTest.Site, 3);
        desk.Click(Words.VoiceRecord);
        VoicesTest.Speak(desk, 1);
        desk.Picture($"{name}-enregistrement");
        desk.Inside();
        desk.Click(Words.Send);
        // Le nôtre, puis celui de Paul.
        desk.Until("deux vocaux", () => desk.All(Words.SoundPlay).Length == 2 ? desk : null);
        desk.Picture($"{name}-fichiers");
        desk.Inside();
    }

    /// <summary>Les réglages du compte, avec une durée choisie. Une image.</summary>
    private static void Settings(Desk desk, string name)
    {
        desk.Click(Words.Account);
        desk.Pick("7\u00A0jours");
        desk.See(Words.Presence).Focus();
        foreach (var next in new[] { "7\u00A0jours", Words.Apply })
        {
            Desk.Press(VirtualKeyShort.TAB);
            desk.Until($"le clavier sur {next}", () => desk.Focused == next ? desk : null);
        }
        desk.OnScreen(Words.Apply);
        desk.Picture($"{name}-reglages");
        desk.Inside();
        desk.Click(Words.Back);
    }

    /// <summary>Un appel, de la sonnerie à la visio, dans une petite fenêtre puis en grand.</summary>
    private static async Task Calls(string name)
    {
        var (lea, paul) = await Talk.Both(CallsTest.Pretend);
        using var hers = lea;
        using var his = paul;
        void Look(Desk desk, string what)
        {
            desk.Front();
            desk.Inside();
            desk.Picture($"{name}-{what}");
        }
        paul.Resize(400, 640);
        lea.Click(Words.CallVideo);
        paul.See("Léa t'appelle en visio");
        Look(paul, "appel-entrant");
        paul.Click(Words.CallWithoutCamera);
        paul.See("Image de Léa");
        CallsTest.Talking(lea);
        paul.Click(Words.CallMute);
        lea.See("Paul a coupé son micro");
        Look(lea, "appel");
        Look(paul, "appel-visio");
        paul.Click(Words.CallFold);
        paul.See(Words.CallWith("Léa"));
        Look(paul, "appel-replie");
        lea.Click(Words.CallHangUp);
        lea.See("Appel terminé");
        Look(lea, "appel-fini");
    }

    [Fact]
    public async Task DarkCalls()
    {
        using var dark = new Setting(Setting.Colors, "AppsUseLightTheme", 0);
        await Calls("sombre");
    }

    [Fact]
    public async Task HugeCalls()
    {
        using var huge = new Setting(Setting.Letters, "TextScaleFactor", 225);
        await Calls("grand");
    }

    [Fact]
    public async Task HighContrastCalls()
    {
        using var contrast = new Contrast();
        await Calls("contraste");
    }

    [Fact]
    public async Task Dark()
    {
        using var friend = new Computer();
        using var dark = new Setting(Setting.Colors, "AppsUseLightTheme", 0);
        using var desk = await Talk.With(friend, ["Coucou, regarde https://arthurp.fr/photos"]);
        desk.Write(Words.Write, "Très joli");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See("Très joli");
        desk.Until("le papier sombre", () => desk.Captured(across: 0.6, down: 0.4).GetBrightness() < 0.3 ? desk : null);
        desk.Picture("sombre-discussion");
        await Everything(desk, friend, "sombre");
        Settings(desk, "sombre");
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
        using var huge = new Setting(Setting.Letters, "TextScaleFactor", 225);
        using var desk = await Talk.With(friend, ["Coucou, tu viens demain ?"]);
        desk.Picture("grand-discussion");
        desk.Inside();
        Assert.False(desk.Button(Words.VoiceRecord).IsOffscreen);
        desk.Resize(400, 640);
        desk.Until("la flèche de retour", () => desk.Button(Words.Back) is { IsOffscreen: false } back ? back : null);
        desk.Picture("grand-etroite");
        desk.Inside();
        desk.Write(Words.Write, "Oui");
        desk.Click(Words.Send);
        desk.OnScreen("Oui");
        await Everything(desk, friend, "grand");
        desk.Click(Words.Back);
        desk.See(Words.Add);
        desk.Picture("grand-liste");
        desk.Inside();
        desk.Click(Words.Account);
        desk.See(Words.AccountCurrent);
        desk.Picture("grand-compte");
        desk.Inside();
        desk.Click(Words.Back);
        Settings(desk, "grand");
    }

    /// <summary>Un thème de contraste : l'app prend ses couleurs, et tout ce qui se lisait se lit encore.</summary>
    [Fact]
    public async Task HighContrast()
    {
        using var friend = new Computer();
        using var contrast = new Contrast();
        using var desk = await Talk.With(friend, ["Coucou, regarde https://arthurp.fr/photos"]);
        desk.Write(Words.Write, "Très joli");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See("Très joli");
        desk.Picture("contraste-discussion");
        await Everything(desk, friend, "contraste");
        desk.Write(Words.Write, "Encore");
        Assert.Equal(Contrast.Paper, desk.Captured(across: 0.6, down: 0.4));
        // Windows ne colle pas de papier derrière le texte des boutons.
        var (send, room) = (desk.Button(Words.Send).BoundingRectangle, desk.Window.BoundingRectangle);
        var (across, down) = ((send.Left + send.Width / 2.0 - 20 - room.Left) / room.Width, (send.Top + send.Height / 2.0 - 10 - room.Top) / room.Height);
        desk.Until("la couleur du bouton", () => desk.Captured(across, down) == Contrast.Link ? desk : null);
        Settings(desk, "contraste");
        desk.Click(Words.Card);
        desk.Click(Words.FriendRemove("Paul"));
        desk.See(Words.FriendRemoveTitle("Paul"));
        desk.Picture("contraste-question");
        desk.Answer(Words.FriendRemoveTitle("Paul"), Words.Cancel);
        contrast.Dispose();
        desk.Picture("contraste-eteint");
    }
}

/// <summary>Le contraste élevé de Windows, avec ses couleurs d'origine, éteint à la fin.</summary>
internal sealed partial class Contrast : IDisposable
{
    private const uint Get = 0x42;
    private const uint Set = 0x43;
    private const uint Tell = 3;
    private const uint On = 1;

    [StructLayout(LayoutKind.Sequential)]
    private struct State
    {
        public uint Size;
        public uint Flags;
        public nint Scheme;
    }

    [LibraryImport("user32.dll", EntryPoint = "SystemParametersInfoW", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SystemParametersInfo(uint action, uint size, ref State state, uint tell);

    [LibraryImport("user32.dll")]
    private static partial int GetSysColor(int which);

    public static Color Paper => ColorTranslator.FromWin32(GetSysColor(5));

    public static Color Link => ColorTranslator.FromWin32(GetSysColor(26));

    public Contrast() => Switch(On);

    /// <summary>L'éteint, s'il était resté allumé.</summary>
    public static void Off()
    {
        var state = new State { Size = (uint)Marshal.SizeOf<State>() };
        Assert.True(SystemParametersInfo(Get, state.Size, ref state, 0), $"erreur {Marshal.GetLastWin32Error()}");
        if ((state.Flags & On) != 0) Switch(0);
    }

    public void Dispose() => Switch(0);

    private static void Switch(uint on)
    {
        var scheme = Marshal.StringToHGlobalUni("High Contrast Black");
        var state = new State { Size = (uint)Marshal.SizeOf<State>(), Flags = on | 0x7E, Scheme = scheme };
        Assert.True(SystemParametersInfo(Set, state.Size, ref state, Tell), $"erreur {Marshal.GetLastWin32Error()}");
        Marshal.FreeHGlobal(scheme);
        // Windows repeint tout.
        Thread.Sleep(2000);
    }
}

/// <summary>Un réglage de Windows, remis comme avant à la fin.</summary>
internal sealed class Setting : IDisposable
{
    public const string Letters = @"Software\Microsoft\Accessibility";
    public const string Colors = @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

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

/// <summary>Les réglages d'origine, avant tout essai : une série arrêtée en route laisse les siens.</summary>
public sealed class Usual
{
    public Usual()
    {
        using var letters = Registry.CurrentUser.CreateSubKey(Setting.Letters);
        letters.DeleteValue("TextScaleFactor", throwOnMissingValue: false);
        using var colors = Registry.CurrentUser.CreateSubKey(Setting.Colors);
        colors.SetValue("AppsUseLightTheme", 1, RegistryValueKind.DWord);
        Contrast.Off();
    }
}
