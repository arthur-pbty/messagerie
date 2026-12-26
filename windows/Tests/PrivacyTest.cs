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

        // Entre-temps, l'autre appareil garde tout : 30 jours, plus long tout à l'heure, efface maintenant.
        pc.Do(_ => here.Keep = 30 * 86_400);
        other.Do(_ => there.Keep = null);
        Assert.Null(await other.Do(_ => there.Apply()));
        Assert.False(here.Shortens);
        Assert.Null(await pc.Do(_ => here.Check()));
        Assert.Equal((true, 30u * 86_400), (here.Shortens, here.Keep));
    }

    [Fact]
    public async Task TheLastChoiceWins()
    {
        using var pc = new Computer();
        await pc.SignUp("Léa");
        var privacy = pc.Get(session => new Privacy(session));
        await pc.Do(_ => privacy.Read());
        // Relu pendant que le choix part : la réponse d'avant ne le défait pas.
        var seen = new List<bool>();
        pc.Do(_ => privacy.PropertyChanged += (_, _) => seen.Add(privacy.Known!.Presence));
        await pc.Do(_ => Task.WhenAll(privacy.Read(), privacy.Show(false), privacy.Read()));
        Assert.DoesNotContain(true, seen);
        await pc.Do(_ => Task.WhenAll(privacy.Show(true), privacy.Show(false), privacy.Show(true)));
        Assert.True(privacy.Known!.Presence);
        var again = pc.Get(session => new Privacy(session));
        await pc.Do(_ => again.Read());
        Assert.True(again.Known!.Presence);

        // Refusés l'un après l'autre : comme sur le serveur.
        Assert.Null(await pc.Do(session => session.Attempt(engine => session.Leaving(engine.Logout))));
        await pc.Do(_ => Task.WhenAll(privacy.Show(false), privacy.Show(true)));
        Assert.True(privacy.Known!.Presence);
        Assert.NotNull(privacy.Failure);
        await pc.Do(_ => Task.WhenAll(privacy.Show(false), privacy.Show(true), privacy.Show(false)));
        Assert.True(privacy.Known!.Presence);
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
        // On ne sait plus ce qu'il effacerait : on ne le propose pas.
        Assert.NotNull(await pc.Do(_ => privacy.Check()));
        Assert.NotNull(await pc.Do(_ => privacy.Apply()));
        Assert.Equal((null, false), (privacy.Known!.Keep, privacy.Saved));
        // Ce qu'on savait reste à l'écran.
        await pc.Do(_ => privacy.Read());
        Assert.True(privacy.Known!.Presence);
    }
}
