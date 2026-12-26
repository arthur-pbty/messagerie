using Messagerie.Native;

namespace Messagerie.Tests;

/// <summary>Ce qui s'annonce à côté de l'heure, et ce qui s'en va.</summary>
public class NoticesTest
{
    /// <summary>Ce que montre Windows, et le bruit qu'il a fait.</summary>
    private sealed class Board : IBoard
    {
        public Dictionary<string, string> Shown { get; } = [];

        public List<string> Heard { get; } = [];

        public void Show(Notice notice)
        {
            Shown[notice.Id] = $"{notice.Name} : {notice.Text}";
            if (notice.How != Notice.Manner.Silent) Heard.Add($"{notice.How} {notice.Name} : {notice.Text}");
        }

        public void Remove(string id) => Shown.Remove(id);
    }

    private readonly Board board = new();
    private readonly Notices notices;

    public NoticesTest() => notices = new(board);

    private static Message Said(long? seq, bool mine = false, Content? content = null) =>
        new($"m{seq}", seq, mine, 1_000 + (seq ?? 0), "Un secret", content ?? new Content.Text(), null, false, null, [], State.Sent);

    private static Conversation With(string name, uint unread, Message? last, string? nickname = null) =>
        new(name, $"id-{name}", Friendship.Friends, name, nickname, unread, 0, null, null, last, "");

    private static News Of(params Conversation[] all) => new(null, true, all, [], [], [], [], [], true);

    private static News Arrives(Conversation with, params Message[] messages) =>
        Of(with) with { Messages = [.. messages.Select(one => new Told(with.Id, one))] };

    /// <summary>L'app s'est ouverte sans rien de nouveau, et la personne est ailleurs.</summary>
    private void Calm(long seq = 4) => notices.Heard(Of(With("Paul", 0, Said(seq))), telling: true);

    [Fact]
    public void AMessageIsAnnouncedWithoutItsText()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5)), Said(5)), telling: true);
        Assert.Equal("Paul : Nouveau message", board.Shown["Paul"]);
        Assert.Equal(["Loud Paul : Nouveau message"], board.Heard);
        // La même chose redite ne s'annonce pas deux fois.
        notices.Heard(Of(With("Paul", 1, Said(5))), telling: true);
        Assert.Single(board.Heard);
    }

    [Fact]
    public void SeveralAreCounted()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5)), Said(5)), telling: true);
        notices.Heard(Arrives(With("Paul", 3, Said(7)), Said(6), Said(7)), telling: true);
        Assert.Equal("Paul : 3 messages non lus", board.Shown["Paul"]);
        Assert.Equal(2, board.Heard.Count);
    }

    [Fact]
    public void EachFriendHasTheirs()
    {
        notices.Heard(Of(With("Paul", 0, null), With("Zoé", 0, null)), telling: true);
        notices.Heard(Of(With("Paul", 1, Said(1), "Papa"), With("Zoé", 2, Said(2))), telling: true);
        Assert.Equal("Papa : Nouveau message", board.Shown["Paul"]);
        Assert.Equal("Zoé : 2 messages non lus", board.Shown["Zoé"]);
        // Lue sur le téléphone, l'une s'en va et l'autre reste.
        notices.Heard(Of(With("Paul", 0, Said(1), "Papa"), With("Zoé", 2, Said(2))), telling: true);
        Assert.Equal(["Zoé"], board.Shown.Keys);
        Assert.Equal(2, board.Heard.Count);
    }

    [Fact]
    public void AnErasedMessageIsUncountedWithoutNoise()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 2, Said(6)), Said(5), Said(6)), telling: true);
        notices.Heard(Of(With("Paul", 1, Said(6, content: new Content.Deleted()))), telling: true);
        Assert.Equal("Paul : Nouveau message", board.Shown["Paul"]);
        Assert.Single(board.Heard);
        notices.Heard(Of(With("Paul", 0, Said(6, content: new Content.Deleted()))), telling: true);
        Assert.Empty(board.Shown);
    }

    [Fact]
    public void WhatWeWriteIsNotNews()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 0, Said(5, mine: true)), Said(5, mine: true)), telling: true);
        notices.Heard(Of(With("Paul", 0, Said(null, mine: true))), telling: true);
        Assert.Empty(board.Heard);
        // Même quand le dernier message est de nous, le sien compte.
        notices.Heard(Arrives(With("Paul", 1, Said(7, mine: true)), Said(6), Said(7, mine: true)), telling: true);
        Assert.Equal(["Loud Paul : Nouveau message"], board.Heard);
    }

    [Fact]
    public void WhatCameWhileLookingIsNotAnnouncedLater()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5)), Said(5)), telling: false);
        notices.Heard(Of(With("Paul", 1, Said(5))), telling: true);
        Assert.Empty(board.Shown);
        // Le suivant, oui, avec ceux qui attendent encore.
        notices.Heard(Arrives(With("Paul", 2, Said(6)), Said(6)), telling: true);
        Assert.Equal("Paul : 2 messages non lus", board.Shown["Paul"]);
    }

    [Fact]
    public void ComingBackClearsThemAll()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5)), Said(5)), telling: true);
        notices.Seen();
        Assert.Empty(board.Shown);
        // Repartie sans l'avoir ouvert : ce n'est plus nouveau.
        notices.Heard(Of(With("Paul", 1, Said(5))), telling: true);
        Assert.Empty(board.Shown);
    }

    /// <summary>L'app s'ouvre avec Windows : ce qui attendait depuis hier se dit, sans bruit.</summary>
    [Fact]
    public void WhatWaitedIsSaidQuietlyAtTheStart()
    {
        notices.Heard(Of(With("Paul", 2, Said(5)), With("Zoé", 0, Said(9))), telling: true);
        Assert.Equal(["Quiet Paul : 2 messages non lus"], board.Heard);
        notices.Heard(Arrives(With("Paul", 3, Said(6)), Said(6)), telling: true);
        Assert.Equal("Loud Paul : 3 messages non lus", board.Heard[^1]);
    }

    /// <summary>Un message peut arriver avant d'être compté.</summary>
    [Fact]
    public void AMessageNotCountedYetWaits()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 0, Said(5)), Said(5)), telling: true);
        Assert.Empty(board.Heard);
        notices.Heard(Of(With("Paul", 1, Said(5))), telling: true);
        Assert.Equal(["Loud Paul : Nouveau message"], board.Heard);
        // Compté lu : il l'a été ailleurs.
        notices.Heard(Arrives(With("Paul", 0, Said(6)), Said(6)), telling: true);
        notices.Heard(Of(With("Paul", 0, Said(6))), telling: true);
        notices.Heard(Of(With("Paul", 0, Said(6))), telling: true);
        Assert.Empty(board.Shown);
        Assert.Single(board.Heard);
    }

    /// <summary>Une discussion relue en entier ne dit ses messages qu'à part.</summary>
    [Fact]
    public void AReloadedConversationIsAnnounced()
    {
        Calm();
        notices.Heard(Of(With("Paul", 2, Said(8, mine: true))) with { Missed = [new("Paul", Said(6)), new("Paul", Said(7))] }, telling: true);
        Assert.Equal(["Loud Paul : 2 messages non lus"], board.Heard);
    }

    [Fact]
    public void AMissedCallSaysSo()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5, content: new Content.Call(false, new Outcome.Missed()))), Said(5, content: new Content.Call(false, new Outcome.Missed()))), telling: true);
        Assert.Equal("Paul : Appel manqué", board.Shown["Paul"]);
        // Suivi d'un message, il est compté avec lui.
        notices.Heard(Arrives(With("Paul", 2, Said(6)), Said(6)), telling: true);
        Assert.Equal("Paul : 2 messages non lus", board.Shown["Paul"]);
    }

    [Fact]
    public void AFriendWhoIsGoneTakesTheirs()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5)), Said(5)), telling: true);
        notices.Heard(Of(), telling: true);
        Assert.Empty(board.Shown);
    }

    [Fact]
    public void AnotherAccountStartsAfresh()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5)), Said(5)), telling: true);
        notices.Forget();
        Assert.Empty(board.Shown);
        notices.Heard(Of(With("Paul", 1, Said(2))), telling: true);
        Assert.Equal("Quiet Paul : Nouveau message", board.Heard[^1]);
    }

    [Fact]
    public void ANewNameIsCorrectedInPlace()
    {
        Calm();
        notices.Heard(Arrives(With("Paul", 1, Said(5)), Said(5)), telling: true);
        notices.Heard(Of(With("Paul", 1, Said(5), "Papa")), telling: true);
        Assert.Equal("Papa : Nouveau message", board.Shown["Paul"]);
        Assert.Single(board.Heard);
    }
}
