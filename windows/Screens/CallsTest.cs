using System.Text.RegularExpressions;
using FlaUI.Core.Definitions;
using FlaUI.Core.WindowsAPI;
using Messagerie.Native;
using Messagerie.Tests;
using File = System.IO.File;

namespace Messagerie.Screens;

/// <summary>Les appels. Le plus souvent entre deux apps ouvertes côte à côte, avec un son et une image de synthèse.</summary>
public sealed partial class CallsTest
{
    internal static readonly (string, string) Pretend = ("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--use-fake-device-for-media-stream=device-count=3");

    [GeneratedRegex("^[0-9]+:[0-5][0-9]$")]
    private static partial Regex Clock { get; }

    /// <summary>La durée de l'appel avance : ils se parlent.</summary>
    internal static void Talking(Desk desk) => desk.Until("la durée", () => desk.Texts().Any(one => Clock.IsMatch(one)) ? desk : null);

    internal static void Loud(Desk desk) => desk.Until("du son", () => Unplugged.Loudness() > 0.01 ? desk : null);

    /// <summary>Plus rien ne sonne : la sonnerie se tait moins de deux secondes entre deux fois.</summary>
    private static void Quiet(Desk desk) => desk.Until("le silence", () =>
        Enumerable.Range(0, 60).All(_ =>
        {
            Thread.Sleep(50);
            return Unplugged.Loudness() < 0.001;
        }) ? desk : null);

    private static void Picture(Desk desk, string name)
    {
        desk.Front();
        desk.Picture(name);
    }

    /// <summary>L'image de l'ami bouge au milieu de la fenêtre.</summary>
    internal static void Moves(Desk desk)
    {
        desk.Front();
        desk.Until("une image qui bouge", () =>
        {
            var seen = Enumerable.Range(0, 5).Select(_ =>
            {
                Thread.Sleep(150);
                // Au milieu, et dans les coins : chaque caméra de synthèse a son dessin.
                return string.Join(",", Enumerable.Range(0, 9).Select(one => desk.Seen(desk.Window, 0.3 + one * 0.05, 0.5).ToArgb())
                    .Concat([desk.Seen(desk.Window, 0.03, 0.83).ToArgb(), desk.Seen(desk.Window, 0.96, 0.83).ToArgb()]));
            });
            return seen.Distinct().Count() > 1 ? desk : null;
        });
    }

    /// <summary>Paul n'a pas d'écran : il appelle, ou répond, sans vrai son.</summary>
    private static void Plug(Computer friend) => friend.Do(session => session.Calls.Media = new FakeMedia(session.Calls));

    private static void Rings(Computer friend, string id, bool video)
    {
        friend.Do(session => session.Calls.Start(id, video));
        friend.Until("ça sonne", session => session.Calls.Now?.Stage == Stage.Calling);
    }

    [Fact]
    public async Task TheyCallEachOther()
    {
        var (lea, paul) = await Talk.Both(Pretend);
        using var hers = lea;
        using var his = paul;

        lea.Click(Words.CallAudio);
        lea.See("Appel…");
        paul.See("Léa t'appelle");
        Loud(paul);
        Assert.Null(paul.Find(Words.CallWithoutCamera));
        Picture(lea, "appel-sonne");
        Picture(paul, "appel-entrant");
        paul.Click(Words.CallAnswer);
        Talking(lea);
        Talking(paul);
        Loud(paul);
        Picture(lea, "appel-audio");

        lea.Click(Words.CallMute);
        paul.See("Léa a coupé son micro");
        lea.Click(Words.CallUnmute);
        paul.Gone("Léa a coupé son micro");

        // La caméra s'allume en route.
        lea.Click(Words.CallCameraOn);
        lea.See(Words.CallSelf);
        paul.See("Image de Léa");
        Moves(paul);
        Picture(paul, "visio-recue");
        Picture(lea, "visio-envoyee");
        // La deuxième caméra de synthèse filme dans un format que personne n'envoie : on va à la suivante.
        foreach (var _ in new[] { 1, 2 })
        {
            lea.Click(Words.CallTurn);
            Thread.Sleep(1_000);
            lea.See(Words.CallSelf);
            Assert.Null(lea.Find(Words.CallTrouble(CallProblem.Camera)));
        }
        Moves(paul);

        // Écrire sans raccrocher.
        paul.Click(Words.CallFold);
        paul.See(Words.CallWith("Léa"));
        paul.Gone("Image de Léa");
        Assert.False(paul.Button(Words.CallAudio).IsEnabled);
        Assert.False(paul.Button(Words.VoiceRecord).IsEnabled);
        paul.Front();
        paul.Write(Words.Write, "Je te vois");
        Desk.Press(VirtualKeyShort.ENTER);
        paul.Until("le message", () => paul.Said("Je te vois") ? paul : null);
        Picture(paul, "appel-replie");
        Talking(paul);
        paul.Click(Words.CallOpen);
        paul.See("Image de Léa");

        lea.Click(Words.CallHangUp);
        lea.See("Appel terminé");
        paul.See("Appel terminé");
        lea.Until("la ligne de l'appel", () => lea.Texts().Any(one => one.StartsWith("Appel, ")) ? lea : null);
        // Répondu : rien à rappeler.
        Assert.Null(lea.Find(Words.CallAgain));
        lea.Until("de nouveau libre", () => lea.Button(Words.CallAudio).IsEnabled ? lea : null);
    }

    [Fact]
    public async Task AVideoCallAndAPageThatStops()
    {
        var (lea, paul) = await Talk.Both(Pretend);
        using var hers = lea;
        using var his = paul;

        lea.Click(Words.CallVideo);
        lea.See(Words.CallSelf);
        paul.See("Léa t'appelle en visio");
        Picture(paul, "visio-entrante");
        paul.Click(Words.CallWithoutCamera);
        paul.See("Image de Léa");
        Talking(lea);
        Assert.Null(lea.Find("Image de Paul"));
        paul.Click(Words.CallCameraOn);
        lea.See("Image de Paul");
        Moves(lea);
        Picture(lea, "visio");
        lea.Click(Words.CallCameraOff);
        paul.Gone("Image de Léa");

        // Le programme de l'image s'arrête d'un coup chez Paul : l'app reste, et il peut rappeler.
        paul.StopCallPage();
        paul.Until("la fin", () => paul.Find("Appel terminé") ?? paul.Find("L'appel a été coupé") ?? paul.Find("L'appel n'a pas pu passer"));
        lea.Until("la fin", () => lea.Find("Appel terminé") ?? lea.Find("L'appel a été coupé"));
        paul.Until("de nouveau libre", () => paul.Button(Words.CallAudio).IsEnabled ? paul : null);
        lea.Until("de nouveau libre", () => lea.Button(Words.CallAudio).IsEnabled ? lea : null);
        paul.Click(Words.CallAudio);
        lea.See("Paul t'appelle");
        lea.Click(Words.CallAnswer);
        Talking(paul);

        // La fenêtre fermée raccroche.
        lea.Close();
        paul.See("Appel terminé");
    }

    /// <summary>Le micro est à l'appel, et rien ne joue par-dessus : l'ami l'entendrait.</summary>
    [Fact]
    public async Task AVoiceNeverRunsUnderACall()
    {
        var (lea, paul) = await Talk.Both(Pretend);
        using var hers = lea;
        using var his = paul;

        lea.Click(Words.CallAudio);
        paul.See("Léa t'appelle");
        paul.Front();
        Desk.Press(VirtualKeyShort.ESCAPE);
        // Il la fait taire, commence un vocal, puis répond.
        paul.Click(Words.VoiceRecord);
        VoicesTest.Speak(paul, 1);
        paul.Click(Words.CallAnswer);
        Talking(paul);
        paul.Until("le vocal arrêté", () => Desk.Hears ? null : paul);

        // L'appel cache la discussion : ce qui arrive n'est pas lu.
        lea.Click(Words.CallFold);
        lea.Front();
        lea.Write(Words.Write, "Tu vois ça ?");
        Desk.Press(VirtualKeyShort.ENTER);
        lea.Until("le message", () => lea.Said("Tu vois ça ?") ? lea : null);
        paul.Front();
        Thread.Sleep(2_000);
        Assert.Null(lea.Find(Words.Read));
        paul.Click(Words.CallFold);
        lea.See(Words.Read);

        paul.See(Words.VoiceStopped);
        paul.Click(Words.Send);
        paul.Until("un vocal muet", () => paul.Find(Words.SoundPlay) is { IsEnabled: false } ? paul : null);
        lea.Click(Words.CallHangUp);
        paul.See("Appel terminé");
        paul.Until("un vocal à écouter", () => paul.Find(Words.SoundPlay) is { IsEnabled: true } ? paul : null);

        // Celui qu'on commence aussitôt n'est pas coupé quand la phrase de fin s'en va.
        paul.Click(Words.VoiceRecord);
        VoicesTest.Speak(paul, 1);
        paul.Gone("Appel terminé");
        VoicesTest.Speak(paul, 6);
        Assert.True(Desk.Hears);
    }

    /// <summary>Le programme de l'image s'arrête pendant qu'on lui parle : l'app reste ouverte.</summary>
    [Fact]
    public async Task APageThatStopsWhileItIsToldThings()
    {
        var (lea, paul) = await Talk.Both(Pretend);
        using var hers = lea;
        using var his = paul;
        lea.Click(Words.CallAudio);
        paul.See("Léa t'appelle");
        paul.Click(Words.CallAnswer);
        Talking(paul);
        var micro = paul.Button(Words.CallMute);
        using var enough = new CancellationTokenSource();
        var busy = Task.Run(() =>
        {
            while (!enough.IsCancellationRequested)
            {
                try
                {
                    micro.Patterns.Invoke.Pattern.Invoke();
                }
                catch (Exception)
                {
                    // Le bouton est parti avec l'appel.
                    return;
                }
            }
        }, TestContext.Current.CancellationToken);
        paul.StopCallPage();
        paul.Until("la fin", () => paul.Find("Appel terminé") ?? paul.Find("L'appel a été coupé") ?? paul.Find("L'appel n'a pas pu passer"));
        await enough.CancelAsync();
        await busy;
        Assert.False(paul.IsOver);
        paul.Until("de nouveau libre", () => paul.Button(Words.CallAudio).IsEnabled ? paul : null);
    }

    /// <summary>Un appel d'avant, arrêté d'un coup, a pu laisser des traces.</summary>
    [Fact]
    public async Task WhatACallLeftIsErasedAtTheStart()
    {
        var me = new Computer();
        await me.SignUp("Léa");
        me.Do(session => session.Close());
        var left = Path.Combine(me.Dir, "appel", "panne", "memoire.dmp");
        Directory.CreateDirectory(Path.GetDirectoryName(left)!);
        await File.WriteAllTextAsync(left, "", TestContext.Current.CancellationToken);
        using var desk = new Desk(me.Dir);
        desk.See(Words.Add);
        desk.Until("les traces effacées", () => File.Exists(left) ? null : desk);
    }

    [Fact]
    public async Task ACallComesOverEverything()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Tu es là ?"]);
        var id = friend.Id();
        Plug(friend);

        // Une question ouverte se ferme : l'appel serait caché derrière.
        desk.Act("Tu es là ?", Words.Delete);
        desk.See(Words.DeleteMessageTitle);
        Rings(friend, id, video: true);
        desk.See("Paul t'appelle en visio");
        desk.Gone(Words.DeleteMessageTitle);
        Assert.True(desk.Said("Tu es là ?"));

        // Échap fait taire la sonnerie, sans refuser ni quitter la discussion.
        Loud(desk);
        Desk.Press(VirtualKeyShort.ESCAPE);
        Quiet(desk);
        desk.See("Paul t'appelle en visio");
        desk.See(Words.Messages);
        desk.Click(Words.CallDecline);
        desk.Gone("Paul t'appelle en visio");
        friend.Until("refusé", session => session.Calls.Now is null or { Stage: Stage.Over });
        desk.See("Visio refusée");
        desk.Picture("appel-refuse");

        // Un vocal qu'on enregistre s'arrête, et reste à envoyer.
        friend.Do(session => session.Calls.Dismiss());
        friend.Until("libre", session => session.Calls.Now == null);
        desk.Click(Words.VoiceRecord);
        VoicesTest.Speak(desk, 1);
        Rings(friend, id, video: false);
        desk.See("Paul t'appelle");
        desk.Until("le micro rendu", () => Desk.Hears ? null : desk);
        friend.Do(session => session.Calls.HangUp());
        desk.See("Appel manqué");
        desk.See(Words.Send);
        desk.Gone("Paul t'appelle");
        desk.Picture("appel-manque");

        // « Rappeler ».
        friend.Do(session => session.Calls.Dismiss());
        friend.Until("libre", session => session.Calls.Now == null);
        Desk.Click(desk.All(Words.CallAgain).Last(one => one.ControlType == ControlType.Button));
        friend.Until("Léa rappelle", session => session.Calls.Now is { Stage: Stage.Ringing, Video: false });
        friend.Do(session => session.Calls.Decline());
        desk.See("Pas de réponse");
        desk.Picture("appel-sans-reponse");
    }

    /// <summary>Réduite, elle reçoit l'appel, et il est là quand on y revient.</summary>
    [Fact]
    public async Task ACallReachesAMinimizedApp()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        Plug(friend);
        desk.Window.Patterns.Window.Pattern.SetWindowVisualState(WindowVisualState.Minimized);
        await Task.Delay(500, TestContext.Current.CancellationToken);
        Rings(friend, friend.Id(), video: false);
        desk.See("Paul t'appelle");
        desk.Window.Patterns.Window.Pattern.SetWindowVisualState(WindowVisualState.Normal);
        desk.Front();
        desk.OnScreen("Paul t'appelle");
        friend.Do(session => session.Calls.HangUp());
        desk.Gone("Paul t'appelle");
    }

    /// <summary>Le vrai micro : pris pendant l'appel, rendu dès la fin.</summary>
    [Fact]
    public async Task TheMicrophoneIsGivenBack()
    {
        var (lea, paul) = await Talk.Both();
        using var hers = lea;
        using var his = paul;
        lea.Click(Words.CallAudio);
        paul.Click(Words.CallAnswer);
        Talking(lea);
        Assert.True(Desk.HearsInCall);
        lea.Click(Words.CallHangUp);
        lea.See("Appel terminé");
        lea.Until("le micro rendu", () => Desk.HearsInCall ? null : lea);
    }

    [Fact]
    public async Task WithoutTheMicrophoneItSaysWhy()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        Plug(friend);
        using (new Forbidden())
        {
            desk.Front();
            desk.Click(Words.CallAudio);
            desk.See(Words.MicrophoneRefused);
            desk.Button(Words.MicrophoneSettings);
            desk.Picture("appel-micro-refuse");
            desk.Click(Words.Close);
            desk.Gone(Words.MicrophoneRefused);

            // En répondant aussi, et l'appel sonne encore.
            Rings(friend, friend.Id(), video: false);
            desk.Click(Words.CallAnswer);
            desk.See(Words.MicrophoneRefused);
            desk.Picture("reponse-micro-refuse");
        }
        desk.Click(Words.CallDecline);
        desk.Gone("Paul t'appelle");
    }

    [Fact]
    public async Task WithoutWebView2ItSaysSo()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, with: ("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", @"C:\absent"));
        Plug(friend);
        foreach (var _ in new[] { 1, 2 })
        {
            desk.Click(Words.CallAudio);
            desk.See("L'appel n'a pas pu passer");
            desk.Click(Words.Close);
            desk.Gone("L'appel n'a pas pu passer");
        }
    }

    [Fact]
    public async Task ItFitsASmallWindowAndTheKeyboard()
    {
        var (lea, paul) = await Talk.Both(Pretend);
        using var hers = lea;
        using var his = paul;
        lea.Resize(400, 480);
        paul.Resize(400, 480);
        lea.Click(Words.CallVideo);
        paul.See("Léa t'appelle en visio");
        paul.Inside();
        Picture(paul, "petit-entrant");

        // Tab mène à « Répondre », Entrée répond.
        paul.Backwards(() => paul.Focused == Words.CallAnswer);
        Desk.Press(VirtualKeyShort.ENTER);
        lea.See("Image de Paul");
        Talking(lea);
        lea.Inside();
        Picture(lea, "petit-visio");

        // Échap mène à la discussion sans raccrocher, puis Entrée ramène à l'appel.
        Desk.Press(VirtualKeyShort.ESCAPE);
        lea.See(Words.CallWith("Paul"));
        lea.Inside();
        Picture(lea, "petit-replie");
        lea.Button(Words.CallOpen).Focus();
        Desk.Press(VirtualKeyShort.ENTER);
        lea.See("Image de Paul");
        lea.Button(Words.CallHangUp).Focus();
        Desk.Press(VirtualKeyShort.SPACE);
        lea.See("Appel terminé");
        paul.See("Appel terminé");
    }
}
