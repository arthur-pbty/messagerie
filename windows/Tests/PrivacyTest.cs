namespace Messagerie.Tests;

public class PrivacyTest
{
    [Fact]
    public async Task WhatIsChosenHereIsSeenElsewhere()
    {
        using var pc = new Computer();
        using var other = new Computer();
        var account = await pc.SignUp("Léa");
        Assert.Null(await other.Do(session => session.Submit(engine => engine.Login(account.Id, Computer.Password))));
        var (here, there) = (pc.Get(session => new Privacy(session)), other.Get(session => new Privacy(session)));
        await pc.Do(_ => here.Read());
        Assert.Equal((true, null, null, false), (here.Known!.Presence, here.Known.Keep, here.Failure, here.Shortens));
        Assert.Equal(0, here.Storage!.Used);
        Assert.True(here.Storage.Limit > 0);

        await pc.Do(_ => here.Show(false));
        await other.Do(_ => there.Read());
        Assert.False(there.Known!.Presence);

        // Plus court : on prévient. Le même, ou plus long : non.
        pc.Do(_ => here.Keep = 7 * 86_400);
        Assert.True(here.Shortens);
        Assert.Null(await pc.Do(_ => here.Apply()));
        Assert.Equal((7u * 86_400, true, false), (here.Known!.Keep, here.Saved, here.Shortens));
        pc.Do(_ => here.Keep = 86_400);
        Assert.Equal((true, false), (here.Shortens, here.Saved));
        pc.Do(_ => here.Keep = 30 * 86_400);
        Assert.False(here.Shortens);
        pc.Do(_ => here.Keep = null);
        Assert.False(here.Shortens);

        // Relu, un choix en cours reste ; sinon, celui de l'autre appareil arrive.
        await pc.Do(_ => here.Read());
        Assert.Equal((null, 7u * 86_400), (here.Keep, here.Known!.Keep));
        await other.Do(_ => there.Read());
        Assert.Equal((7u * 86_400, 7u * 86_400), (there.Keep, there.Known!.Keep));
    }

    [Fact]
    public async Task WhatIsRefusedComesBack()
    {
        using var pc = new Computer();
        var privacy = pc.Get(session => new Privacy(session));
        await pc.Do(_ => privacy.Read());
        Assert.Null(privacy.Known);
        Assert.NotNull(privacy.Failure);

        await pc.SignUp("Léa");
        await pc.Do(_ => privacy.Read());
        Assert.Null(privacy.Failure);
        Assert.Null(await pc.Do(session => session.Attempt(engine => session.Leaving(engine.Logout))));
        await pc.Do(_ => privacy.Show(false));
        Assert.True(privacy.Known!.Presence);
        Assert.NotNull(privacy.Failure);
        pc.Do(_ => privacy.Keep = 86_400);
        Assert.NotNull(await pc.Do(_ => privacy.Apply()));
        Assert.Equal((null, false), (privacy.Known!.Keep, privacy.Saved));
        // Ce qu'on savait reste à l'écran.
        await pc.Do(_ => privacy.Read());
        Assert.True(privacy.Known!.Presence);
    }
}
