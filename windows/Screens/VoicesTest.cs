using FlaUI.Core.AutomationElements;
using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;
using Messagerie.Native;
using Messagerie.Tests;
using File = System.IO.File;

namespace Messagerie.Screens;

/// <summary>Les messages vocaux. Le micro de cette machine n'entend que du silence.</summary>
public sealed class VoicesTest
{
    internal static byte[] Site => FilesTest.Asset("vocal.webm");

    internal static async Task Says(Computer friend, Composer answers, byte[] sound, uint seconds)
    {
        var bars = Enumerable.Range(0, Voice.Bars).Select(one => one * 5).ToArray();
        Assert.Null(await friend.Do(session => answers.Speak(new(
            Words.VoiceRecord, session,
            async engine => new(await Chosen.Keep(engine, "vocal.webm", new FileKind.Voice(seconds, bars), new MemoryStream(sound)))))));
    }

    /// <summary>Les vocaux reçus par Paul, entiers.</summary>
    private static async Task<(Native.Message Message, FileKind.Voice Voice, byte[] Bytes)> Heard(Computer friend, Discussion his, int place = 0)
    {
        Native.Message[] All() =>
            [.. his.Messages.Select(one => one.Message).Where(one => one is { FromMe: false, Seq: not null, Content: Content.File })];
        var id = friend.Id();
        friend.Until("le vocal", _ => All().Length > place);
        var message = friend.Get(_ => All()[place]);
        var shelved = friend.Get(session => new Shelved(session, id, message));
        Assert.True(await friend.Do(_ => shelved.Load()), friend.Get(_ => shelved.Failure));
        Assert.Equal("vocal.m4a", shelved.File.Name);
        using var contents = friend.Get(_ => shelved.Open())!;
        return (message, Assert.IsType<FileKind.Voice>(shelved.File.Kind), contents.Read(0, (int)contents.Size()));
    }

    /// <summary>La durée qui avance, au bout de `seconds`.</summary>
    internal static void Speak(Desk desk, int seconds) => desk.Until(
        "l'enregistrement qui avance",
        () => Enumerable.Range(seconds, 9).Any(one => desk.Find($"{Words.VoiceRecording}, 0:0{one}") != null) ? desk : null);

    private static double At(AutomationElement bar) => bar.Patterns.RangeValue.Pattern.Value.Value;

    [Fact]
    public async Task AVoiceIsSpokenAndHeard()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Tu viens ?"]);
        var (his, answers) = friend.Talk(friend.Id());
        desk.Act("Tu viens ?", Words.Reply);
        desk.See(Words.StopReplying);
        // Un mot commencé, et le micro laisse la place à « Envoyer ».
        desk.Write(Words.Write, "Je");
        desk.Button(Words.Send);
        desk.Gone(Words.VoiceRecord);
        Desk.Press(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_A);
        Desk.Press(VirtualKeyShort.DELETE);
        desk.Click(Words.VoiceRecord);
        Speak(desk, 2);
        Assert.Null(desk.Find(Words.Write));
        desk.Picture("vocal-enregistrement");
        // Le clavier est déjà sur « Envoyer ».
        Assert.Equal(Words.Send, desk.Focused);
        Desk.Press(VirtualKeyShort.ENTER);

        var (message, voice, bytes) = await Heard(friend, his);
        Assert.NotNull(message.ReplyTo);
        Assert.InRange(voice.Seconds, 2u, 12u);
        Assert.Equal(Voice.Bars, voice.Bars.Length);
        Assert.Equal("ftyp"u8.ToArray(), bytes[4..8]);
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
        desk.Gone(Words.StopReplying);
        desk.See(Words.VoiceRecord);

        // Le nôtre s'écoute aussi, jusqu'au bout.
        desk.Click(Words.SoundPlay);
        desk.See(Words.SoundPause);
        desk.Until("la voix avance", () => At(desk.Bar(Words.SoundSeek)) > 0.5 ? desk : null);
        desk.Picture("vocal-ecoute");
        desk.Gone(Words.SoundPause);
        desk.Until("le début, à la fin", () => At(desk.Bar(Words.SoundSeek)) == 0 ? desk : null);
        // Et encore une fois.
        desk.Click(Words.SoundPlay);
        desk.Until("la voix avance encore", () => At(desk.Bar(Words.SoundSeek)) is > 0.3 ? desk : null);
        desk.Click(Words.SoundPause);
        desk.See(Words.SoundPlay);
    }

    [Fact]
    public async Task VoicesFromElsewhereAreHeardOneAtATime()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (_, answers) = friend.Talk(friend.Id());
        await Says(friend, answers, Site, 3);
        await Says(friend, answers, Site, 3);
        await Says(friend, answers, [1, 2, 3], 65);
        desk.Until("les trois", () => desk.All(Words.SoundPlay).Length == 3 ? desk : null);
        desk.See("1:05");
        desk.Picture("vocaux-recus");

        // La vitesse est la même pour tous.
        Desk.Click(desk.All(Words.SoundSpeed(1))[0]);
        desk.Until("tous plus vite", () => desk.All(Words.SoundSpeed(1.5)).Length == 3 ? desk : null);
        Desk.Click(desk.All(Words.SoundSpeed(1.5))[0]);
        desk.Until("deux fois plus vite", () => desk.All(Words.SoundSpeed(2)).Length == 3 ? desk : null);
        Desk.Click(desk.All(Words.SoundSpeed(2))[0]);
        desk.Until("comme avant", () => desk.All(Words.SoundSpeed(1)).Length == 3 ? desk : null);

        // À partir de l'endroit choisi, sans l'avoir d'abord lancé.
        var bars = desk.All(Words.SoundSeek);
        bars[0].Patterns.RangeValue.Pattern.SetValue(1.5);
        desk.See(Words.SoundPause);
        desk.Until("l'endroit choisi", () => At(bars[0]) is > 1.5 and < 3 ? desk : null);
        // Le deuxième fait taire le premier.
        Desk.Click(desk.All(Words.SoundPlay)[0]);
        desk.Until("le deuxième seul", () => At(bars[0]) == 0 && At(bars[1]) > 0.3 && desk.All(Words.SoundPause).Length == 1 ? desk : null);

        // Illisible : on le dit, et il peut toujours s'enregistrer.
        Desk.Click(desk.All(Words.SoundPlay)[^1]);
        desk.See(Words.BrokenVoice);
        desk.Until("de quoi l'enregistrer", () => desk.Texts().Any(one => one.Contains("vocal.webm")) ? desk : null);
        desk.Picture("vocal-illisible");

        // Au clavier, Entrée sur un message l'écoute ou l'arrête.
        var line = desk.Until("le premier message", () => desk.Lines().FirstOrDefault(one => one.FindFirstDescendant(all => all.ByName(Words.SoundSeek)) != null));
        line.Focus();
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Until("le premier s'écoute", () => At(bars[0]) > 0.3 ? desk : null);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Gone(Words.SoundPause);
    }

    [Fact]
    public async Task WithoutAMicrophoneItSaysSo()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, _) = friend.Talk(friend.Id());
        using (Unplugged.Microphones())
        {
            desk.Click(Words.VoiceRecord);
            desk.See(Words.MicrophoneMissing);
            Assert.Null(desk.Find(Words.MicrophoneSettings));
            desk.Picture("sans-micro");
        }
        // Un micro, mais rien pour écouter.
        using (Unplugged.Speakers())
        {
            desk.Click(Words.VoiceRecord);
            Speak(desk, 1);
            Assert.Null(desk.Find(Words.MicrophoneMissing));
            desk.Click(Words.Send);
            await Heard(friend, his);
        }
        // Débranché au milieu : ce qui est dit reste.
        desk.Click(Words.VoiceRecord);
        Speak(desk, 1);
        using (Unplugged.Microphones())
        {
            desk.See(Words.VoiceStopped);
            desk.Picture("micro-debranche");
            desk.Click(Words.Send);
            Assert.InRange((await Heard(friend, his, 1)).Voice.Seconds, 1u, 10u);
        }
    }

    [Fact]
    public async Task WithoutPermissionItOpensTheSettings()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        using (new Forbidden())
        {
            desk.Front();
            desk.Click(Words.VoiceRecord);
            desk.See(Words.MicrophoneRefused);
            desk.Picture("micro-refuse");
            desk.Click(Words.MicrophoneSettings);
            desk.Until("les Paramètres", () => !desk.IsFront && Forbidden.IsShown() ? desk : null);
        }
        desk.Front();
        desk.Click(Words.VoiceRecord);
        Speak(desk, 0);
        Assert.Null(desk.Find(Words.MicrophoneRefused));
        Assert.Null(desk.Find(Words.MicrophoneSettings));
    }

    /// <summary>Un fichier déposé pendant qu'on parle, puis la fiche de l'ami : les deux attendent.</summary>
    [Fact]
    public async Task AVoiceWaitsWithTheRest()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var note = Path.Combine(Directory.CreateTempSubdirectory("messagerie-vocal-").FullName, "note.txt");
        await File.WriteAllTextAsync(note, "Important", TestContext.Current.CancellationToken);
        desk.Click(Words.VoiceRecord);
        Speak(desk, 2);
        Assert.True(Desk.Hears);
        desk.Drop(new System.Windows.Forms.DataObject(System.Windows.Forms.DataFormats.FileDrop, new[] { note }));
        desk.See(Words.RemoveFile("note.txt"));
        desk.Click(Words.Card);
        desk.See(Words.FriendRemove("Paul"));
        desk.Until("le micro rendu", () => Desk.Hears ? null : desk);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.See(Words.RemoveFile(Words.VoiceRecord));
        desk.Picture("vocal-et-fichier");
        Assert.Single(desk.All(Words.RemoveFile("note.txt")));
        Directory.Delete(Path.GetDirectoryName(note)!, recursive: true);

        // Parti avant que le micro s'ouvre : il ne s'ouvre pas dans son dos.
        desk.Click(Words.RemoveFile(Words.VoiceRecord));
        desk.Click(Words.RemoveFile("note.txt"));
        desk.Button(Words.VoiceRecord);
        foreach (var wait in new[] { 1_000, 0, 0 })
        {
            var card = desk.Button(Words.Card);
            Desk.Click(desk.Button(Words.VoiceRecord));
            Desk.Click(card);
            Thread.Sleep(wait);
            Desk.Press(VirtualKeyShort.ESCAPE);
            Thread.Sleep(1_000);
            Assert.False(Desk.Hears);
            desk.See(Words.VoiceRecord);
        }
    }

    /// <summary>Fermée, l'app finit d'envoyer sans plus rien écouter ni jouer.</summary>
    [Fact]
    public async Task ClosedItListensNoMore()
    {
        using var wire = new Wire();
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["On mange ?"], wire: wire);
        // Un nouveau code de secours, que le serveur tarde à prendre.
        wire.Frozen = true;
        desk.Click(Words.Account);
        desk.Click(Words.AccountRenewCode);
        desk.Write(Words.Password, Computer.Password);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.Changing);
        desk.Click(Words.Back);
        desk.See(Words.AccountRenewCode);
        desk.Click(Words.Back);
        desk.Until("la discussion", () => desk.Lines().FirstOrDefault()).Click();
        desk.Click(Words.VoiceRecord);
        desk.Until("le micro ouvert", () => Desk.Hears ? desk : null);
        desk.Window.Close();
        desk.Until("le micro rendu", () => Desk.Hears ? null : desk);
        Assert.False(desk.IsOver, "l'app était déjà fermée : cet essai n'a rien montré");
        wire.Frozen = false;
        desk.Over();
    }

    [Fact]
    public async Task AVoiceWaitsForItsReturn()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, _) = friend.Talk(friend.Id());
        // Échap : rien n'est gardé.
        desk.Click(Words.VoiceRecord);
        Speak(desk, 1);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
        Assert.Null(desk.Find(Words.RemoveFile(Words.VoiceRecord)));

        desk.Click(Words.VoiceRecord);
        Speak(desk, 2);
        desk.Click(Words.Card);
        desk.See(Words.FriendRemove("Paul"));
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.See(Words.RemoveFile(Words.VoiceRecord));
        desk.Picture("vocal-garde");
        desk.Click(Words.Send);
        Assert.InRange((await Heard(friend, his)).Voice.Seconds, 2u, 10u);
        Assert.Single(friend.Get(_ => his.Messages));
    }
}
