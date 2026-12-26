using Messagerie.Native;

namespace Messagerie.Tests;

public class RowsTest
{
    private static readonly long Now = new DateTimeOffset(DateTime.Parse("2026-12-25T12:00")).ToUnixTimeSeconds();

    private static Message Message(
        long? seq, long minutes = 0, bool fromMe = false, State state = State.Sent, Content? content = null, string text = "Salut") => new(
        $"id{seq}", seq, fromMe, state == State.Pending ? null : Now - 60 * minutes, text, content ?? new Content.Text(),
        null, false, null, [], state);

    private static Conversation With(string name, string id = "c1", Message? last = null, uint unread = 0, string? nickname = null) => new(
        id, $"ID-{id}", Friendship.Friends, name, nickname, unread, 0, null, null, last, "");

    private static Balloon[] Balloons(params Message[] messages) =>
        Rows.Of([.. messages.Select(one => new Shown(one))], friendRead: null, Now);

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
        Assert.Equal([false, true, false, false], Rows.Of(all, friendRead: 3, Now).Select(row => row.Read));
        Assert.DoesNotContain(Rows.Of(all, friendRead: null, Now), row => row.Read);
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
}
