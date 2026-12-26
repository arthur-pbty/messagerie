using System.ComponentModel;
using Messagerie.Native;

namespace Messagerie.Tests;

public sealed class UpdatesTest : IDisposable
{
    private static readonly byte[] App = [.. Enumerable.Range(0, 300_000).Select(place => (byte)(place % 251))];
    private readonly Site site = new();
    private readonly Computer lea;
    private readonly List<string> ran = [];
    private Func<string, Task> run = _ => Task.CompletedTask;
    private readonly Updates updates;

    public UpdatesTest()
    {
        lea = new(site.Server);
        lea.Until("l'app ouverte", session => session.Stage == Session.Stages.Ready);
        updates = From(site.Key);
    }

    private Updates From(byte[] key) => lea.Get(session => new Updates(session, 130, key, Path.Combine(lea.Dir, "maj"), async file =>
    {
        ran.Add(file);
        await run(file);
    }));

    public void Dispose()
    {
        lea.Dispose();
        site.Dispose();
    }

    private Task Look() => lea.Do(_ => updates.Look());

    private Task Take() => lea.Do(_ => updates.Take());

    [Fact]
    public async Task ANewVersionIsOfferedThenInstalled()
    {
        await Look();
        Assert.Equal(Updates.States.None, updates.State);

        site.Publish(131, App);
        // Pas à chaque fois qu'on l'appelle.
        await Look();
        Assert.Equal(Updates.States.None, updates.State);
        var later = From(site.Key);
        await lea.Do(_ => later.Look());
        Assert.Equal(Updates.States.Offered, later.State);

        var rest = new TaskCompletionSource();
        var closing = new TaskCompletionSource();
        site.Ready = rest.Task;
        run = _ => closing.Task;
        var taking = lea.Do(_ => later.Take());
        lea.Until("la moitié", _ => later is { State: Updates.States.Fetching, Done: > 0.4f and < 0.6f });
        rest.SetResult();
        lea.Until("l'installation", _ => later.State == Updates.States.Installing);
        lea.Until("l'installateur lancé", _ => ran.Count == 1);
        Assert.Equal(App, await System.IO.File.ReadAllBytesAsync(ran[0], TestContext.Current.CancellationToken));
        // La personne a annulé.
        closing.SetResult();
        await taking;
        Assert.Equal((Updates.States.Offered, null), (later.State, later.Error));

        // Une fois installée, son installateur s'en va.
        var next = From(site.Key);
        await lea.Do(_ => next.Look());
        Assert.False(System.IO.File.Exists(ran[0]));
    }

    [Fact]
    public async Task OnlyArthurAndOnlyNewer()
    {
        using var other = new Site();
        site.Publish(131, App);
        var updates = From(other.Key);
        await lea.Do(_ => updates.Look());
        Assert.Equal(Updates.States.None, updates.State);
        site.Publish(130, App);
        await Look();
        Assert.Equal(Updates.States.None, this.updates.State);
    }

    [Fact]
    public async Task WhatGoesWrongIsSaidAndCanBeTriedAgain()
    {
        site.Publish(131, App);
        await Look();
        site.App = [.. App.Reverse()];
        await Take();
        Assert.Equal((Updates.States.Offered, "invalid_file"), (updates.State, updates.Error));
        Assert.Empty(ran);

        // Celle d'après est sortie entre-temps : c'est elle qu'on installe.
        var next = App.Append((byte)1).ToArray();
        site.Publish(132, next);
        run = _ => throw new Win32Exception(5);
        await Take();
        Assert.Equal((Updates.States.Offered, "blocked"), (updates.State, updates.Error));
        Assert.Equal(next, await System.IO.File.ReadAllBytesAsync(Assert.Single(ran), TestContext.Current.CancellationToken));

        run = _ => Task.CompletedTask;
        await Take();
        Assert.Null(updates.Error);
        Assert.Equal(2, ran.Count);
    }

    [Fact]
    public async Task ACallIsNotCut()
    {
        site.Publish(131, App);
        await Look();
        var call = new CallNow("appel", "discussion", true, false, Stage.Talking, null, null, true, false, true, true, false, null);
        lea.Do(session => session.Calls.Changed(call));
        var taking = Take();
        lea.Until("le téléchargement", _ => updates.State == Updates.States.Installing);
        await Task.Delay(1000, TestContext.Current.CancellationToken);
        Assert.Empty(ran);
        lea.Do(session => session.Calls.Changed(null));
        await taking;
        Assert.Single(ran);
    }
}
