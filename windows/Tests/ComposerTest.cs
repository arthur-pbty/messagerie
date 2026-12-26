using Messagerie.Native;

namespace Messagerie.Tests;

/// <summary>Deux amis, les mêmes pour tous ces essais : le serveur compte les inscriptions.</summary>
public sealed class Friends : IAsyncLifetime
{
    internal Computer Lea { get; } = new();

    internal Computer Tom { get; } = new();

    public string Id { get; private set; } = "";

    public async ValueTask InitializeAsync() => Id = await Lea.Befriend(Tom);

    public ValueTask DisposeAsync()
    {
        Lea.Dispose();
        Tom.Dispose();
        return default;
    }
}

public class ComposerTest(Friends friends) : IClassFixture<Friends>
{
    private static CancellationToken Stop => TestContext.Current.CancellationToken;

    private static byte[] Bytes(int length, byte seed) => [.. Enumerable.Range(0, length).Select(at => (byte)(at * 7 + seed))];

    private static Chosen Choose(Session session, string name, byte[] contents, bool unreadable = false) => new(
        name, session, async engine => new(await Chosen.Keep(engine, name, new FileKind.Other(), new MemoryStream(contents)), Unreadable: unreadable));

    /// <summary>Tout ce qu'on voit de la discussion, dans l'ordre : le texte, et le nom du fichier.</summary>
    private static string[] Seen(Computer pc, Discussion discussion) => pc.Get(session =>
        discussion.Messages.Concat(session.Sending.Select(Shown.Of)).Select(one => (one.Message.Content, one.Message.Text) switch
        {
            (Content.File file, var text) => $"[{file.FileValue.Name}]{text}",
            var (_, text) => text,
        }).ToArray());

    private static byte[] Read(Computer pc, Native.File file)
    {
        using var contents = pc.Get(session => session.Contents(file))!;
        return contents.Read(0, (int)contents.Size());
    }

    [Fact]
    public async Task AVoiceLeavesAloneOrWaits()
    {
        var (lea, tom) = (friends.Lea, friends.Tom);
        var (mine, composer) = lea.Talk(friends.Id);
        var (his, asks) = tom.Talk(friends.Id);
        await tom.Do(session =>
        {
            session.Draft(friends.Id).Text = "Tu viens ?";
            return asks.Send();
        });
        var question = lea.Until("la question", _ => mine.Messages.LastOrDefault(one => one.Message.Text == "Tu viens ?"));
        Chosen Say(Session session, byte[] sound) => new(
            Words.VoiceRecord, session, async engine => new(await Chosen.Keep(engine, "vocal.m4a", new FileKind.Voice(3, new int[Voice.Bars]), new MemoryStream(sound))));

        // Ce qui est revenu pendant qu'on parlait reste là.
        var error = await lea.Do(session =>
        {
            var writing = session.Draft(friends.Id);
            (writing.ReplyTo, writing.Text) = (question.Message.Id, "Pas fini");
            return composer.Speak(Say(session, Bytes(5_000, 3)));
        });
        Assert.Null(error);
        Assert.Equal(("Pas fini", null, 0), lea.Get(session => (session.Draft(friends.Id).Text, session.Draft(friends.Id).ReplyTo, session.Draft(friends.Id).Chosen.Count)));
        var heard = tom.Until("le vocal", _ => his.Messages.LastOrDefault(one => one.Message is { Seq: not null, Content: Content.File { FileValue.Kind: FileKind.Voice } }));
        Assert.Equal(("", question.Message.Id), (heard.Message.Text, heard.Message.ReplyTo));

        // Refusé : il attend avec le reste, et la réponse aussi.
        error = await lea.Do(session =>
        {
            session.Draft("nulle part").ReplyTo = question.Message.Id;
            return new Composer(session, mine, "nulle part").Speak(Say(session, Bytes(5_000, 4)));
        });
        Assert.NotNull(error);
        Assert.Equal(Words.VoiceRecord, lea.Get(session => Assert.Single(session.Draft("nulle part").Chosen).Name));
        Assert.Equal(question.Message.Id, lea.Get(session => session.Draft("nulle part").ReplyTo));

        // Rien d'utilisable dedans : seule l'erreur reste.
        error = await lea.Do(session => composer.Speak(new(Words.VoiceRecord, session, _ => throw new IOException())));
        Assert.Equal("file_unreadable", error);
        Assert.Empty(lea.Get(session => session.Draft(friends.Id).Chosen));
        lea.Do(session => session.Draft(friends.Id).Text = "");
    }

    [Fact]
    public async Task AFileSentJustBeforeClosingArrivesOnce()
    {
        var (lea, tom) = (friends.Lea, friends.Tom);
        var (_, composer) = lea.Talk(friends.Id);
        var (his, _) = tom.Talk(friends.Id);
        var contents = Bytes(3 * 1024 * 1024 + 5, 1);
        lea.Do(session => Assert.True(session.Draft(friends.Id).Add(() => Choose(session, "une fois.bin", contents))));
        lea.Do(session => session.Draft(friends.Id).Text = "Regarde");
        // Envoyer, puis la croix, tout de suite.
        var error = await lea.Do(async session =>
        {
            var sent = composer.Send();
            await session.Finish();
            return await sent;
        });
        Assert.Null(error);
        lea.Restart();
        lea.Until("prête", session => session.Stage == Session.Stages.Ready);
        Assert.True(lea.Get(session => session.Draft(friends.Id).IsEmpty));
        var (again, _) = lea.Talk(friends.Id);

        tom.Until("reçu", _ => his.Messages.Any(one => one.Message is { Seq: not null, Text: "Regarde" }));
        lea.Until("parti", session => session.Sending.Count == 0 && again.Messages.Any(one => one.Message is { Seq: not null, Text: "Regarde" }));
        await Task.Delay(300, Stop);
        Assert.Single(Seen(lea, again), one => one == "[une fois.bin]Regarde");
        Assert.Single(Seen(tom, his), one => one == "[une fois.bin]Regarde");

        var message = tom.Get(_ => his.Messages.Last(one => one.Message.Text == "Regarde").Message);
        var shelved = tom.Get(session => new Shelved(session, friends.Id, message));
        Assert.Null(tom.Get(_ => shelved.Open()));
        Assert.True(await tom.Do(_ => shelved.Load()), tom.Get(_ => shelved.Failure));
        Assert.Equal((false, null), tom.Get(_ => (shelved.Arriving, shelved.Failure)));
        Assert.Equal(contents, Read(tom, shelved.File));
        Assert.Equal(0, tom.Get(session => session.ProgressOf(shelved.File.Id)));
    }

    [Fact]
    public async Task WhatIsOnItsWayIsNeverSeenTwice()
    {
        var lea = friends.Lea;
        var (discussion, composer) = lea.Talk(friends.Id);
        var most = 0;
        void Look(Session session) => most = Math.Max(most, Seen(discussion, session).Count(one => one == "transit.bin"));
        lea.Do(session =>
        {
            discussion.PropertyChanged += (_, _) => Look(session);
            session.PropertyChanged += (_, _) => Look(session);
            session.Draft(friends.Id).Add(() => Choose(session, "transit.bin", Bytes(1_000, 2)));
        });
        Assert.Null(await lea.Do(_ => composer.Send()));
        lea.Until("parti", session => discussion.Messages.Any(one => one.Message is { Seq: not null, Content: Content.File { FileValue.Name: "transit.bin" } }));
        Assert.Equal(1, most);

        static IEnumerable<string> Seen(Discussion discussion, Session session) => discussion.Messages
            .Concat(session.Sending.Select(Shown.Of)).Select(one => (one.Message.Content as Content.File)?.FileValue.Name ?? "");
    }

    [Fact]
    public async Task SeveralFilesThenTheText()
    {
        var (lea, tom) = (friends.Lea, friends.Tom);
        var (discussion, composer) = lea.Talk(friends.Id);
        var (his, _) = tom.Talk(friends.Id);
        lea.Do(session => session.Draft(friends.Id).Text = "D'abord");
        Assert.Null(await lea.Do(_ => composer.Send()));
        var first = "";
        lea.Until("le premier", _ => (first = discussion.Messages.FirstOrDefault(one => one.Message is { Seq: not null, Text: "D'abord" })?.Message.Id ?? "") != "");
        lea.Do(session =>
        {
            var writing = session.Draft(friends.Id);
            foreach (var name in new[] { "a.bin", "b.bin" }) writing.Add(() => Choose(session, name, Bytes(10, 3)));
            writing.Text = "Et voilà";
            writing.ReplyTo = first;
        });
        Assert.Null(await lea.Do(_ => composer.Send()));
        tom.Until("tout", _ => his.Messages.Any(one => one.Message.Text == "Et voilà"));
        var last = tom.Get(_ => his.Messages.Select(one => one.Message).SkipWhile(one => one.Id != first).ToArray());
        Assert.Equal(["a.bin", "b.bin", null], last[1..].Select(one => (one.Content as Content.File)?.FileValue.Name));
        Assert.Equal([first, null, null], last[1..].Select(one => one.ReplyTo));
        Assert.Equal(["", "", "Et voilà"], last[1..].Select(one => one.Text));
    }

    [Fact]
    public async Task FilesThatChangeWhileTheyArePreparedLeaveTheChoice()
    {
        using var pc = new Computer();
        var done = new TaskCompletionSource<bool>();
        pc.Until("prête", session => session.Stage == Session.Stages.Ready);
        var (_, composer) = pc.Talk("inconnue");
        var writing = pc.Get(session => session.Draft("inconnue"));
        Chosen Slow(Session session, string name, bool unreadable = false) => new(name, session, async engine =>
        {
            await done.Task;
            return new(await Chosen.Keep(engine, name, new FileKind.Other(), new MemoryStream([1])), Unreadable: unreadable);
        });
        pc.Do(session => Assert.True(writing.Add(() => Slow(session, "a")) && writing.Add(() => Slow(session, "b"))));
        var sent = pc.Do(_ => composer.Send());
        Assert.Equal("files_preparing", await pc.Do(_ => composer.Send()));
        pc.Do(_ => writing.Remove(writing.Chosen[0]));
        done.SetResult(true);
        Assert.Equal("files_changed", await sent);
        Assert.Equal((1, false), pc.Get(_ => (writing.Chosen.Count, writing.Leaving)));

        // Une photo illisible : la personne doit d'abord lire que son lieu partirait avec.
        done = new();
        pc.Do(session =>
        {
            writing.Remove(writing.Chosen[0]);
            writing.Add(() => Slow(session, "c", unreadable: true));
        });
        sent = pc.Do(_ => composer.Send());
        done.SetResult(true);
        Assert.Equal("files_changed", await sent);
        // Prévenue, elle insiste. Sans compte, le moteur refuse, et tout revient.
        pc.Do(_ => (writing.Text, writing.ReplyTo) = ("Tiens", "x"));
        Assert.NotNull(await pc.Do(_ => composer.Send()));
        Assert.Equal(("Tiens", "x", 1), pc.Get(_ => (writing.Text, writing.ReplyTo, writing.Chosen.Count)));

        // Introuvable, un fichier dit pourquoi, et rien ne part sans lui.
        pc.Do(session => writing.Add(() => new("d", session, _ => throw new FileNotFoundException())));
        Assert.Equal("file_unreadable", await pc.Do(_ => composer.Send()));
        pc.Do(session =>
        {
            while (writing.Chosen.Count < Chosen.Most) Assert.True(writing.Add(() => Slow(session, "e")));
            Assert.False(writing.Add(() => throw new InvalidOperationException()));
        });
    }

    [Fact]
    public async Task ScheduledChangedSentAndRemoved()
    {
        var (lea, tom) = (friends.Lea, friends.Tom);
        var (_, composer) = lea.Talk(friends.Id);
        var (his, _) = tom.Talk(friends.Id);
        var scheduled = lea.Get(session =>
        {
            var one = new Scheduled(session, friends.Id);
            session.Listen(one);
            one.Read();
            return one;
        });
        var at = Dates.Now + 3_600;
        async Task<Message> Schedule(string text)
        {
            lea.Do(session => session.Draft(friends.Id).Text = text);
            Assert.Null(await lea.Do(_ => composer.Schedule(at)));
            Assert.Equal("", lea.Get(session => session.Draft(friends.Id).Text));
            return lea.Until(text, _ => scheduled.Messages?.FirstOrDefault(one => one.Text == text && one.State == State.Scheduled));
        }

        var first = await Schedule("Bon anniversaire");
        Assert.Equal(at, first.At);
        Assert.Null(await lea.Do(_ => scheduled.Change(first, "Joyeux anniversaire", at + 60)));
        var changed = lea.Until("changé", _ => scheduled.Messages?.FirstOrDefault(one => one.Text == "Joyeux anniversaire"));
        Assert.Equal(at + 60, changed.At);
        Assert.StartsWith("Partira ", lea.Get(_ => scheduled.Notice));
        Assert.Null(await lea.Do(_ => scheduled.Change(changed, changed.Text, null)));
        Assert.Equal(Words.Sent, lea.Get(_ => scheduled.Notice));
        tom.Until("reçu", _ => his.Messages.Any(one => one.Message.Text == "Joyeux anniversaire"));

        var second = await Schedule("Finalement non");
        Assert.Null(await lea.Do(_ => scheduled.Remove(second)));
        Assert.Equal((Words.MessageRemoved, 0), lea.Get(_ => (scheduled.Notice, scheduled.Messages!.Count)));
        // Changé après avoir été supprimé, comme depuis un autre appareil.
        Assert.Null(await lea.Do(_ => scheduled.Change(second, "Si", at)));
        Assert.Equal(Words.RemovedElsewhere, lea.Get(_ => scheduled.Notice));
    }

    [Fact]
    public async Task ReactingEditingAndDeleting()
    {
        var (lea, tom) = (friends.Lea, friends.Tom);
        var (mine, composer) = lea.Talk(friends.Id);
        var (his, answers) = tom.Talk(friends.Id);
        lea.Do(session => session.Draft(friends.Id).Text = "À modifier");
        Assert.Null(await lea.Do(_ => composer.Send()));
        Message One(Computer pc, Discussion from, Func<Message, bool> which) => pc.Until("le message", _ => from.Messages.Select(it => it.Message).LastOrDefault(which));
        var sent = One(lea, mine, one => one is { Seq: not null, Text: "À modifier" });
        var received = One(tom, his, one => one.Id == sent.Id);
        Assert.Null(await tom.Do(_ => answers.React(received, "👍")));
        One(lea, mine, one => one.Id == sent.Id && one.Reactions.Length == 1);
        Assert.Null(await lea.Do(_ => composer.Edit(sent, "Modifié")));
        One(tom, his, one => one is { Edited: true, Text: "Modifié" });
        Assert.Null(await lea.Do(_ => composer.DeleteForAll(sent)));
        One(tom, his, one => one.Id == sent.Id && one.Content is Content.Deleted);
        Assert.Null(await tom.Do(_ => answers.DeleteForMe(received)));
        Assert.DoesNotContain(tom.Get(_ => his.Messages), one => one.Message.Id == sent.Id);
    }
}
