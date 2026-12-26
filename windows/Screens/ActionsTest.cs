using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;
using Messagerie.Native;
using Messagerie.Tests;

namespace Messagerie.Screens;

/// <summary>Ce qu'on fait d'un message.</summary>
public class ActionsTest
{
    private static Message? One(Session session, Discussion discussion, string text) =>
        discussion.Messages.Select(one => one.Message).LastOrDefault(one => one.Text == text && one.Seq != null);

    /// <summary>La citation mène au message cité, même s'il faut lire des pages d'avant.</summary>
    [Fact]
    public async Task AnsweringAndFollowing()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, [.. Enumerable.Range(1, 80).Select(one => $"Message {one}")]);
        var (his, answers) = friend.Talk(friend.Id());
        friend.Until("ses messages", _ => his.Messages.Count > 0);
        Assert.True(await friend.Do(_ => his.Reach(his.Messages[0].Message.Id)));
        while (friend.Get(_ => his.More))
        {
            friend.Do(_ => his.Older());
            friend.Until("la page", _ => !his.Loading);
        }
        var first = friend.Get(session => One(session, his, "Message 1"))!;
        var id = friend.Id();
        friend.Do(session => (session.Draft(id).Text, session.Draft(id).ReplyTo) = ("Je parlais de ça", first.Id));
        Assert.Null(await friend.Do(_ => answers.Send()));

        desk.OnScreen("Je parlais de ça");
        desk.Picture("citation");
        desk.Click(Words.InReplyTo("Paul", "Message 1"));
        desk.OnScreen("Message 1");
        desk.Picture("citation-suivie", settle: 200);
        desk.Click(Words.Down);

        desk.Act("Je parlais de ça", Words.Reply);
        desk.See(Words.Replying("Paul"));
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
        Keyboard.Type("Ah oui");
        desk.Picture("repondre");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Gone(Words.Replying("Paul"));
        var asked = friend.Get(session => One(session, his, "Je parlais de ça"))!;
        friend.Until("la réponse", session => One(session, his, "Ah oui")?.ReplyTo == asked.Id);
        // Commencée, puis abandonnée. Échap ne ferme pas la discussion.
        desk.Act("Je parlais de ça", Words.Reply);
        desk.See(Words.StopReplying);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.Gone(Words.StopReplying);
        Assert.NotNull(desk.Find(Words.Card));
    }

    [Fact]
    public async Task Reacting()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["On mange ?"]);
        var (his, answers) = friend.Talk(friend.Id());
        void Until(string what, params Reaction[] all) => friend.Until(
            what, session => One(session, his, "On mange ?")?.Reactions is { } now && now.ToHashSet().SetEquals(all));

        desk.Menu("On mange ?");
        desk.Picture("menu");
        desk.Click("👍");
        desk.See(Words.Reacted("👍", friend: false, me: true, "Paul"));
        Until("👍", new Reaction(false, "👍"));
        var message = friend.Get(session => One(session, his, "On mange ?"))!;
        Assert.Null(await friend.Do(_ => answers.React(message, "👍")));
        desk.See(Words.Reacted("👍", friend: true, me: true, "Paul"));
        desk.Act("On mange ?", "❤️");
        desk.See(Words.Reacted("❤️", friend: false, me: true, "Paul"));
        desk.Picture("reactions");
        Until("❤️", new Reaction(false, "❤️"), new(true, "👍"));
        // Toucher la sienne la retire, toucher celle de l'ami la reprend.
        desk.Click(Words.Reacted("❤️", friend: false, me: true, "Paul"));
        Until("plus de ❤️", new Reaction(true, "👍"));
        desk.Click(Words.Reacted("👍", friend: true, me: false, "Paul"));
        Until("👍 à deux", new Reaction(true, "👍"), new(false, "👍"));

        desk.Act("On mange ?", Words.OtherEmoji);
        desk.Write(Words.Emoji, "a");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.NotEmoji);
        desk.Picture("autre-emoji");
        Desk.Press(VirtualKeyShort.BACK);
        Keyboard.Type("🎉");
        Until("🎉", new Reaction(true, "👍"), new(false, "🎉"));
        desk.Gone(Words.Emoji);
    }

    [Fact]
    public async Task Editing()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Demain ?"]);
        var (his, _) = friend.Talk(friend.Id());
        desk.Write(Words.Write, "Rendez-vous à 8 h");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See("Rendez-vous à 8 h");
        friend.Until("le message", session => One(session, his, "Rendez-vous à 8 h") != null);
        desk.Write(Words.Write, "Et aussi");

        desk.Act("Rendez-vous à 8 h", Words.Edit);
        desk.See(Words.Editing);
        desk.Until("le texte à modifier", () => desk.Field(Words.Write).Text == "Rendez-vous à 8 h" ? desk : null);
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
        Desk.Press(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_A);
        Keyboard.Type("Rendez-vous à 9 h");
        desk.Picture("modifier");
        Desk.Press(VirtualKeyShort.ENTER);
        friend.Until("modifié", session => One(session, his, "Rendez-vous à 9 h")?.Edited == true);
        desk.Gone(Words.Editing);
        // Ce qui était commencé revient.
        Assert.Equal("Et aussi", desk.Field(Words.Write).Text);

        desk.Act("Rendez-vous à 9 h", Words.Edit);
        desk.See(Words.StopEditing);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.Gone(Words.StopEditing);
        Assert.Equal("Et aussi", desk.Field(Words.Write).Text);
        // On ne modifie que ce qu'on a écrit.
        desk.Menu("Demain ?");
        desk.See(Words.Reply);
        Assert.Null(desk.Find(Words.Edit));
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.Gone(Words.Reply);
        Assert.NotNull(desk.Find(Words.Card));
    }

    [Fact]
    public async Task Deleting()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Un secret"]);
        var (his, _) = friend.Talk(friend.Id());
        desk.Write(Words.Write, "Une bêtise");
        Desk.Press(VirtualKeyShort.ENTER);
        friend.Until("le message", session => One(session, his, "Une bêtise") != null);

        desk.Act("Un secret", Words.Delete);
        desk.See(Words.ForMeUse("Paul"));
        Assert.Null(desk.Find(Words.ForAll));
        desk.Answer(Words.DeleteMessageTitle, Words.ForMe);
        desk.Until("la disparition", () => desk.Said("Un secret") ? null : desk);

        desk.Act("Une bêtise", Words.Delete);
        desk.Until("ce que fait « Pour tous »", () => desk.Texts().Any(one => one.EndsWith(Words.ForAllUse("Paul"), StringComparison.Ordinal)) ? desk : null);
        desk.Picture("supprimer");
        desk.Answer(Words.DeleteMessageTitle, Words.ForAll);
        desk.Until("« Message supprimé »", () => desk.Said("Message supprimé") ? desk : null);
        friend.Until("supprimé", _ => his.Messages.Any(one => one.Message.Content is Content.Deleted));
        // Il a gardé le sien.
        Assert.NotNull(friend.Get(session => One(session, his, "Un secret")));
    }

    [Fact]
    public async Task Scheduling()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Coucou"]);
        var (his, _) = friend.Talk(friend.Id());
        var first = true;
        void Plan()
        {
            desk.Click(Words.Attach);
            if (first) desk.Picture("joindre");
            first = false;
            desk.Choose(Words.Schedule);
        }
        Plan();
        desk.See(Words.ScheduleNoMessage);

        desk.Write(Words.Write, "Bon anniversaire");
        Plan();
        desk.Click(Words.NextMonday, Words.Monday, Words.Tomorrow);
        desk.Picture("programmer");
        desk.Start(Words.ScheduleFor(""));
        desk.Gone(Words.ScheduleDay);
        desk.Click(Words.ScheduledCount(1));
        desk.See(Words.ScheduledTo("Paul"));
        desk.See("Bon anniversaire");
        desk.Picture("programmes");
        // La page change, mais le clavier est dans la liste des discussions : il y reste.
        desk.Button(Words.Account).Focus();
        await friend.Says("Tu fais quoi ?");
        desk.OnScreen("Tu fais quoi ?");
        Thread.Sleep(500);
        Assert.Equal(Words.Account, desk.Focused);
        desk.Click(Words.Edit);
        desk.Write(Words.ScheduleMessage, "Joyeux ");
        desk.Picture("programmer-changer");
        desk.Start(Words.ScheduleFor(""));
        desk.Gone(Words.ScheduleDay);
        desk.Until("le nouveau texte", () => desk.Texts().Any(one => one.Contains("Joyeux")) ? desk : null);
        desk.Click(Words.SendNow);
        desk.See(Words.Sent);
        desk.See(Words.ScheduledEmpty);
        friend.Until("reçu", _ => his.Messages.Any(one => one.Message.Text.Contains("Joyeux", StringComparison.Ordinal)));
        desk.Click(Words.Back);

        desk.Write(Words.Write, "Finalement non");
        Plan();
        desk.Start(Words.ScheduleFor(""));
        desk.Gone(Words.ScheduleDay);
        desk.Click(Words.ScheduledCount(1));
        desk.Click(Words.Delete);
        desk.Answer(Words.UnscheduleTitle, Words.Delete);
        desk.See(Words.MessageRemoved);
        desk.See(Words.ScheduledEmpty);
        desk.Click(Words.Back);
        desk.See(Words.Card);
        Assert.Null(desk.Find(Words.ScheduledCount(1)));
    }

    [Fact]
    public async Task Vanishing()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Coucou"]);
        desk.Click(Words.Card);
        desk.See(Words.TimerHint("Paul"));
        desk.Pick(Dates.Duration(3_600));
        desk.Button(Words.Apply).Focus();
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Gone(Words.Apply);
        desk.Until("le clavier sur ce choix", () => desk.Focused == Dates.Duration(3_600) ? desk : null);
        desk.Picture("ephemeres");
        desk.Click(Words.Back);
        desk.See(Words.Vanishing(Dates.Duration(3_600)));
        friend.Until("le réglage", session => session.Conversations[0].Lasts == 3_600);
        desk.Write(Words.Write, "Ne reste pas");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Until("éphémère", () => desk.Texts().Any(one => one.EndsWith(Words.MessageVanishing, StringComparison.Ordinal)) ? desk : null);
        desk.Picture("ephemere");
    }

    /// <summary>Sans souris : des messages au menu, du menu à la réponse.</summary>
    [Fact]
    public async Task WithTheKeyboardAlone()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Le premier", "Le deuxième", "Le dernier"]);
        var (his, _) = friend.Talk(friend.Id());
        void On(string text) => desk.Until($"le clavier sur « {text} »", () => desk.Focused.StartsWith(Words.Said("Paul", text), StringComparison.Ordinal) ? desk : null);
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
        desk.Backwards(() => desk.Focused.StartsWith("Paul", StringComparison.Ordinal));
        On("Le dernier");
        Desk.Press(VirtualKeyShort.UP);
        On("Le deuxième");
        Desk.Press(VirtualKeyShort.APPS);
        desk.Until("le clavier dans le menu", () => desk.Focused == "👍" ? desk : null);
        Desk.Press(VirtualKeyShort.ESCAPE);
        On("Le deuxième");
        Desk.Press(VirtualKeyShort.SHIFT, VirtualKeyShort.F10);
        desk.Until("le clavier dans le menu", () => desk.Focused == "👍" ? desk : null);
        Desk.Press(VirtualKeyShort.DOWN);
        desk.Until("le clavier sur Répondre", () => desk.Focused == Words.Reply ? desk : null);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
        Keyboard.Type("Celui-là");
        Desk.Press(VirtualKeyShort.ENTER);
        var second = friend.Get(session => One(session, his, "Le deuxième"))!;
        friend.Until("la réponse", session => One(session, his, "Celui-là")?.ReplyTo == second.Id);
    }
}
