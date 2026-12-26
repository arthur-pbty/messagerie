using FlaUI.Core.WindowsAPI;
using Messagerie.Tests;

namespace Messagerie.Screens;

public class OpeningTest
{
    [Fact]
    public void OpensOnTheWelcome()
    {
        using var desk = new Desk();
        desk.See(Words.WelcomeTitle);
        desk.Button(Words.WelcomeLogin);
        desk.Picture("bienvenue");
        desk.Centered(Words.WelcomeLogin);
        // Aucun bandeau vide sous l'enveloppe.
        desk.Until("le papier sous l'enveloppe", () => desk.Captured(across: 0.6, down: 0.38).GetBrightness() > 0.97 ? desk : null);
    }

    /// <summary>Le mot de passe de Windows remis à zéro, par exemple : la clé ne s'ouvre plus.</summary>
    [Fact]
    public async Task WhatCannotBeReadCanBeErased()
    {
        var before = new Computer();
        await before.SignUp("Léa");
        before.Do(session => session.Close());
        File.WriteAllBytes(Path.Combine(before.Dir, "key"), new byte[200]);

        using var desk = new Desk(before.Dir);
        desk.See(Words.UnavailableTitle);
        // C'est peut-être passager : d'abord réessayer.
        Assert.Null(desk.Find(Words.StartOver));
        desk.Click(Words.Retry);
        desk.Click(Words.StartOver);
        desk.Picture("repartir");
        desk.Answer(Words.StartOverTitle, Words.StartOverAction);
        desk.See(Words.WelcomeTitle);
    }

    /// <summary>Même sur un petit écran, rien ne passe sous la barre des tâches.</summary>
    [Fact]
    public void FitsTheScreen()
    {
        using var desk = new Desk();
        var room = System.Windows.Forms.Screen.PrimaryScreen!.WorkingArea;
        var at = desk.Window.BoundingRectangle;
        // Les bords invisibles d'une fenêtre dépassent de quelques points.
        Assert.True(at.Bottom <= room.Bottom + 8 && at.Right <= room.Right + 8, $"{at} dans {room}");
    }

    [Fact]
    public void OnlyOneAtATime()
    {
        using var desk = new Desk();
        desk.See(Words.WelcomeTitle);
        using var second = desk.Launch();
        Assert.True(second.WaitForExit(10_000), "la deuxième reste ouverte");
        Assert.Single(desk.Windows());
    }

    /// <summary>Un mot de passe à l'écran n'apparaît dans aucune capture.</summary>
    [Fact]
    public void SecretsAreNotInPictures()
    {
        using var desk = new Desk();
        desk.See(Words.WelcomeTitle);
        var flap = desk.Captured();
        desk.Click(Words.WelcomeSignUp);
        desk.See(Words.SignUpTitle);
        desk.Until("la fenêtre absente des captures", () => desk.Captured() != flap ? desk : null);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.See(Words.WelcomeTitle);
        desk.Until("la fenêtre de retour", () => desk.Captured() == flap ? desk : null);
    }
}
