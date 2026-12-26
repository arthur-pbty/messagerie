using FlaUI.Core.WindowsAPI;
using Messagerie.Tests;

namespace Messagerie.Screens;

public class AccountTest
{
    /// <summary>Un gestionnaire de presse-papiers, un bureau à distance : l'app ne doit pas tomber avec lui.</summary>
    [Fact]
    public void AnotherProgramHoldsTheClipboard()
    {
        using var desk = new Desk();
        desk.SignUp("Léa");
        desk.Click(Words.Account);
        Assert.True(OpenClipboard(0), "le presse-papiers est déjà pris");
        try
        {
            desk.Click(Words.Copy);
            desk.See(Words.CopyFailed);
        }
        finally
        {
            CloseClipboard();
        }
        desk.See(Words.Copy);
        desk.Click(Words.Copy);
        desk.See(Words.Copied);
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool OpenClipboard(nint window);

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool CloseClipboard();

    [Fact]
    public void SignUpThenComeBack()
    {
        using var desk = new Desk();
        desk.SignUp("Léa");
        desk.See(Words.ConversationsEmpty);
        desk.Picture("discussions-vide");
        desk.Close();
        desk.Open();
        desk.See(Words.ConversationsEmpty);
    }

    /// <summary>Tuée avant d'avoir noté le code : elle rouvre dessus.</summary>
    [Fact]
    public void TheCodeWaitsToBeNoted()
    {
        using var desk = new Desk();
        desk.Click(Words.WelcomeSignUp);
        desk.Write(Words.SignUpName, "Léa");
        desk.Write(Words.Password, Computer.Password);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.SaveCodeTitle);
        Assert.False(desk.Button(Words.Next).IsEnabled);
        desk.Kill();
        desk.Open();
        desk.See(Words.SaveCodeTitle);
    }

    [Fact]
    public async Task SettingsAreTheSameOnEveryDevice()
    {
        using var other = new Computer();
        var me = new Computer();
        var account = await me.SignUp("Léa");
        Assert.Null(await other.Do(session => session.Submit(engine => engine.Login(account.Id, Computer.Password))));
        me.Do(session => session.Close());
        using var desk = new Desk(me.Dir);
        async Task Elsewhere(bool presence, uint? keep)
        {
            for (var tries = 0; ; tries++, await Task.Delay(100, TestContext.Current.CancellationToken))
            {
                var now = await other.Do(session => session.Ask(engine => engine.Settings()));
                if ((now.Presence, now.Keep) == (presence, keep)) return;
                Assert.True(tries < 100, $"sur l'autre appareil : {now}");
            }
        }

        desk.Click(Words.Account);
        var none = Words.StorageUse(Words.Size(0), "");
        desk.Until("la place prise", () => desk.Texts().FirstOrDefault(one => one.StartsWith(none[..^1], StringComparison.Ordinal)));
        var presence = desk.See(Words.Presence).Patterns.Toggle.Pattern;
        Assert.Equal(FlaUI.Core.Definitions.ToggleState.On, presence.ToggleState.Value);
        presence.Toggle();
        await Elsewhere(false, null);

        // Plus court : elle demande d'abord.
        desk.Pick("7\u00A0jours");
        desk.Click(Words.Apply);
        var asked = Words.ShortenTitle("7\u00A0jours");
        desk.See(asked);
        desk.Picture("garder-moins");
        desk.Answer(asked, Words.Cancel);
        await Elsewhere(false, null);
        // Au clavier : la page descend jusqu'au bouton.
        desk.See(Words.Presence).Focus();
        desk.Until("le clavier sur la case", () => desk.Focused == Words.Presence ? desk : null);
        Desk.Press(VirtualKeyShort.TAB);
        desk.Until("le clavier sur la durée", () => desk.Focused == "7\u00A0jours" ? desk : null);
        Desk.Press(VirtualKeyShort.TAB);
        desk.Until("le clavier sur le bouton", () => desk.Focused == Words.Apply ? desk : null);
        desk.OnScreen(Words.Apply);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Answer(asked, Words.ShortenAction);
        // La page n'a pas bougé : on le voit.
        desk.OnScreen(Words.Done);
        desk.Gone(Words.Apply);
        desk.Until("le clavier sur ce choix", () => desk.Focused == "7\u00A0jours" ? desk : null);
        Assert.True(desk.IsOnScreen(Words.Done));
        await Elsewhere(false, 7 * 86_400);
        desk.Picture("reglages");
        // Plus long : rien à craindre.
        desk.Pick(Words.KeepForever);
        desk.Gone(Words.Done);
        desk.Click(Words.Apply);
        desk.See(Words.Done);
        await Elsewhere(false, null);

        // Plus long que ce que montre cet écran, mais l'autre appareil garde tout depuis : elle demande.
        Assert.Null(await other.Do(session => session.Attempt(engine => engine.KeepMessages(7 * 86_400))));
        desk.Click(Words.Back);
        desk.Click(Words.Account);
        desk.Until("7 jours", () => desk.See("7\u00A0jours").Patterns.SelectionItem.Pattern.IsSelected.Value ? desk : null);
        Assert.Null(await other.Do(session => session.Attempt(engine => engine.KeepMessages(null))));
        desk.Pick("30\u00A0jours");
        desk.Click(Words.Apply);
        desk.Answer(Words.ShortenTitle("30\u00A0jours"), Words.Cancel);

        // Changé ailleurs, relu en revenant.
        Assert.Null(await other.Do(session => session.Attempt(engine => engine.ShowPresence(true))));
        desk.Click(Words.Back);
        desk.Click(Words.Account);
        desk.Until("la case cochée", () => desk.See(Words.Presence).Patterns.Toggle.Pattern.ToggleState.Value == FlaUI.Core.Definitions.ToggleState.On ? desk : null);
    }

    [Fact]
    public void LogOutThenBackIn()
    {
        using var desk = new Desk();
        var id = desk.SignUp("Léa");
        desk.Click(Words.Account);
        desk.See(Words.AccountCurrent);
        desk.Picture("compte");
        desk.Click(Words.AccountLogout);
        desk.See(Words.AccountLogoutTitle);
        desk.Picture("deconnexion");
        // Entrée garde le compte.
        desk.Until("le clavier sur la question", () => desk.Focused == Words.AccountStay ? desk : null);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Gone(Words.AccountLogoutTitle);
        // Échap aussi, même pressé avant qu'elle ait pris le clavier.
        for (var i = 0; i < 6; i++)
        {
            desk.Click(Words.AccountLogout);
            desk.See(Words.AccountLogoutTitle);
            Thread.Sleep(i * 10);
            Desk.Press(VirtualKeyShort.ESCAPE);
            desk.Gone(Words.AccountLogoutTitle);
        }
        desk.See(Words.AccountDevices);
        desk.Click(Words.AccountLogout);
        desk.Answer(Words.AccountLogoutTitle, Words.AccountLogout);

        desk.Click(Words.WelcomeLogin);
        // Sans tiret, en minuscules : elle s'y retrouve.
        desk.Write(Words.YourId, id.Replace("-", "").ToLowerInvariant());
        desk.Write(Words.Password, "pas le bon mot de passe");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.ErrorCredentialsLogin);
        desk.Until("le clavier de retour dans le champ", () => desk.Focused == Words.Password ? desk : null);
        Desk.Press(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_A);
        desk.Write(Words.Password, Computer.Password);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.ConversationsEmpty);
    }

    [Fact]
    public void Delete()
    {
        using var desk = new Desk();
        desk.SignUp("Léa");
        desk.Click(Words.Account);
        desk.Click(Words.AccountDelete);
        desk.Write(Words.Password, Computer.Password);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.DeleteDone);
        desk.See(Words.WelcomeTitle);
    }

    /// <summary>De la bienvenue au compte créé, sans la souris.</summary>
    [Fact]
    public void KeyboardOnly()
    {
        using var desk = new Desk();
        desk.See(Words.WelcomeTitle);
        desk.Until("le clavier sur le premier bouton", () => desk.Focused == Words.WelcomeSignUp ? desk : null);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Until("le clavier dans le nom", () => desk.Focused == Words.SignUpName ? desk : null);
        FlaUI.Core.Input.Keyboard.Type("Léa");
        Desk.Press(VirtualKeyShort.TAB);
        desk.Until("le clavier dans le mot de passe", () => desk.Focused == Words.Password ? desk : null);
        FlaUI.Core.Input.Keyboard.Type(Computer.Password);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.SaveCodeTitle);
        for (var i = 0; i < 5 && desk.Focused != Words.SaveCodeConfirm; i++) Desk.Press(VirtualKeyShort.TAB);
        Desk.Press(VirtualKeyShort.SPACE);
        desk.Until("le bouton actif", () => desk.Button(Words.Next).IsEnabled ? desk : null);
        Desk.Press(VirtualKeyShort.TAB);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.ConversationsEmpty);
    }
}
