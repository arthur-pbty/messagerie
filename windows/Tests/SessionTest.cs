using Messagerie.Native;

namespace Messagerie.Tests;

/// <summary>La session et le moteur, contre un vrai serveur.</summary>
public class SessionTest
{
    private static bool Shows<T>(Session session) where T : Screen => session.Screens[^1] is T;

    [Fact]
    public async Task AnAccountSurvivesTheClosing()
    {
        using var pc = new Computer();
        pc.Until("prête", session => session.Stage == Session.Stages.Ready);
        Assert.True(pc.Get(Shows<Screen.Welcome>));
        Assert.Equal("password_too_short", await pc.Do(session => session.Submit(engine => engine.Register("Léa", "court"))));
        Assert.Null(await pc.Do(session => session.Submit(engine => engine.Register("Léa", Computer.Password))));
        var code = pc.Until("le code", session => session.Account?.UnconfirmedCode);
        Assert.Equal(29, code.Length);

        // Fermée avant d'avoir noté le code : elle rouvre dessus.
        pc.Restart();
        Assert.Equal(code, pc.Until("le même code", session => session.Account?.UnconfirmedCode));
        Assert.Null(await pc.Do(session => session.Attempt(engine => engine.ConfirmCode())));
        pc.Until("le code confirmé", session => session.Account is { UnconfirmedCode: null });
        pc.Until("la liste", Shows<Screen.Conversations>);

        // Ce qu'elle garde ne se lit pas sans la clé.
        foreach (var file in Directory.GetFiles(pc.Dir, "messagerie.db*"))
        {
            using var kept = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            var bytes = new byte[kept.Length];
            kept.ReadExactly(bytes);
            Assert.Equal(-1, bytes.AsSpan().IndexOf("Léa"u8));
        }
    }

    [Fact]
    public async Task LeavingAndComingBack()
    {
        using var pc = new Computer();
        var account = await pc.SignUp("Tom");
        Assert.Null(await pc.Do(session => session.Attempt(engine => session.Leaving(engine.Logout))));
        pc.Until("l'accueil", session => session is { Account: null, Notice: null } && Shows<Screen.Welcome>(session));
        Assert.Equal("invalid_credentials", await pc.Do(session => session.Submit(engine => engine.Login(account.Id, "un autre mot de passe"))));
        Assert.Null(await pc.Do(session => session.Submit(engine => engine.Login(account.Id, Computer.Password))));
        pc.Until("la liste", session => session.Account?.Name == "Tom" && Shows<Screen.Conversations>(session));
    }

    [Fact]
    public async Task DisconnectedFromAnotherDevice()
    {
        using var pc = new Computer();
        using var other = new Computer();
        var account = await pc.SignUp("Tom");
        other.Until("prête", session => session.Stage == Session.Stages.Ready);
        Assert.Null(await other.Do(session => session.Submit(engine => engine.Login(account.Id, Computer.Password))));
        Device[] devices = [];
        Assert.Null(await other.Do(session => session.Attempt(async engine => devices = await engine.Devices())));
        var first = Assert.Single(devices, one => !one.Current);
        Assert.Equal("PC d'essai", first.Name);
        Assert.Null(await other.Do(session => session.Attempt(engine => engine.Disconnect(first.Id))));
        pc.Until("déconnecté", session => Shows<Screen.Login>(session) && session.Notice == Words.ErrorSessionRevoked);
    }

    [Fact]
    public async Task FriendsByLink()
    {
        using var lea = new Computer();
        using var tom = new Computer();
        await lea.SignUp("Léa");
        var secret = await lea.Invite();

        // Tom n'a pas encore de compte : le lien attend qu'il en crée un.
        tom.Until("prête", session => session.Stage == Session.Stages.Ready);
        tom.Do(session => session.OpenLink(secret));
        tom.Until("l'invitation", session => session.Invitation is Received.Open { From.Name: "Léa" });
        tom.Restart();
        tom.Until("l'invitation gardée", session => Shows<Screen.Invited>(session) && session.Invitation is Received.Open);
        await tom.SignUp("Tom");
        tom.Until("la discussion", Shows<Screen.Conversation>);
        lea.Until("l'amie", session => session.Conversations.Any(one => one.Name == "Tom" && one.AreFriends()));

        // Il ne sert qu'une fois, et le sien ne sert à rien.
        lea.Do(session => session.OpenLink(secret));
        lea.Until("refusé", session => session.Invitation is Received.Failed failed && Session.IsGone(failed.Error));
        lea.Do(session => session.Refuse());
        lea.Until("la liste", Shows<Screen.Conversations>);
        var again = await tom.Invite();
        lea.Do(session => session.OpenLink(again));
        lea.Until("déjà amis", session => session.Notice == Words.ErrorAlreadyFriends && Shows<Screen.Conversation>(session));

        // Ils s'écrivent.
        var id = lea.Get(session => session.Conversations[0].Id);
        var there = tom.Get(session => session.Conversations[0].Id);
        lea.Do(session => session.Wrote(id));
        tom.Until("elle écrit", session => session.Typing.Contains(there));
        var discussion = lea.Get(session => new Discussion(id, before => session.Ask(engine => engine.Messages(id, before))));
        lea.Do(session =>
        {
            session.Listen(discussion);
            discussion.Load();
        });
        await lea.Do(async session =>
        {
            await discussion.Send("Coucou 🙂", null, () => session.Ask(engine => engine.Send(id, new("Coucou 🙂", null, null, null))));
            return true;
        });
        tom.Until("le message", session => session.Conversations[0] is { Unread: 1, Last.Text: "Coucou 🙂" } && !session.Typing.Contains(there));
        lea.Until("arrivé", _ => discussion.Messages is [{ Message.State: State.Sent, Key: "written-0" }]);
        Assert.Null(await tom.Do(session => session.Attempt(engine => engine.MarkRead(there))));
        lea.Until("lu", session => session.Conversations[0].FriendRead != null);

        // Retiré, l'autre garde la discussion.
        Assert.Null(await tom.Do(session => session.Attempt(engine => engine.RemoveFriend(there))));
        tom.Until("sa discussion fermée", session => session.Conversations.Count == 0 && Shows<Screen.Conversations>(session));
        lea.Until("plus amis", session => session.Conversations[0].Friendship == Friendship.Removed);
    }

    [Fact]
    public async Task WhatCannotBeReadIsErasedOnlyWhenAsked()
    {
        using var pc = new Computer();
        await pc.SignUp("Léa");
        pc.Do(session => session.Close());
        await Task.Delay(500, TestContext.Current.CancellationToken);
        var file = Path.Combine(pc.Dir, "key");
        var damaged = System.IO.File.ReadAllBytes(file);
        damaged[^1] ^= 1;
        System.IO.File.WriteAllBytes(file, damaged);
        pc.Restart();
        pc.Until("en panne", session => session is { Stage: Session.Stages.Unavailable, Stuck: false });
        pc.Do(session => session.Open());
        pc.Until("bloquée", session => session is { Stage: Session.Stages.Unavailable, Stuck: true });
        Assert.Null(await pc.Do(session => session.StartOver()));
        pc.Until("neuve", session => session.Stage == Session.Stages.Ready && Shows<Screen.Welcome>(session));
    }
}
