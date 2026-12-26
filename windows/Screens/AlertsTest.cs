using System.Diagnostics;
using Messagerie.Native;
using Messagerie.Tests;
using Microsoft.Win32;

namespace Messagerie.Screens;

/// <summary>« Me prévenir », avec les vraies notifications de Windows.</summary>
public sealed class AlertsTest : IDisposable
{
    private const string AtLaunch = @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Name = "Messagerie essai";

    private static string? Launched => Registry.GetValue(AtLaunch, Name, null) as string;

    public void Dispose()
    {
        using var all = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", writable: true)!;
        all.DeleteValue(Name, throwOnMissingValue: false);
    }

    [Fact]
    public async Task AFriendIsAnnouncedWindowClosed()
    {
        using var tom = new Computer();
        using var desk = await Talk.With(tom, name: "Tom");
        desk.Picture("prevenir-propose");
        desk.Click(Words.NotifyTurnOn);
        desk.See(Words.NotifyOn);
        Assert.EndsWith("Messagerie.exe\" --discret", Launched);
        desk.Shut();

        await tom.Says("le code du coffre");
        desk.Toast(Words.NewMessage);
        Desk.Screenshot("notification");
        // Windows garde les notifications en clair : jamais ce qui est écrit.
        Assert.False(desk.IsToasted("le code du coffre"));
        Desk.Point(desk.Toast("Tom"));
        desk.Reopened();
        desk.Until("la discussion", () => desk.Said("le code du coffre") ? desk : null);
        desk.Untoasted(Words.NewMessage);

        // Devant la fenêtre, rien.
        await tom.Says("encore");
        desk.Until("le message", () => desk.Said("encore") ? desk : null);
        Thread.Sleep(1000);
        Assert.False(desk.IsToasted(Words.NewMessage));

        // L'icône rouvre l'app, ou la quitte.
        desk.Shut();
        Desk.Point(desk.Icon());
        desk.Reopened();
        desk.Shut();
        desk.FromIcon(Words.Quit);
        desk.Over();

        // L'installateur la ferme, même si on ne l'a jamais vue.
        desk.Open(hidden: true);
        desk.Icon();
        using (var asked = desk.Launch("--quitter")) Assert.True(asked.WaitForExit(10_000));
        desk.Over();

        // Windows s'ouvre : l'app aussi, sans se montrer.
        desk.Open(hidden: true);
        await tom.Says("au réveil");
        desk.Toast(Words.NewMessage);
        Assert.True(desk.IsShut);
        using (var second = desk.Launch(hidden: true)) Assert.True(second.WaitForExit(10_000));
        Thread.Sleep(500);
        Assert.True(desk.IsShut);
        using (var third = desk.Launch()) Assert.True(third.WaitForExit(10_000));
        desk.Reopened();

        // Plus rien à prévenir : fermer la fenêtre ferme l'app.
        desk.Click(Words.Account);
        desk.Click(Words.NotifyTurnOff);
        desk.See(Words.NotifyHint);
        Assert.Null(Launched);
        desk.Close();
    }

    [Fact]
    public async Task ANotificationOpensAnAppThatIsClosed()
    {
        using var tom = new Computer();
        using var desk = await Talk.With(tom, name: "Tom");
        desk.Click(Words.NotifyTurnOn);
        desk.Shut();
        Assert.True(desk.LetsWindowsClose());
        await tom.Says("tu es là ?");
        desk.Toast(Words.NewMessage);
        desk.Relaunched(() => Desk.Point(desk.Toast("Tom")));
        desk.Until("la discussion", () => desk.Said("tu es là ?") ? desk : null);
    }

    [Fact]
    public async Task WindowsMayKeepItSilent()
    {
        using var tom = new Computer();
        using var desk = await Talk.With(tom, name: "Tom");
        // Un essai arrêté en route l'a peut-être laissé coupé.
        desk.Silence(false);
        desk.Front();
        desk.Click(Words.NotifyTurnOn);
        desk.Click(Words.Account);
        desk.See(Words.NotifyOn);
        desk.Picture("compte-prevenir");
        desk.Silence(true);
        try
        {
            // Il revient des réglages.
            desk.Front();
            desk.See(Words.NotifyBlocked);
            desk.Button(Words.NotifySettings);
            desk.Picture("compte-prevenir-coupe");
            desk.Shut();
            Desk.Point(desk.Icon());
            desk.Reopened();
        }
        finally
        {
            desk.Silence(false);
        }
        desk.Front();
        desk.See(Words.NotifyOn);
        desk.Click(Words.NotifyTurnOff);
        desk.See(Words.NotifyHint);
        desk.Close();
    }

    /// <summary>L'app désinstallée, le nom des amis ne reste pas dans Windows.</summary>
    [Fact]
    public async Task ForgottenItLeavesNothingInWindows()
    {
        using var tom = new Computer();
        using var desk = await Talk.With(tom, name: "Tom");
        desk.Click(Words.NotifyTurnOn);
        desk.Shut();
        await tom.Says("coucou");
        desk.Toast(Words.NewMessage);
        var kept = Kept();
        Assert.Contains("Tom", kept.Said);
        using (var asked = desk.Launch("--quitter")) Assert.True(asked.WaitForExit(10_000));
        desk.Over();
        Assert.Contains("Tom", Kept(kept.Id).Said);
        using (var asked = desk.Launch("--oublier")) Assert.True(asked.WaitForExit(10_000));
        Assert.DoesNotContain("Tom", Kept(kept.Id).Said);
        Assert.Null(Launched);
    }

    /// <summary>Ce que Windows garde des notifications de l'app, demandé à lui.</summary>
    private static (string Id, string Said) Kept(string? id = null)
    {
        const string All = @"Software\Classes\AppUserModelId";
        if (id == null)
        {
            var exe = Environment.GetEnvironmentVariable("MESSAGERIE_APP")!.Replace('\\', '.');
            using var app = Registry.CurrentUser.OpenSubKey($@"{All}\{exe}")!;
            id = (string)app.GetValue(app.GetValueNames().Single())!;
        }
        var ask = "[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime];"
            + $"[Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('{id}') | ForEach-Object {{ $_.Content.InnerText }}";
        using var shell = Process.Start(new ProcessStartInfo("powershell.exe", ["-NoProfile", "-Command", ask])
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        })!;
        var said = shell.StandardOutput.ReadToEnd();
        shell.WaitForExit();
        return (id, said);
    }

    [Fact]
    public async Task ACallRingsWindowClosed()
    {
        using var tom = new Computer();
        using var desk = await Talk.With(tom, name: "Tom", with: CallsTest.Pretend);
        var id = tom.Id();
        tom.Do(session => session.Calls.Media = new FakeMedia(session.Calls));
        desk.Click(Words.NotifyTurnOn);

        // Fermer la fenêtre raccroche.
        desk.Click(Words.CallAudio);
        tom.Until("ça sonne", session => session.Calls.Now?.Stage == Stage.Ringing);
        desk.Shut();
        tom.Until("raccroché", session => session.Calls.Now?.Stage != Stage.Ringing);
        tom.Do(session => session.Calls.Dismiss());
        tom.Until("la ligne libre", session => session.Calls.Now == null);

        // Fermer la fenêtre pendant que ça sonne n'est pas refuser : Windows prend la suite.
        using (var second = desk.Launch()) Assert.True(second.WaitForExit(10_000));
        desk.Reopened();
        tom.Do(session => session.Calls.Start(id, false));
        desk.See(Words.CallDecline);
        desk.Shut();
        desk.Toast(Words.CallDecline);
        desk.Until("la sonnerie de Windows", () => Unplugged.Loudness() > 0.01 ? desk : null);

        // Il renonce : plus rien ne sonne.
        tom.Do(session => session.Calls.HangUp());
        desk.Untoasted(Words.CallDecline);
        desk.Toast("Appel manqué");
        tom.Do(session => session.Calls.Dismiss());
        tom.Until("la ligne libre", session => session.Calls.Now == null);

        tom.Do(session => session.Calls.Start(id, false));
        desk.Toast(Words.CallIncoming("Tom", false));
        desk.Until("la sonnerie de Windows", () => Unplugged.Loudness() > 0.01 ? desk : null);
        Desk.Screenshot("appel-notification");
        Desk.Point(desk.Toast(Words.CallDecline));
        tom.Until("refusé", session => session.Calls.Now?.Reason == Reason.Declined);
        desk.Untoasted(Words.CallDecline);
        Assert.True(desk.IsShut);
        tom.Do(session => session.Calls.Dismiss());
        tom.Until("la ligne libre", session => session.Calls.Now == null);

        tom.Do(session => session.Calls.Start(id, false));
        Desk.Point(desk.Toast(Words.CallAnswer));
        desk.Reopened();
        // Il a répondu. Tom n'a pas de vrai son : l'appel ne peut pas aller plus loin.
        desk.See("L'appel n'a pas pu passer");
        desk.Untoasted(Words.CallDecline);
    }
}
