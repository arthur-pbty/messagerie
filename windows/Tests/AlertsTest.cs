using Messagerie.Native;

namespace Messagerie.Tests;

/// <summary>Windows, sans Windows : ce qu'il affiche et ce qu'on lui a demandé.</summary>
internal sealed class FakeDesktop : IDesktop
{
    public Dictionary<string, Notice> Shown { get; } = [];

    /// <summary>Un bruit par nouveau message.</summary>
    public int Sounds { get; private set; }

    public Caller? Ringing { get; private set; }

    public bool Opens { get; private set; }

    public Allowed Allows { get; set; } = Allowed.Yes;

    /// <summary>L'administrateur l'interdit.</summary>
    public bool Locked { get; set; }

    public void Show(Notice notice)
    {
        Shown[notice.Id] = notice;
        if (notice.How == Notice.Manner.Loud) Sounds++;
    }

    public void Remove(string id) => Shown.Remove(id);

    public void Ring(Caller caller) => Ringing = caller;

    public void StopRinging() => Ringing = null;

    public void OpenWithWindows(bool on)
    {
        if (Locked) throw new UnauthorizedAccessException();
        Opens = on;
    }
}

/// <summary>Deux amis de plus. Léa veut être prévenue.</summary>
public sealed class AlertsPair : IAsyncLifetime
{
    internal Computer Lea { get; } = new(Pair.Server);

    internal Computer Tom { get; } = new(Pair.Server);

    internal string Id { get; private set; } = "";

    public async ValueTask InitializeAsync()
    {
        Id = await Lea.Befriend(Tom);
        Tom.Until("l'ami", session => session.Conversations.Count == 1);
    }

    public ValueTask DisposeAsync()
    {
        Lea.Dispose();
        Tom.Dispose();
        return ValueTask.CompletedTask;
    }
}

public sealed class AlertsTest : IClassFixture<AlertsPair>
{
    private readonly Computer lea;
    private readonly Computer tom;
    private readonly string id;
    private readonly FakeDesktop desktop = new();

    public AlertsTest(AlertsPair pair)
    {
        (lea, tom, id) = (pair.Lea, pair.Tom, pair.Id);
        // Comme si on ne lui avait encore rien demandé.
        System.IO.File.Delete(Path.Combine(lea.Dir, "prevenir"));
    }

    /// <summary>Comme au lancement de l'app.</summary>
    private static Alerts Start(Computer one, IDesktop desktop) => one.Get(session => new Alerts(one.Dir, session, desktop));

    private Alerts Told()
    {
        var alerts = Start(lea, desktop);
        Assert.Null(lea.Get(_ => alerts.TurnOn()));
        // La première nouvelle ne fait pas de bruit : celle-ci est passée.
        lea.Do(session => session.NetworkChanged());
        return alerts;
    }

    private Task Write(string text) => tom.Do(session => session.Attempt(engine => engine.Send(id, new(text, null, null, null))));

    private async Task Read() => await lea.Do(session => session.Attempt(engine => engine.MarkRead(id)));

    [Fact]
    public async Task ItIsOfferedOnce()
    {
        using var one = new Computer(Pair.Server);
        var alerts = Start(one, desktop);
        one.Until("prête", session => session.Stage == Session.Stages.Ready);
        Assert.Equal((Alerts.States.Silent, false), one.Get(_ => (alerts.State, alerts.Offered)));
        await one.SignUp("Zoé");
        Assert.Equal((Alerts.States.Off, true, false), one.Get(_ => (alerts.State, alerts.Offered, alerts.Stays)));

        one.Do(_ => alerts.Later());
        Assert.Equal((Alerts.States.Off, false, false), one.Get(_ => (alerts.State, alerts.Offered, alerts.Stays)));
        Assert.False(desktop.Opens);
        Assert.False(one.Get(session => new Alerts(one.Dir, session, desktop).Offered));

        Assert.Null(one.Get(_ => alerts.TurnOn()));
        Assert.Equal((Alerts.States.On, false, true), one.Get(_ => (alerts.State, alerts.Offered, alerts.Stays)));
        Assert.True(desktop.Opens);
        // L'app relancée s'en souvient, et le redit à Windows : elle a pu changer de dossier.
        var after = new FakeDesktop();
        one.Restart();
        var again = Start(one, after);
        one.Until("prévient encore", _ => again.State == Alerts.States.On && after.Opens);

        // Le compte parti, il n'y a plus personne à prévenir.
        Assert.Null(await one.Do(session => session.Attempt(engine => session.Leaving(engine.Logout))));
        one.Until("le départ", session => session.Account == null);
        Assert.Equal((Alerts.States.Silent, false), one.Get(_ => (again.State, again.Stays)));
        Assert.False(after.Opens);
        await one.SignUp("Zoé");
        Assert.True(one.Get(_ => again.Offered));
    }

    [Fact]
    public void WindowsCanRefuse()
    {
        var alerts = Start(lea, desktop);
        desktop.Locked = true;
        Assert.Equal("storage", lea.Get(_ => alerts.TurnOn()));
        Assert.Equal((Alerts.States.Off, false), lea.Get(_ => (alerts.State, alerts.Stays)));

        desktop.Locked = false;
        desktop.Allows = Allowed.No;
        Assert.Null(lea.Get(_ => alerts.TurnOn()));
        Assert.Equal(Alerts.States.Blocked, lea.Get(_ => alerts.State));
        // De retour des réglages de Windows.
        desktop.Allows = Allowed.Yes;
        lea.Do(_ => alerts.Watched = true);
        Assert.Equal(Alerts.States.On, lea.Get(_ => alerts.State));

        desktop.Allows = Allowed.Never;
        lea.Do(_ => alerts.Refresh());
        Assert.Equal((Alerts.States.Silent, false), lea.Get(_ => (alerts.State, alerts.Stays)));
    }

    [Fact]
    public async Task AMessageShowsUntilTheAppDoes()
    {
        var alerts = Told();
        await Read();
        lea.Until("rien à lire", session => session.Conversations[0].Unread == 0);
        await Write("un");
        lea.Until("la notification", _ => desktop.Shown.ContainsKey(id));
        Assert.Equal((Words.NewMessage, "Tom"), lea.Get(_ => (desktop.Shown[id].Text, desktop.Shown[id].Name)));
        lea.Do(_ => alerts.Watched = true);
        Assert.Empty(lea.Get(_ => desktop.Shown.Keys.ToArray()));

        // Devant l'app, rien ne s'affiche.
        await Write("deux");
        lea.Until("le message", session => session.Conversations[0].Unread == 2);
        Assert.Empty(lea.Get(_ => desktop.Shown.Keys.ToArray()));

        lea.Do(_ => alerts.Watched = false);
        await Write("trois");
        lea.Until("la notification", _ => desktop.Shown.GetValueOrDefault(id)?.Text == Words.Unread(3));
        lea.Do(_ => alerts.TurnOff());
        Assert.Empty(lea.Get(_ => desktop.Shown.Keys.ToArray()));
        Assert.False(desktop.Opens);
        await Write("quatre");
        lea.Until("le message", session => session.Conversations[0].Unread == 4);
        Assert.Empty(lea.Get(_ => desktop.Shown.Keys.ToArray()));
        await Read();
        lea.Until("lu", session => session.Conversations[0].Unread == 0);
    }

    [Fact]
    public void ACallRingsInOnePlace()
    {
        lea.Do(session => session.Calls.Media = new FakeMedia(session.Calls));
        tom.Do(session => session.Calls.Media = new FakeMedia(session.Calls));
        var alerts = Told();
        tom.Do(session => session.Calls.Start(id, true));
        lea.Until("la sonnerie", _ => desktop.Ringing != null);
        Assert.Equal(Words.CallIncoming("Tom", true), lea.Get(_ => desktop.Ringing!.Text));
        // Windows sonne : l'app se tait.
        Assert.Null(lea.Get(_ => alerts.Rings));

        lea.Do(_ => alerts.Watched = true);
        Assert.Equal((null, Tune.Incoming), lea.Get(_ => (desktop.Ringing, alerts.Rings)));
        lea.Do(_ => alerts.Watched = false);
        Assert.NotNull(lea.Get(_ => desktop.Ringing));

        // Un vieux bouton ne touche pas à cet appel.
        Assert.True(lea.Get(_ => alerts.Clicked(new Dictionary<string, string> { [Alerts.Declining] = "un autre" })));
        Assert.NotNull(lea.Get(_ => desktop.Ringing));
        // Refuser n'ouvre pas la fenêtre.
        Assert.False(lea.Get(_ => alerts.Clicked(new Dictionary<string, string> { [Alerts.Declining] = desktop.Ringing!.Id })));
        lea.Until("le silence", _ => desktop.Ringing == null);
        tom.Until("refusé", session => session.Calls.Now?.Stage == Stage.Over);
        tom.Do(session => session.Calls.Dismiss());

        lea.Until("la ligne libre", session => session.Calls.Now == null);
        tom.Until("la ligne libre", session => session.Calls.Now == null);
        tom.Do(session => session.Calls.Start(id, true));
        lea.Until("la sonnerie", _ => desktop.Ringing != null);
        Assert.True(lea.Get(_ => alerts.Clicked(new Dictionary<string, string> { [Alerts.Answering] = desktop.Ringing!.Id })));
        lea.Until("l'appel pris", session => session.Calls.Busy);
        Assert.Null(lea.Get(_ => desktop.Ringing));
        lea.Do(session => session.Calls.HangUp());
        foreach (var one in new[] { lea, tom })
        {
            one.Until("fini", session => session.Calls.Now is null or { Stage: Stage.Over });
            one.Do(session => session.Calls.Dismiss());
        }
    }

    [Fact]
    public void ANoticeOpensItsConversation()
    {
        var alerts = Told();
        lea.Do(session => session.Go(new Screen.Account()));
        Assert.True(lea.Get(_ => alerts.Clicked(new Dictionary<string, string> { [Alerts.Opening] = id })));
        Assert.Equal(new Screen.Conversation(id), lea.Get(session => session.Screens[^1]));
        lea.Do(session => session.Home());
        // L'ami n'est plus là.
        Assert.True(lea.Get(_ => alerts.Clicked(new Dictionary<string, string> { [Alerts.Opening] = "parti" })));
        Assert.Equal(new Screen.Conversations(), lea.Get(session => session.Screens[^1]));
        lea.Do(_ => alerts.TurnOff());

        // L'app était fermée : la discussion s'ouvre une fois prête.
        lea.Restart();
        var again = Start(lea, desktop);
        lea.Do(_ => again.Clicked(new Dictionary<string, string> { [Alerts.Opening] = id }));
        lea.Until("la discussion", session => session.Screens[^1] == new Screen.Conversation(id));
        lea.Do(session => session.Home());
    }
}
