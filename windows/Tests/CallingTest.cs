using System.Text.Json;
using System.Text.RegularExpressions;
using Messagerie.Native;

namespace Messagerie.Tests;

/// <summary>La page d'appel, sans WebView2 : elle retient les ordres, et l'essai répond à sa place.</summary>
internal sealed class FakeMedia(Calling calls) : ICallMedia
{
    public List<string> Orders { get; } = [];

    /// <summary>Ce qu'elle répond d'elle-même à un ordre. `null` : rien.</summary>
    public Func<JsonElement, string?> Answers { get; set; } = Willing;

    /// <summary>WebView2 manque.</summary>
    public bool Missing { get; set; }

    public int Closed { get; private set; }

    /// <summary>Tout marche.</summary>
    public static string? Willing(JsonElement order) => order.GetProperty("do").GetString() switch
    {
        "open" => $$"""{"did":"opened","ask":{{order.GetProperty("ask")}},"micro":null,"camera":{{order.GetProperty("camera").GetRawText()}},"cameras":2}""",
        "offer" => $$"""{"did":"described","call":{{order.GetProperty("call").GetRawText()}},"sdp":"offre"}""",
        "answer" => $$"""{"did":"described","call":{{order.GetProperty("call").GetRawText()}},"sdp":"réponse"}""",
        _ => null,
    };

    public void Tell(string order)
    {
        Orders.Add(order);
        var context = SynchronizationContext.Current!;
        if (Missing) context.Post(_ => calls.Broken(), null);
        else if (Answers(JsonDocument.Parse(order).RootElement) is { } answer) context.Post(_ => calls.Heard(answer), null);
    }

    public void Close() => Closed++;
}

/// <summary>Deux amis, chacun devant son ordinateur. Un serveur accepte peu de comptes de la même adresse.</summary>
public sealed class Pair : IAsyncLifetime
{
    private static readonly string Server = Environment.GetEnvironmentVariable("MESSAGERIE_SERVER_FOR_CALLS") ?? Computer.Server;

    internal Computer Lea { get; } = new(Server);

    internal Computer Tom { get; } = new(Server);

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

public sealed class CallingTest : IClassFixture<Pair>, IDisposable
{
    private readonly Computer lea;
    private readonly Computer tom;
    private readonly string id;
    private readonly FakeMedia hers;
    private readonly FakeMedia his;

    public CallingTest(Pair pair)
    {
        (lea, tom, id) = (pair.Lea, pair.Tom, pair.Id);
        (hers, his) = (Plug(lea), Plug(tom));
    }

    private static FakeMedia Plug(Computer one) => one.Get(session =>
    {
        var media = new FakeMedia(session.Calls);
        session.Calls.Media = media;
        session.Calls.Linger = TimeSpan.FromMilliseconds(200);
        return media;
    });

    public void Dispose()
    {
        foreach (var one in new[] { lea, tom })
        {
            one.Do(session => session.Calls.HangUp());
            one.Until("la ligne libre", session => session.Calls.Now is null or { Stage: Stage.Over });
            one.Do(session => session.Calls.Dismiss());
            one.Until("plus rien", session => session.Calls.Now == null);
        }
    }

    private static void Stands(Computer one, Stage stage) => one.Until($"l'appel : {stage}", session => session.Calls.Now?.Stage == stage);

    private static string Call(Computer one) => one.Get(session => session.Calls.Now!.Id);

    /// <summary>Les ordres reçus, sans ce qui change à chaque fois.</summary>
    private static string[] Orders(Computer one, FakeMedia media)
    {
        string[] orders = one.Get(_ => media.Orders.ToArray());
        return [.. orders.Select(order => Regex.Replace(order, "\"ask\":[0-9]+", "\"ask\":0"))];
    }

    private void Connected()
    {
        foreach (var one in new[] { lea, tom })
        {
            var call = Call(one);
            one.Do(session => session.Calls.Heard($$"""{"did":"link","call":"{{call}}","state":"connected"}"""));
            Stands(one, Stage.Talking);
        }
    }

    private void Talk(bool video = false)
    {
        lea.Do(session => session.Calls.Start(id, video));
        Stands(tom, Stage.Ringing);
        tom.Do(session => session.Calls.Answer(video));
        Stands(lea, Stage.Connecting);
        Connected();
    }

    [Fact]
    public void ACallFromEndToEnd()
    {
        lea.Do(session => session.Calls.Start(id, true));
        Stands(tom, Stage.Ringing);
        Assert.Equal((false, true, Tune.Incoming), tom.Get(session => (session.Calls.Busy, session.Calls.Active, session.Calls.Rings)));
        Assert.Empty(his.Orders);
        Assert.Equal((true, Tune.Outgoing), lea.Get(session => (session.Calls.Busy, session.Calls.Rings)));
        var call = Call(lea);
        Assert.Equal(call, Call(tom));
        tom.Do(session => session.Calls.Answer(false));
        Stands(lea, Stage.Connecting);
        Assert.Null(lea.Get(session => session.Calls.Rings));
        Connected();
        Assert.Equal(
            [
                """{"do":"open","ask":0,"micro":true,"camera":true,"front":true}""",
                $$"""{"do":"offer","call":"{{call}}","relays":[]}""",
                $$"""{"do":"send","call":"{{call}}","micro":true,"camera":true}""",
                $$"""{"do":"accept","call":"{{call}}","sdp":"réponse"}""",
            ],
            Orders(lea, hers).Where(order => !order.Contains("show")));
        Assert.Single(hers.Orders, """{"do":"show","friend":null,"self":"Ton image"}""");
        Assert.Equal(
            [
                """{"do":"open","ask":0,"micro":true,"camera":false,"front":true}""",
                $$"""{"do":"answer","call":"{{call}}","sdp":"offre","relays":[]}""",
                $$"""{"do":"send","call":"{{call}}","micro":true,"camera":false}""",
            ],
            Orders(tom, his));
        Assert.Equal(2, lea.Get(session => session.Calls.Cameras));

        // Léa montre son image, puis coupe son micro.
        tom.Do(session => session.Calls.Heard($$$"""{"did":"told","call":"{{{call}}}","told":{"micro":true,"camera":true}}"""));
        tom.Until("l'image de Léa", session => session.Calls.Now!.FriendCamera);
        Assert.Equal("""{"do":"show","friend":"Image de Léa","self":null}""", tom.Get(_ => his.Orders[^1]));
        tom.Do(session => session.Calls.Heard($$$"""{"did":"told","call":"{{{call}}}","told":{"micro":false,"camera":false}}"""));
        tom.Until("le micro coupé", session => !session.Calls.Now!.FriendMicro);
        Assert.Equal("""{"do":"show","friend":null,"self":null}""", tom.Get(_ => his.Orders[^1]));

        tom.Do(session => session.Calls.HangUp());
        Stands(tom, Stage.Over);
        Stands(lea, Stage.Over);
        Assert.Equal(Reason.Ended, lea.Get(session => session.Calls.Now!.Reason));
        // Tout est rendu, et la page se ferme peu après.
        foreach (var (one, media) in new[] { (lea, hers), (tom, his) })
        {
            one.Until("tout rendu", _ => media.Orders.Contains($$"""{"do":"close","call":"{{call}}"}""") && media.Orders.Contains("""{"do":"release"}"""));
            one.Until("la page fermée", _ => media.Closed == 1);
        }
        var (discussion, _) = tom.Talk(id);
        tom.Until("la ligne de l'appel", _ => discussion.Messages.Any(one => one.Message.Content is Content.Call { Video: true, Outcome: Outcome.Answered }));
    }

    [Fact]
    public void HangingUpWhileItOpens()
    {
        hers.Answers = _ => null;
        lea.Do(session => session.Calls.Start(id, true));
        lea.Until("la demande", _ => hers.Orders.Count == 1);
        lea.Do(session => session.Calls.HangUp());
        Stands(lea, Stage.Over);
        lea.Until("tout refermé", _ => hers.Orders[^1] == """{"do":"release"}""");
        // La réponse arrive trop tard.
        lea.Do(session => session.Calls.Heard("""{"did":"opened","ask":1,"micro":null,"camera":true,"cameras":1}"""));
        lea.Until("la page fermée", _ => hers.Closed == 1);
        Assert.DoesNotContain(lea.Get(_ => hers.Orders.ToArray()), order => order.Contains("offer"));
        Assert.Null(tom.Get(session => session.Calls.Now));
    }

    [Fact]
    public void ARefusedMicrophoneIsSaid()
    {
        hers.Answers = order => order.GetProperty("do").GetString() == "open"
            ? $$"""{"did":"opened","ask":{{order.GetProperty("ask")}},"micro":"refused","camera":false,"cameras":0}"""
            : null;
        lea.Do(session => session.Calls.Start(id, false));
        Stands(lea, Stage.Over);
        Assert.Equal((Reason.Failed, CallProblem.MicroRefused), lea.Get(session => (session.Calls.Now!.Reason, session.Calls.Now.Problem)));
        // Il reste à le lire, même une fois la page fermée, puis à réessayer.
        lea.Until("la page fermée", _ => hers.Closed == 1);
        Stands(lea, Stage.Over);
        lea.Do(session => session.Calls.Dismiss());
        lea.Until("plus rien", session => session.Calls.Now == null);
        hers.Answers = FakeMedia.Willing;
        Talk();
        // Débranché en pleine conversation.
        lea.Do(session => session.Calls.Heard("""{"did":"microLost"}"""));
        lea.Until("le micro perdu", session => session.Calls.Now is { Micro: false, Problem: CallProblem.MicroBusy });
        lea.Do(session => session.Calls.ToggleMicro());
        lea.Until("le micro revenu", session => session.Calls.Now is { Micro: true, Problem: null });
    }

    [Fact]
    public void WithoutThePageTheCallFailsAndSaysSo()
    {
        hers.Missing = true;
        lea.Do(session => session.Calls.Start(id, true));
        Stands(lea, Stage.Over);
        // La caméra n'y est pour rien.
        Assert.Equal((Reason.Failed, null), lea.Get(session => (session.Calls.Now!.Reason, session.Calls.Now.Problem)));
        Assert.Null(tom.Get(session => session.Calls.Now));
        // Le suivant marche.
        hers.Missing = false;
        Talk();
        // Elle s'arrête en pleine conversation : l'ami n'attend pas.
        lea.Do(session => session.Calls.Broken());
        Stands(lea, Stage.Over);
        Stands(tom, Stage.Over);
    }

    [Fact]
    public void TheCameraAndTheOtherOne()
    {
        Talk();
        Assert.False(lea.Get(session => session.Calls.Now!.Camera));
        lea.Do(session => session.Calls.ToggleCamera());
        lea.Until("la caméra", session => session.Calls.Now!.Camera);
        lea.Do(session => session.Calls.SwitchCamera());
        lea.Until("l'autre", session => !session.Calls.Now!.Front);
        Assert.Contains("""{"do":"open","ask":0,"micro":false,"camera":true,"front":false}""", Orders(lea, hers));
        lea.Do(session => session.Calls.Heard("""{"did":"cameraLost"}"""));
        lea.Until("la caméra perdue", session => session.Calls.Now is { Camera: false, Problem: CallProblem.Camera });
        lea.Until("son image cachée", _ => hers.Orders.Contains("""{"do":"show","friend":null,"self":null}"""));
    }

    [Fact]
    public void Folded()
    {
        lea.Do(session => session.Home());
        Talk();
        Assert.False(lea.Get(session => session.Calls.Folded));
        lea.Do(session => session.Calls.Fold());
        Assert.True(lea.Get(session => session.Calls.Folded));
        Assert.Equal(new Screen.Conversation(id), lea.Get(session => session.Screens[^1]));
        lea.Do(session => session.Calls.Folded = false);
        tom.Do(session => session.Calls.HangUp());
        Stands(lea, Stage.Over);
        // Fini, il n'y a plus rien à replier.
        lea.Do(session => session.Calls.Fold());
        lea.Until("plus rien", session => session.Calls.Now == null);
        // Le suivant s'ouvre en grand.
        lea.Do(session => session.Calls.Folded = true);
        Talk();
        Assert.False(lea.Get(session => session.Calls.Folded));
    }

    [Fact]
    public void ARefusedCallAndASilencedOne()
    {
        lea.Do(session => session.Calls.Start(id, false));
        Stands(tom, Stage.Ringing);
        tom.Do(session => session.Calls.Hush());
        Assert.Null(tom.Get(session => session.Calls.Rings));
        Stands(tom, Stage.Ringing);
        tom.Do(session => session.Calls.Decline());
        tom.Until("plus rien", session => session.Calls.Now == null);
        Stands(lea, Stage.Over);
        Assert.Equal(Reason.Declined, lea.Get(session => session.Calls.Now!.Reason));
    }

    [Fact]
    public async Task ClosingTheAppEndsTheCall()
    {
        Talk();
        await lea.Do(session => session.Finish());
        Assert.Contains(lea.Get(_ => hers.Orders.ToArray()), order => order.StartsWith("""{"do":"close",""", StringComparison.Ordinal));
        // La phrase de fin ne reste que quelques secondes.
        Stands(tom, Stage.Over);
        lea.Restart();
        lea.Until("rouverte", session => session.Known && session.Conversations.Count == 1);
    }
}

public class TuneTest
{
    [Fact]
    public void TheIncomingTuneIsLouderAndLoops()
    {
        var (incoming, outgoing) = (Read(Tune.Incoming), Read(Tune.Outgoing));
        Assert.Equal((2.6 * Tune.Rate, 4.0 * Tune.Rate), (incoming.Length, outgoing.Length));
        Assert.InRange(incoming.Max(), 0.4 * short.MaxValue, short.MaxValue - 1);
        Assert.InRange(outgoing.Max(), 0.08 * short.MaxValue, 0.12 * short.MaxValue);
        // Aucun claquement, ni au début, ni quand il recommence.
        foreach (var tune in new[] { incoming, outgoing })
        {
            Assert.InRange(tune[0], -50, 50);
            Assert.All(tune[^200..], one => Assert.InRange(one, -50, 50));
        }
    }

    private static short[] Read(Tune tune)
    {
        var wav = tune.Wav();
        Assert.Equal("RIFF"u8, wav.AsSpan(0, 4));
        Assert.Equal((Tune.Rate, wav.Length - 44), (BitConverter.ToInt32(wav, 24), BitConverter.ToInt32(wav, 40)));
        return [.. Enumerable.Range(0, (wav.Length - 44) / 2).Select(at => BitConverter.ToInt16(wav, 44 + at * 2))];
    }
}
