using Messagerie.Native;

namespace Messagerie.Tests;

public class DiscussionTest
{
    private static Message Message(long? seq, string? text = null, bool fromMe = false, string? id = null) => new(
        id ?? $"id{seq}", seq, fromMe, seq, text ?? $"m{seq}", new Content.Text(), null, false, null, [],
        seq == null ? State.Pending : State.Sent);

    private static News News(Message[]? messages = null, ToldChange[]? changes = null, string[]? reload = null) => new(
        null, true, [], [.. (messages ?? []).Select(one => new Told("d", one))], changes ?? [], reload ?? [], [], [], true);

    private static string[] Texts(Discussion one) => [.. one.Messages.Select(it => it.Message.Text)];

    /// <summary>Des pages de 50, comme le moteur.</summary>
    private static Func<long?, Task<Page>> Pages(Func<int> count) => before =>
    {
        var last = (before ?? count() + 1) - 1;
        var first = Math.Max(1, last - 49);
        var messages = Enumerable.Range((int)first, (int)(last - first + 1)).Select(seq => Message(seq));
        return Task.FromResult(new Page([.. messages], first > 1));
    };

    private static Func<long?, Task<Page>> Only(params Message[] messages) => _ => Task.FromResult(new Page(messages, false));

    [Fact]
    public void ReadsPageByPage()
    {
        var one = new Discussion("d", Pages(() => 120));
        one.Load();
        Assert.Equal(("m71", "m120"), (Texts(one)[0], Texts(one)[^1]));
        Assert.True(one.More);
        one.Older();
        one.Older();
        Assert.Equal(120, one.Messages.Count);
        Assert.False(one.More);
    }

    [Fact]
    public void RereadingKeepsWhatWasShown()
    {
        var count = 120;
        var one = new Discussion("d", Pages(() => count));
        one.Load();
        one.Older();
        count = 125;
        one.Heard(News(reload: ["d"]));
        // La page qui contient le plus ancien, m21, revient en entier.
        Assert.Equal(("m1", "m125"), (Texts(one)[0], Texts(one)[^1]));
    }

    [Fact]
    public void AFailureWaitsForThePerson()
    {
        var all = Pages(() => 120);
        var (asked, broken) = (0, false);
        var one = new Discussion("d", before =>
        {
            asked++;
            return broken ? Task.FromException<Page>(new Failure.Refused("network")) : all(before);
        });
        one.Load();
        broken = true;
        one.Older();
        Assert.Equal("network", one.Failure);
        Assert.Equal(("m71", 2), (Texts(one)[0], asked));
        broken = false;
        one.Retry();
        Assert.Null(one.Failure);
        // Ce sont les anciens qui manquaient.
        Assert.Equal("m21", Texts(one)[0]);
    }

    [Fact]
    public void ShowsWhatTheDeviceKeptAtOnce()
    {
        var answer = new TaskCompletionSource<Page>();
        var kept = new Page([Message(1), Message(2)], false);
        var one = new Discussion("d", _ => answer.Task, () => Task.FromResult(kept));
        one.Load();
        one.Heard(News([Message(4)]));
        Assert.Equal(["m1", "m2", "m4"], Texts(one));
        // Le premier a été effacé depuis.
        answer.SetResult(new Page([Message(2), Message(3)], false));
        Assert.Equal(["m2", "m3", "m4"], Texts(one));
    }

    [Fact]
    public void WhatArrivesDuringAReadingIsKept()
    {
        var answer = new TaskCompletionSource<Page>();
        var one = new Discussion("d", _ => answer.Task);
        one.Load();
        one.Heard(News([Message(3)]));
        answer.SetResult(new Page([Message(1), Message(2)], false));
        Assert.Equal(["m1", "m2", "m3"], Texts(one));
    }

    [Fact]
    public void ASentMessageKeepsItsPlace()
    {
        var one = new Discussion("d", Only(Message(1)));
        one.Load();
        var saved = new TaskCompletionSource<Message>();
        _ = one.Send(" Salut ", null, () => saved.Task);
        Assert.Equal(["m1", "Salut"], Texts(one));
        Assert.True(one.Messages[^1].Unsaved);
        var key = one.Messages[^1].Key;
        // Le moteur annonce l'envoi avant de répondre.
        one.Heard(News([Message(2, "Salut", fromMe: true, id: "x")]));
        saved.SetResult(Message(null, "Salut", fromMe: true, id: "x"));
        Assert.Equal(["m1", "Salut"], Texts(one));
        Assert.Equal(key, one.Messages[^1].Key);
        Assert.Equal(State.Sent, one.Messages[^1].Message.State);
    }

    [Fact]
    public void AFailedReadingSaysWhy()
    {
        var broken = true;
        var one = new Discussion("d", _ => broken
            ? Task.FromException<Page>(new Failure.Refused("network"))
            : Task.FromResult(new Page([Message(1)], false)));
        one.Load();
        Assert.Equal("network", one.Failure);
        broken = false;
        one.Load();
        Assert.Null(one.Failure);
        Assert.Equal(["m1"], Texts(one));
    }

    [Fact]
    public void OnlyTheAuthorEditsOrDeletes()
    {
        var one = new Discussion("d", Only(Message(1), Message(2, fromMe: true)));
        one.Load();
        static ToldChange Edit(string id, bool fromMe) => new("d", id, fromMe, new What.Edited("x"));
        one.Heard(News(changes: [Edit("id1", true), Edit("id2", true)]));
        Assert.Equal(["m1", "x"], Texts(one));
        one.Heard(News(changes: [new("d", "id1", false, new What.Deleted())]));
        Assert.IsType<Content.Deleted>(one.Messages[0].Message.Content);
        one.Heard(News(changes: [new("d", "id2", false, new What.Reaction("❤️"))]));
        Assert.Equal("❤️", Assert.Single(one.Messages[^1].Message.Reactions).Emoji);
    }

    [Fact]
    public async Task AChangeShowsAtOnceAndComesBackIfRefused()
    {
        var one = new Discussion("d", Only(Message(1, fromMe: true)));
        one.Load();
        var saved = new TaskCompletionSource();
        var changing = one.Change("id1", new What.Edited("mieux"), () => saved.Task);
        Assert.Equal(["mieux"], Texts(one));
        saved.SetResult();
        await changing;
        Assert.Equal(["mieux"], Texts(one));

        var refused = new TaskCompletionSource();
        changing = one.Change("id1", new What.Deleted(), () => refused.Task);
        Assert.IsType<Content.Deleted>(Assert.Single(one.Messages).Message.Content);
        refused.SetException(new Failure.Refused("network"));
        await Assert.ThrowsAsync<Failure.Refused>(() => changing);
        Assert.Equal(["mieux"], Texts(one));
    }

    [Fact]
    public void AQuoteIsFoundOrLost()
    {
        static Message Answer(long seq, string to) => Message(seq) with { ReplyTo = to };
        var asked = new List<string[]>();
        var found = Message(1, "vieux", fromMe: true);
        var one = new Discussion(
            "d", _ => Task.FromResult(new Page([Answer(60, "id1"), Answer(61, "perdu"), Answer(62, "id60")], true)),
            find: ids =>
            {
                asked.Add(ids);
                return Task.FromResult<Message[]>([found]);
            });
        one.Load();
        Assert.Equal(["id1", "perdu"], Assert.Single(asked));
        Assert.Equal("vieux", one.Quoted("id1")?.Text);
        Assert.True(one.IsLost("perdu") && !one.IsLost("id1") && !one.IsLost("inconnu"));
        Assert.Equal("m60", one.Quoted("id60")?.Text);
        one.Heard(News(changes: [new("d", "id1", true, new What.Deleted())]));
        Assert.IsType<Content.Deleted>(one.Quoted("id1")?.Content);
    }

    [Fact]
    public async Task FollowsAQuoteThroughOlderPages()
    {
        var one = new Discussion("d", Pages(() => 170));
        one.Load();
        Assert.True(await one.Reach("id30"));
        Assert.Equal("m21", Texts(one)[0]);
        Assert.False(await one.Reach("ailleurs"));
        Assert.Equal("m1", Texts(one)[0]);
    }

    [Fact]
    public void ASentFileKeepsItsPlace()
    {
        var one = new Discussion("d", Only(Message(1)));
        one.Load();
        var sent = Message(null, "photo", fromMe: true, id: "x");
        one.Posted(new("outgoing/1", "ailleurs", sent));
        one.Posted(new("outgoing/2", "d", sent with { Id = "programmé", At = 9_999 }));
        Assert.Equal(["m1"], Texts(one));
        one.Posted(new("outgoing/1", "d", sent));
        Assert.Equal("outgoing/1", one.Messages[^1].Key);
        one.Heard(News([Message(2, "photo", fromMe: true, id: "x")]));
        Assert.Equal("outgoing/1", one.Messages[^1].Key);
        Assert.Equal(2, one.Messages.Count);
    }
}
