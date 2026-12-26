using Messagerie.Native;
using Messagerie.Tests;

namespace Messagerie.Screens;

/// <summary>Se connecter en montrant un QR code à son téléphone.</summary>
public sealed class ArrivalTest
{
    [Fact]
    public async Task APhoneLetsThisComputerIn()
    {
        using var phone = new Computer();
        await phone.SignUp("Léa");
        using var desk = new Desk();
        desk.Click(Words.WelcomeLogin);
        desk.Click(Words.ArrivalOpen);
        desk.See(Words.ArrivalThird);
        desk.Picture("qr-connexion");
        // Le téléphone vise l'écran.
        var code = desk.Scan(Words.ArrivalQr);
        Assert.Equal(Environment.MachineName, MessagerieMethods.NewDeviceName(code));
        Assert.Null(await phone.Do(session => session.Attempt(engine => engine.Welcome(code, Computer.Password))));
        desk.See(Words.Conversations);
        desk.Click(Words.Account);
        desk.See("Léa");
    }

    [Fact]
    public void WithoutNetworkItSaysSo()
    {
        using var wire = new Wire();
        using var desk = new Desk(server: wire.Server);
        desk.Click(Words.WelcomeLogin);
        wire.Cut = true;
        desk.Click(Words.ArrivalOpen);
        desk.See(Words.Error("network"));
        wire.Cut = false;
        desk.Click(Words.Retry);
        desk.See(Words.ArrivalThird);
        // Le code déjà affiché reste bon.
        wire.Cut = true;
        Thread.Sleep(5000);
        Assert.NotNull(desk.Find(Words.ArrivalThird));
        desk.Click(Words.Back);
        desk.See(Words.LoginSubmit);
    }
}
