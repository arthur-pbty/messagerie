using System.Text.Json;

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

    public bool Open { get; private set; }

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
        Open = true;
        var context = SynchronizationContext.Current!;
        if (Missing) context.Post(_ => Break(), null);
        else if (Answers(JsonDocument.Parse(order).RootElement) is { } answer) context.Post(_ => calls.Heard(answer), null);
    }

    /// <summary>Elle s'arrête d'un coup.</summary>
    public void Break()
    {
        Open = false;
        calls.Broken();
    }

    public void Close()
    {
        Closed++;
        Open = false;
    }
}
