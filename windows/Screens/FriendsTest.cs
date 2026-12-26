using FlaUI.Core.WindowsAPI;
using Messagerie.Tests;

namespace Messagerie.Screens;

public class FriendsTest
{
    /// <summary>L'ami vient par le lien de l'app, et la discussion s'ouvre toute seule.</summary>
    [Fact]
    public async Task TheLinkBringsAFriend()
    {
        using var friend = new Computer();
        using var desk = new Desk();
        await friend.SignUp("Paul");
        desk.SignUp("Léa");
        desk.Click(Words.Add);
        var link = desk.Until("le lien", () => desk.Field(Words.AddLink).Text is { Length: > 0 } made ? made : null);
        Assert.StartsWith($"{Computer.Server}/#ami/", link);
        desk.See(Words.AddQr);
        desk.Picture("ajouter");

        friend.Do(session => session.OpenLink(Links.Invitation(link, Computer.Server)!));
        friend.Until("Léa", session => session.Invitation is Received.Open { From.Name: "Léa" });
        friend.Do(session => session.Accept());
        desk.See(Words.ConversationEmpty);
        desk.See("Paul");
        desk.Picture("discussion-vide");
        // On peut écrire tout de suite.
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
    }

    [Fact]
    public async Task APastedLinkAsksFirst()
    {
        using var friend = new Computer();
        using var desk = new Desk();
        await friend.SignUp("Paul");
        desk.SignUp("Léa");
        desk.Click(Words.Add);
        desk.Write(Words.Received, "bonjour");
        desk.Click(Words.ReceivedOpen);
        desk.See(Words.ReceivedWrong);
        Desk.Press(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_A);
        desk.Write(Words.Received, $"{Computer.Server}/#ami/{await friend.Invite()}");
        desk.Click(Words.ReceivedOpen);
        desk.See(Words.InvitedTitle("Paul"));
        desk.Picture("invitation");
        desk.Centered(Words.InvitedAccept);
        desk.Click(Words.InvitedAccept);
        desk.See(Words.ConversationEmpty);
        friend.Until("Léa", session => session.Conversations.Any(one => one.Name == "Léa"));
    }

    [Fact]
    public async Task TheCardNamesAndRemoves()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        desk.Click(Words.Card);
        desk.See(Words.FriendCode);
        desk.Picture("fiche");
        // Le Narrateur lit l'aide du champ, et pas une erreur vide.
        Assert.Equal(Words.FriendNicknameHint, desk.Field(Words.FriendNickname).Properties.HelpText.Value);
        desk.Write(Words.FriendNickname, "Popol");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.FriendRemove("Popol"));
        desk.Click(Words.FriendRemove("Popol"));
        desk.Answer(Words.FriendRemoveTitle("Popol"), Words.FriendRemoveAction);
        friend.Until("la fin", session => session.Conversations.Any(one => !one.AreFriends()));
    }
}

internal static class Talk
{
    /// <summary>
    /// Léa, dont la discussion avec Paul est ouverte à l'écran. Leurs comptes sont faits sans
    /// l'écran, qui a ses propres essais.
    /// </summary>
    /// <param name="before">Ce que Paul a écrit avant qu'elle ouvre l'app.</param>
    public static async Task<Desk> With(Computer friend, string[]? before = null, string name = "Paul", Wire? wire = null,
        params (string Name, string Value)[] with)
    {
        var me = await Befriended(friend, name);
        foreach (var text in before ?? []) await friend.Says(text);
        return Opened(me, wire?.Server, before?.LastOrDefault(), with);
    }

    /// <summary>L'ordinateur de Léa, amie avec `friend`, sans rien d'ouvert.</summary>
    private static async Task<Computer> Befriended(Computer friend, string name)
    {
        await friend.SignUp(name);
        var invited = await friend.Invite();
        var me = new Computer();
        await me.SignUp("Léa");
        me.Do(session => session.OpenLink(invited));
        me.Until("l'invitation", session => session.Invitation is Received.Open);
        me.Do(session => session.Accept());
        me.Until("la discussion", session => session.Conversations.Count == 1);
        me.Do(session => session.Close());
        friend.Until("Léa", session => session.Conversations.Count == 1);
        return me;
    }

    private static Desk Opened(Computer one, string? server, string? last, (string Name, string Value)[] with)
    {
        var desk = new Desk(one.Dir, server, with);
        desk.Until("la discussion", () => desk.Lines().FirstOrDefault()).Click();
        desk.See(last ?? Words.ConversationEmpty);
        return desk;
    }

    /// <summary>Léa et Paul, chacun devant son app, leur discussion ouverte.</summary>
    public static async Task<(Desk Lea, Desk Paul)> Both(params (string Name, string Value)[] with)
    {
        var paul = new Computer();
        var lea = await Befriended(paul, "Paul");
        paul.Do(session => session.Close());
        return (Opened(lea, null, null, with), Opened(paul, null, null, with));
    }

    public static string Id(this Computer friend) => friend.Get(session => session.Conversations[0].Id);

    public static async Task Says(this Computer friend, string text)
    {
        var id = friend.Id();
        Assert.Null(await friend.Do(session => session.Attempt(engine => engine.Send(id, new(text, null, null, null)))));
    }
}
