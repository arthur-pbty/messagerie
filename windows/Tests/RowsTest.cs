using Messagerie.Native;

namespace Messagerie.Tests;

public class RowsTest
{
    private static readonly long Now = new DateTimeOffset(DateTime.Parse("2026-12-25T12:00")).ToUnixTimeSeconds();

    private static Message Message(
        long? seq, long minutes = 0, bool fromMe = false, State state = State.Sent, Content? content = null, string text = "Salut") => new(
        $"id{seq}", seq, fromMe, state == State.Pending ? null : Now - 60 * minutes, text, content ?? new Content.Text(),
        null, false, null, [], state);

    internal static Conversation With(string name, string id = "c1", Message? last = null, uint unread = 0, string? nickname = null) => new(
        id, $"ID-{id}", Friendship.Friends, name, nickname, unread, 0, null, null, last, "");

    private static Balloon[] Balloons(params Message[] messages) => Rows.Of([.. messages.Select(one => new Shown(one))], With("Léa"), Now);

    [Fact]
    public void OneTitleADay()
    {
        var rows = Balloons(Message(1, 60 * 24), Message(2, 60 * 24 - 1), Message(3, 10));
        Assert.Equal(["Hier", null, "Aujourd'hui"], rows.Select(row => row.Day));
    }

    [Fact]
    public void CloseMessagesShareTheirTime()
    {
        var rows = Balloons(Message(1, 20), Message(2, 18), Message(3, 17, fromMe: true), Message(4, 3, fromMe: true));
        Assert.Equal([false, true, true, true], rows.Select(row => row.Last));
    }

    [Fact]
    public void OnlyTheLastReadSaysSo()
    {
        Shown[] all = [new(Message(1, 9, true)), new(Message(2, 8, true)), new(Message(3, 7)), new(Message(4, 6, true))];
        Assert.Equal([false, true, false, false], Rows.Of(all, With("Léa") with { FriendRead = 3 }, Now).Select(row => row.Read));
        Assert.DoesNotContain(Rows.Of(all, With("Léa"), Now), row => row.Read);
    }

    [Fact]
    public void WhatIsWrittenBelow()
    {
        Assert.Equal("11:55", Balloons(Message(1, 5))[0].Under);
        var edited = Message(1, 5) with { Edited = true, Lasts = 60 };
        Assert.Equal("11:55, modifié, éphémère", Balloons(edited)[0].Under);
        Assert.Equal(Words.Waiting, Balloons(Message(null, 0, true, State.Pending))[0].Under);
        Assert.Equal(Words.Refused, Balloons(Message(null, 0, true, State.Refused))[0].Trouble);
        Assert.Equal(Words.LostFile, Balloons(Message(null, 0, true, State.Lost))[0].Trouble);
    }

    private static readonly Native.File Photo = new("f1", "", 2_048, "photo.jpg", new FileKind.Image(ImageFormat.Jpeg, 4, 3, ""));

    private static Outgoing Leaving(long? at = null, string? failure = null, string text = "") => new("o1", "c1", text, Photo, null, at, failure);

    private static Balloon Sent(Outgoing one, bool online = true) => Rows.Of([Shown.Of(one)], With("Léa"), Now, online)[0];

    [Fact]
    public void AFileOnItsWaySaysOnlyWhatIsWrong()
    {
        var one = Sent(Leaving());
        Assert.Equal((null, false, false, ""), (one.Under, one.Waiting, one.Stuck, one.Text));
        Assert.Equal((Words.Waiting, true), (Sent(Leaving(), online: false).Under, Sent(Leaving(), online: false).Waiting));
        Assert.Equal("Partira demain à\u00A08:00", Sent(Leaving(Now + 20 * 3_600)).Under);
        var failed = Sent(Leaving(failure: "server"));
        Assert.Equal((Words.Error("server"), true), (failed.Trouble, failed.CanRetry));
        // Le même fichier serait refusé de nouveau.
        Assert.False(Sent(Leaving(failure: "file_too_large")).CanRetry);
        Assert.False(Balloons(Message(null, 0, true, State.Refused))[0].CanRetry);
    }

    [Fact]
    public void ReactionsAreGrouped()
    {
        Mark[] Marks(params Reaction[] all) => [.. Balloons(Message(1) with { Reactions = all })[0].Marks];
        Assert.Equal([new("👍", 2, true, "👍\u00A0: Léa et toi")], Marks(new(false, "👍"), new(true, "👍")));
        Assert.Equal(
            [new("👍", 1, false, "👍\u00A0: Léa"), new("😂", 1, true, "😂\u00A0: toi")], Marks(new(false, "👍"), new(true, "😂")));
    }

    [Fact]
    public void AnAnswerShowsWhatItAnswers()
    {
        Shown[] all = [new(Message(2, 5) with { ReplyTo = "id1", Reactions = [new(true, "👍")] })];
        var one = Rows.Of(all, With("Léa"), Now, quote: (id, friend) => new(id, friend, "On mange ?"))[0];
        Assert.Equal(new("id1", "Léa", "On mange ?"), one.Quote);
        Assert.Equal("Léa\u00A0: Salut, En réponse à Léa\u00A0: On mange ?, 11:55, 👍\u00A0: toi", one.Aloud());
        // Introuvable : la voix n'en dit rien.
        var lost = Rows.Of(all, With("Léa"), Now, quote: (id, _) => new(id, null, Words.LostQuote))[0];
        Assert.DoesNotContain(Words.LostQuote, lost.Aloud());
    }

    [Fact]
    public void WhatCanBeDoneWithAMessage()
    {
        Deeds Can(Message one, bool friends = true) => Rows.Of(
            [new Shown(one)], With("Léa") with { Friendship = friends ? Friendship.Friends : Friendship.Removed }, Now)[0].Deeds();
        Assert.Equal(Deeds.Answer | Deeds.Copy | Deeds.Delete, Can(Message(1)));
        Assert.Equal(Deeds.Answer | Deeds.Copy | Deeds.Edit | Deeds.Delete | Deeds.DeleteForAll, Can(Message(1, fromMe: true)));
        Assert.Equal(Deeds.Copy | Deeds.Delete, Can(Message(1, fromMe: true), friends: false));
        Assert.Equal(
            Deeds.Answer | Deeds.Save | Deeds.Delete | Deeds.DeleteForAll,
            Can(Message(1, fromMe: true, content: new Content.File(Photo), text: "")));
        Assert.Equal(Deeds.Delete, Can(Message(1, fromMe: true, content: new Content.Deleted(), text: "")));
        Assert.Equal(Deeds.Delete | Deeds.DeleteForAll, Can(Message(1, fromMe: true, content: new Content.Timer(60), text: "")));
        Assert.Equal(Deeds.None, Can(Message(null, fromMe: true, state: State.Pending)));
    }

    [Fact]
    public void AScheduledMessage()
    {
        Planned Of(State state, bool friends = true) =>
            Rows.Of([Message(null, fromMe: true, state: state) with { At = Now + 20 * 3_600 }], Now, friends)[0];
        var one = Of(State.Scheduled);
        Assert.Equal(("Demain à\u00A08:00", "Salut", null, null, true), (one.Moment, one.Text, one.Trouble, one.Waits, one.CanChange));
        Assert.Equal((Words.SchedulePending, true), (Of(State.Pending).Waits, Of(State.Pending).CanChange));
        Assert.Equal(Words.ScheduleMissed, Of(State.Missed).Trouble);
        Assert.Equal(Words.ScheduleRefused, Of(State.Refused).Trouble);
        // Rien ne peut plus le faire partir.
        Assert.Equal((Words.LostFile, false), (Of(State.Lost).Trouble, Of(State.Lost).CanChange));
        Assert.False(Of(State.Scheduled, friends: false).CanChange);
    }

    [Fact]
    public void AConversationInOneLine()
    {
        var mine = With("Léa", last: Message(1, 5, fromMe: true, text: "Un\nDeux"));
        var line = Assert.Single(Rows.Of([mine], [], Now));
        Assert.Equal(("Léa", null, "Toi\u00A0: Un Deux", "11:55"), (line.Name, line.Same, line.Preview, line.When));
        Assert.Equal(Words.Typing, Rows.Of([mine], ["c1"], Now)[0].Preview);
        var refused = With("Léa", last: Message(null, 5, fromMe: true, State.Refused));
        Assert.Equal(Words.ConversationsRefused, Rows.Of([refused], [], Now)[0].Preview);
        Assert.Equal("Papa", Rows.Of([With("Jean", nickname: "Papa")], [], Now)[0].Name);
    }

    [Fact]
    public void TwoFriendsOfTheSameName()
    {
        var lines = Rows.Of([With("Léa"), With("Léa", "c2"), With("Tom", "c3")], [], Now);
        Assert.Equal(["ID-c1", "ID-c2", null], lines.Select(line => line.Same));
    }

    [Fact]
    public void ACallIsToldWithoutItsRefusal()
    {
        string Told(Outcome outcome, bool fromMe, bool video = false) =>
            Words.Summary(Message(1, fromMe: fromMe, content: new Content.Call(video, outcome)));
        Assert.Equal("Appel, 12\u00A0min", Told(new Outcome.Answered(725), false));
        Assert.Equal("Visio manquée", Told(new Outcome.Missed(), false, video: true));
        Assert.Equal("Appel refusé", Told(new Outcome.Declined(), false));
        Assert.Equal("Pas de réponse", Told(new Outcome.Declined(), true));
    }

    [Fact]
    public void ACallThatFailedCanBeRedialed()
    {
        Balloon Of(Outcome outcome, bool fromMe, Friendship friendship = Friendship.Friends) => Rows.Of(
            [new Shown(Message(1, fromMe: fromMe, content: new Content.Call(true, outcome)))], With("Léa") with { Friendship = friendship }, Now)[0];
        var missed = Of(new Outcome.Missed(), false);
        Assert.Equal((true, true), (missed.Missed, missed.Redials));
        // On sait déjà que personne n'a répondu.
        Assert.Equal((false, true), (Of(new Outcome.Missed(), true).Missed, Of(new Outcome.Missed(), true).Redials));
        Assert.Equal((false, true), (Of(new Outcome.Declined(), false).Missed, Of(new Outcome.Declined(), false).Redials));
        Assert.False(Of(new Outcome.Answered(60), false).Redials);
        Assert.False(Of(new Outcome.Missed(), false, Friendship.Removed).Redials);
        Assert.False(Rows.Of([new Shown(Message(1))], With("Léa"), Now)[0].Redials);
    }
}

public class ReadAloudTest
{
    private const long Now = 1_800_000_000;

    private static Message Said(string text, bool mine = false) =>
        new("m", 1, mine, Now - 3_600, text, new Content.Text(), null, false, null, [], State.Sent);

    [Fact]
    public void AMessageIsReadWithItsAuthor()
    {
        var read = Rows.Of([new Shown(Said("Salut")), new Shown(Said("Ça va ?", mine: true) with { Id = "n", Seq = 2 })], RowsTest.With("Léa") with { FriendRead = 2 }, Now);
        Assert.Equal($"Léa\u00A0: Salut, {Dates.Time(Now - 3_600)}", read[0].Aloud());
        Assert.Equal($"Toi\u00A0: Ça va ?, {Dates.Time(Now - 3_600)}, Lu", read[1].Aloud());
    }

    [Fact]
    public void AMessageNotSentSaysWhy()
    {
        var read = Rows.Of([new Shown(Said("Salut", mine: true) with { State = State.Refused })], RowsTest.With("Léa"), Now);
        Assert.Equal($"Toi\u00A0: Salut, {Words.Refused}", read[0].Aloud());
    }

    [Fact]
    public void ALineIsReadWhole()
    {
        var line = new Line("d", "K7Q49MTX", "Léa", null, "Salut", 2, "14:05");
        Assert.Equal("Léa, 2 messages non lus, Salut, 14:05", new LineRow("d", line).ToString());
        Assert.Equal("Léa, K7Q4-9MTX", new LineRow("d", line with { Same = "K7Q4-9MTX", Unread = 0, Preview = null, When = null }).ToString());
    }

    [Fact]
    public void DevicesSayWhenTheyWereUsed()
    {
        Device here = new("a", "PC d'Arthur", Now, true, true), lost = new("b", null, Now - 7_200, false, false);
        Assert.Equal(
            [new DeviceLine("a", "PC d'Arthur", "Cet appareil", true, true), new("b", "Appareil inconnu", "Utilisé il y a 2 heures", false, false)],
            Rows.Of([here, lost], Now));
    }

    [Fact]
    public void AMessageThatDoesNotLeaveGivesItsTextBack()
    {
        var writing = new Writing();
        writing.GiveBack("Salut");
        Assert.Equal("Salut", writing.Text);
        writing.Text = "Autre chose";
        writing.GiveBack("Salut");
        Assert.Equal("Salut\nAutre chose", writing.Text);
    }
}
