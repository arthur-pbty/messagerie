using FlaUI.Core.Definitions;
using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;
using Messagerie.Tests;

namespace Messagerie.Screens;

public class MessagesTest
{
    [Fact]
    public async Task TheyTalk()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);

        desk.Write(Words.Write, "Salut Paul");
        Desk.Press(VirtualKeyShort.SHIFT, VirtualKeyShort.ENTER);
        Keyboard.Type("Ça va ?");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See("Salut Paul\nÇa va ?");
        Assert.Equal("", desk.Field(Words.Write).Text);
        friend.Until("le message", session => session.Conversations[0].Unread == 1);

        // Lu par Paul : l'app le dit.
        var id = friend.Id();
        Assert.Null(await friend.Do(session => session.Attempt(engine => engine.MarkRead(id))));
        desk.See(Words.Read);

        await friend.Says("Oui, et toi ? Regarde https://arthurp.fr/photos, c'est nous.");
        desk.See("https://arthurp.fr/photos");
        // Windows refuse ces adresses : elles restent un simple texte, et l'app ouverte.
        await friend.Says("Fini à https://exemple.fr/100% ou https://xn--a/ ?");
        desk.Until("le texte", () => desk.Said("Fini à https://exemple.fr/100% ou https://xn--a/ ?") ? desk : null);
        // Lu parce que Léa regarde la discussion.
        friend.Until("lu par Léa", session => session.Conversations[0].FriendRead >= 3);
        await friend.Says("On se voit demain ?");
        desk.See("On se voit demain ?");
        desk.Picture("discussion");
    }

    /// <summary>L'app fermée avec sa croix, sans avoir envoyé.</summary>
    [Fact]
    public async Task ClosingKeepsWhatWasStarted()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        desk.Write(Words.Write, "Je voulais te dire");
        desk.Until("le texte écrit", () => desk.Field(Words.Write).Text == "Je voulais te dire" ? desk : null);
        desk.Close();
        desk.Open();
        desk.See(Words.Conversations);
        desk.Until("la discussion", () => desk.Lines().FirstOrDefault()).Click();
        desk.Until("le texte gardé", () => desk.Field(Words.Write).Text == "Je voulais te dire" ? desk : null);
        // On reprend là où on en était, pas au début.
        desk.Write(Words.Write, " bonjour");
        desk.Until("la suite", () => desk.Field(Words.Write).Text == "Je voulais te dire bonjour" ? desk : null);
    }

    /// <summary>Réduite, elle reçoit et envoie toujours.</summary>
    [Fact]
    public async Task AMinimizedAppStillListens()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        desk.Window.Patterns.Window.Pattern.SetWindowVisualState(WindowVisualState.Minimized);
        // Le temps de finir ce qui était en cours.
        await Task.Delay(1_500, TestContext.Current.CancellationToken);
        await friend.Says("Tu es là ?");
        desk.See("Tu es là ?");
        // Reçu, mais pas lu : personne ne regarde.
        Assert.True(friend.Get(session => session.Conversations[0].FriendRead is null or < 1));
        desk.Window.Patterns.Window.Pattern.SetWindowVisualState(WindowVisualState.Normal);
        desk.Front();
        friend.Until("lu", session => session.Conversations[0].FriendRead >= 1);
    }

    /// <summary>Une discussion fermée garde ce qu'on y écrivait, et compte les messages.</summary>
    [Fact]
    public async Task WhatIsWrittenStays()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        desk.Write(Words.Write, "Pas encore fini");
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.See(Words.ConversationsChoose);
        await friend.Says("Coucou");
        var line = desk.Until("la ligne non lue", () => desk.Lines().FirstOrDefault(one => one.Name.StartsWith("Paul, 1 message non lu, Coucou, ", StringComparison.Ordinal)));
        desk.Picture("liste-non-lue");
        // Entrée rouvre la discussion d'où l'on vient.
        desk.Until("le clavier sur la ligne", () => desk.Focused == line.Name ? desk : null);
        Desk.Press(VirtualKeyShort.ENTER);
        Assert.Equal("Pas encore fini", desk.Field(Words.Write).Text);
        desk.Until("la ligne lue", () => desk.Lines().FirstOrDefault(one => one.Name.StartsWith("Paul, Coucou, ", StringComparison.Ordinal)));
    }

    /// <summary>En remontant, les anciens messages arrivent. Un nouveau ne fait pas perdre sa place.</summary>
    [Fact]
    public async Task ALongDiscussion()
    {
        using var friend = new Computer();
        // Une page en fait 50, et le serveur en accepte 100 d'un coup.
        using var desk = await Talk.With(friend, [.. Enumerable.Range(1, 90).Select(one => $"Message {one}")]);
        desk.OnScreen("Message 90");
        Assert.Null(desk.Find("Message 1"));
        var list = desk.See(Words.Messages).BoundingRectangle;
        Mouse.MoveTo(list.Left + list.Width / 2, list.Top + list.Height / 2);
        for (var i = 0; i < 100 && !desk.IsOnScreen("Message 1"); i++)
        {
            Mouse.Scroll(10);
            Thread.Sleep(50);
        }
        desk.OnScreen("Message 1");
        await friend.Says("Le dernier");
        desk.See(Words.Arrived);
        desk.OnScreen("Message 1");
        desk.Picture("nouveau-message");
        desk.Click(Words.Arrived);
        desk.OnScreen("Le dernier");
        desk.Gone(Words.Down);
    }

    /// <summary>Le message est peint dès qu'il est dans la liste, sans fondu qui le retarde.</summary>
    [Fact]
    public async Task AMessageShowsAtOnce()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, ["Coucou"]);
        desk.Write(Words.Write, "Me voilà");
        Desk.Press(VirtualKeyShort.ENTER);
        var said = desk.See("Me voilà").BoundingRectangle;
        var room = desk.Window.BoundingRectangle;
        // Dans le papier de la bulle, juste avant le texte.
        var paper = desk.Captured((said.Left - 5.0 - room.Left) / room.Width, (said.Top + said.Height / 2.0 - room.Top) / room.Height);
        Assert.True(paper.GetBrightness() < 0.6, $"la bulle est encore {paper}");
    }

    /// <summary>Agrandir, réduire ou étirer la fenêtre n'efface rien.</summary>
    [Fact]
    public async Task ResizingLosesNothing()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, name: new('W', 40));
        // Arrivés pendant que la discussion est ouverte.
        foreach (var text in new[] { new('a', 300), "Le deuxième", "Le dernier" }) await friend.Says(text);
        desk.OnScreen("Le deuxième");
        foreach (var (width, height) in new[] { (1200, 740), (820, 740), (1200, 600), (500, 700), (1000, 740) })
        {
            desk.Resize(width, height);
            Thread.Sleep(500);
            desk.Picture($"taille-{width}-{height}");
            // L'aperçu dans la liste de gauche dit la même chose : on ne regarde que la discussion.
            var list = desk.See(Words.Messages);
            var said = list.FindAllDescendants(find => find.ByControlType(ControlType.Text))
                .Where(one => one.Properties.IsOffscreen.ValueOrDefault == false)
                .ToLookup(one => one.Properties.Name.ValueOrDefault, one => one.BoundingRectangle);
            Assert.True(said["Le deuxième"].Any() && said["Le dernier"].Any(), $"il manque des messages à {width} × {height}");
            Assert.InRange(desk.Field(Words.Write).BoundingRectangle.Top - said["Le dernier"].First().Bottom, 0, 80);
        }
    }

    /// <summary>Un très long mot, un très long nom, des émojis : rien ne sort de l'écran, même en grandes lettres.</summary>
    [Theory]
    [InlineData(100)]
    [InlineData(225)]
    public async Task NothingOverflowsANarrowWindow(int letters)
    {
        using var friend = new Computer();
        using var scale = new Setting(Setting.Letters, "TextScaleFactor", letters);
        using var desk = await Talk.With(friend, name: new('W', 40));
        await friend.Says(new string('a', 300));
        await friend.Says("👨‍👩‍👧‍👦 Joyeux Noël à toute la famille, et à demain chez mamie");
        desk.Write(Words.Write, "Un message assez long pour prendre toute la largeur de la fenêtre, et même un peu plus");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(new string('a', 300));
        desk.Resize(1140, 740);
        desk.Picture("large");
        // Le texte, le titre et le champ forment une même colonne.
        var (first, last) = (desk.Button(Words.Card).BoundingRectangle, desk.Button(Words.VoiceRecord).BoundingRectangle);
        Assert.InRange(first.Right - last.Right, -2, 2);
        desk.Resize(400, 640);
        desk.Until("la flèche de retour", () => desk.Button(Words.Back) is { IsOffscreen: false } back ? back : null);
        desk.Picture("etroite");
        desk.Inside();
        desk.Resize(400, 440);
        desk.Picture("basse");
        desk.Inside();
        Assert.False(desk.Button(Words.VoiceRecord).IsOffscreen);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.See(Words.Add);
        desk.Picture("liste-etroite");
        desk.Inside();
        // En grandes lettres, la question prend toute la place avant la liste.
        desk.Click(Words.NotifyLater);
        desk.Until("la discussion", () => desk.Lines() is [{ IsOffscreen: false } first, ..] ? first : null).Click();
        desk.Click(Words.Card);
        desk.See(Words.FriendCode);
        // On la lit du début, même si son premier champ est plus bas.
        desk.Picture("fiche-etroite");
        Assert.Equal(Words.Back, desk.Focused);
        Assert.True(desk.IsOnScreen(Words.Back));
        desk.Inside();
    }
}
