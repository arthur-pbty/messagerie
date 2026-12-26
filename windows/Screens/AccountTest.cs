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
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Gone(Words.AccountLogoutTitle);
        desk.Click(Words.AccountLogout);
        desk.See(Words.AccountLogoutTitle);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.Gone(Words.AccountLogoutTitle);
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
