using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;
using Messagerie.Native;

namespace Messagerie;

/// <summary>
/// La page qui porte le son et l'image, faite par `web/src/call/page.ts`. Ses réponses vont
/// à `Calling.Heard`, et sa panne à `Calling.Broken`, plus tard et sur le fil de l'écran.
/// </summary>
public interface ICallMedia
{
    /// <summary>Lui donne cet ordre, écrit en JSON. S'ouvre au premier.</summary>
    void Tell(string order);

    /// <summary>La ferme, jusqu'au prochain ordre.</summary>
    void Close();
}

/// <summary>
/// L'appel : le moteur décide, la page porte le son et l'image, et ceci passe de l'un à
/// l'autre. Sur le fil de l'écran.
/// </summary>
public sealed class Calling(Session session, Func<Engine?> engine) : Observable
{
    /// <summary>Les accents tels quels.</summary>
    private static readonly JsonWriterOptions Plain = new() { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /// <summary>Les liaisons ouvertes, par appel. Les ordres y attendent qu'elle soit créée.</summary>
    private readonly Dictionary<string, Line> lines = [];

    private sealed class Line
    {
        /// <summary>`null` : créée, plus rien n'attend.</summary>
        public List<JsonObject>? Waiting { get; set; } = [];
    }

    /// <summary>L'ouverture demandée, à laquelle la page n'a pas encore répondu.</summary>
    private CallAct.Open? opening;

    /// <summary>Les images que la page montre, et comment les dire.</summary>
    private (string? Friend, string? Self) shown;

    /// <summary>La page est ouverte.</summary>
    private bool open;

    /// <summary>Elle s'est arrêtée en s'ouvrant. Rouverte pour le même appel, elle n'aurait ni micro ni caméra.</summary>
    private bool failed;
    private CancellationTokenSource? closing;
    private string? hushed;

    /// <summary>À donner avant le premier appel.</summary>
    public ICallMedia? Media { private get; set; }

    /// <summary>Le temps qu'elle reste ouverte après un appel : l'au revoir part, et un autre appel suit parfois.</summary>
    public TimeSpan Linger { private get; set; } = TimeSpan.FromSeconds(5);

    /// <summary>L'appel, de la sonnerie à la phrase de fin.</summary>
    public CallNow? Now { get; private set => Set(ref field, value); }

    /// <summary>L'appel n'a pas pu passer parce qu'il manque WebView2 à Windows.</summary>
    public bool Missing { get; private set => Set(ref field, value); }

    /// <summary>L'écran d'appel laisse la place à une ligne.</summary>
    public bool Folded
    {
        get;
        set
        {
            Set(ref field, value);
            Show();
        }
    }

    /// <summary>Celles de cet ordinateur. Connu une fois la caméra allumée.</summary>
    public int Cameras { get; private set => Set(ref field, value); }

    /// <summary>Un appel sonne ou est en cours : on ne peut pas en passer un autre.</summary>
    public bool Active => Now is { Stage: not Stage.Over };

    /// <summary>Le micro est à l'appel.</summary>
    public bool Busy => Active && Now!.Stage != Stage.Ringing;

    /// <summary>L'écran d'appel cache tout le reste.</summary>
    public bool Covers => Now is { Stage: not Stage.Ringing } && !Folded;

    /// <summary>L'air à jouer.</summary>
    public Tune? Rings => Now switch
    {
        { Stage: Stage.Ringing } call when call.Id != hushed => Tune.Incoming,
        { Stage: Stage.Calling } => Tune.Outgoing,
        _ => null,
    };

    /// <summary>Depuis combien de temps on se parle, comme « 1:05 ». Vide avant le début.</summary>
    public string Lasts => Now?.Since is { } since ? Voice.Clock((DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() - since) / 1_000.0) : "";

    /// <summary>La discussion de cet appel.</summary>
    public Conversation? With => session.Conversations.FirstOrDefault(one => one.Id == Now?.Conversation);

    private string Name => With?.ShownName() ?? Words.AppName;

    public void Start(string conversation, bool video)
    {
        try
        {
            engine()?.Call(conversation, video);
        }
        catch (Failure)
        {
            // L'ami vient d'être retiré.
        }
    }

    public void Answer(bool camera) => engine()?.AnswerCall(camera);

    public void Decline() => engine()?.DeclineCall();

    public void HangUp() => engine()?.HangUp();

    public void Dismiss() => engine()?.DismissCall();

    public void ToggleMicro() => engine()?.ToggleMicro();

    public void ToggleCamera() => engine()?.ToggleCamera();

    public void SwitchCamera() => engine()?.SwitchCamera();

    /// <summary>Ne plus entendre sonner celui-ci, sans y répondre.</summary>
    public void Hush()
    {
        if (Now?.Stage != Stage.Ringing) return;
        hushed = Now.Id;
        Changed(nameof(Rings));
    }

    /// <summary>Revenir à la discussion sans raccrocher.</summary>
    public void Fold()
    {
        if (Now is not { } call) return;
        if (!Active)
        {
            Dismiss();
            return;
        }
        Folded = true;
        if (session.Screens[^1] != new Screen.Conversation(call.Conversation)) session.OpenConversation(call.Conversation);
    }

    /// <summary>Le moteur dit où en est l'appel.</summary>
    internal void Changed(CallNow? call)
    {
        if (call != null && call.Id != Now?.Id) Folded = false;
        Now = call;
        Changed(nameof(Rings));
        Show();
        Rest();
    }

    /// <summary>Le moteur demande quelque chose.</summary>
    internal void Act(CallAct act)
    {
        switch (act)
        {
            case CallAct.Open wanted:
                opening = wanted;
                failed = Missing = false;
                Tell(new() { ["do"] = "open", ["ask"] = wanted.Ask, ["micro"] = wanted.Micro, ["camera"] = wanted.Camera, ["front"] = wanted.Front });
                break;
            case CallAct.CloseCamera:
                if (open) Tell(new() { ["do"] = "closeCamera" });
                break;
            case CallAct.Release:
                opening = null;
                if (open) Tell(new() { ["do"] = "release" });
                break;
            case CallAct.Offer { Call: var call }:
                Link(call, relays => new() { ["do"] = "offer", ["call"] = call, ["relays"] = relays });
                break;
            case CallAct.Answer { Call: var call, Sdp: var sdp }:
                Link(call, relays => new() { ["do"] = "answer", ["call"] = call, ["sdp"] = sdp, ["relays"] = relays });
                break;
            case CallAct.Accept { Call: var call, Sdp: var sdp }:
                Along(call, new() { ["do"] = "accept", ["call"] = call, ["sdp"] = sdp });
                break;
            case CallAct.Restart { Call: var call }:
                Along(call, new() { ["do"] = "restart", ["call"] = call });
                break;
            case CallAct.Send { Call: var call, Micro: var micro, Camera: var camera }:
                Along(call, new() { ["do"] = "send", ["call"] = call, ["micro"] = micro, ["camera"] = camera });
                break;
            case CallAct.Close { Call: var call }:
                // Raccrocher n'attend rien. Pas encore créée, elle ne le sera pas.
                if (lines.Remove(call, out var line) && line.Waiting == null) Tell(new() { ["do"] = "close", ["call"] = call });
                break;
        }
        Rest();
    }

    /// <summary>Crée la liaison, une fois connu par où passer. Les ordres suivants attendent leur tour.</summary>
    private void Link(string call, Func<JsonArray, JsonObject> order)
    {
        if (lines.ContainsKey(call))
        {
            // Une relance de l'ami : elle existe déjà.
            Along(call, order([]));
            return;
        }
        if (failed)
        {
            engine()?.Described(call, null);
            return;
        }
        var line = lines[call] = new();
        Session.Launch(Linked());

        async Task Linked()
        {
            var relays = engine() is { } asked ? await asked.Relays() : [];
            if (lines.GetValueOrDefault(call) != line) return;
            var waited = line.Waiting!;
            line.Waiting = null;
            Tell(order(new([.. relays.Select(one => new JsonObject
            {
                ["urls"] = new JsonArray([.. one.Urls.Select(url => JsonValue.Create(url))]),
                ["username"] = one.Username,
                ["credential"] = one.Credential,
            })])));
            foreach (var one in waited) Tell(one);
        }
    }

    private void Along(string call, JsonObject order)
    {
        if (!lines.TryGetValue(call, out var line)) return;
        if (line.Waiting != null) line.Waiting.Add(order);
        else Tell(order);
    }

    private void Tell(JsonObject order)
    {
        open = true;
        closing?.Cancel();
        closing = null;
        if (Media == null) Broken();
        else Media.Tell(Written(order));
    }

    private static string Written(JsonObject order)
    {
        using var text = new MemoryStream();
        using (var writer = new Utf8JsonWriter(text, Plain)) order.WriteTo(writer);
        return Encoding.UTF8.GetString(text.GetBuffer(), 0, (int)text.Length);
    }

    /// <summary>La page a répondu.</summary>
    public void Heard(string answer)
    {
        if (JsonNode.Parse(answer) is not JsonObject heard) return;
        var call = (string?)heard["call"];
        switch ((string?)heard["did"])
        {
            case "opened":
                if (opening?.Ask != (uint?)heard["ask"]) return;
                opening = null;
                Cameras = (int)heard["cameras"]!;
                CallProblem? problem = (string?)heard["micro"] switch
                {
                    null => null,
                    "refused" => CallProblem.MicroRefused,
                    _ => CallProblem.MicroBusy,
                };
                engine()?.MediaOpened((uint)heard["ask"]!, problem, (bool)heard["camera"]!);
                break;
            case "microLost":
                engine()?.MicroLost();
                break;
            case "cameraLost":
                engine()?.CameraLost();
                break;
            case "described":
                engine()?.Described(call!, (string?)heard["sdp"]);
                break;
            case "link":
                LinkState? state = (string?)heard["state"] switch
                {
                    "connected" => LinkState.Connected,
                    "interrupted" => LinkState.Interrupted,
                    "lost" => LinkState.Lost,
                    _ => null,
                };
                if (state is { } known) engine()?.CallLink(call!, known);
                break;
            case "told":
                engine()?.CallTold(call!, heard["told"] is JsonObject told
                    ? new LinkTold.Media((bool)told["micro"]!, (bool)told["camera"]!)
                    : new LinkTold.Bye());
                break;
        }
    }

    /// <summary>La page n'a pas pu s'ouvrir, ou vient de s'arrêter.</summary>
    /// <param name="missing">Il manque WebView2 à Windows : elle ne s'ouvrira jamais.</param>
    public void Broken(bool missing = false)
    {
        Missing = missing;
        open = false;
        shown = default;
        if (opening is { } asked)
        {
            opening = null;
            failed = true;
            // Ni le micro ni la caméra n'y sont pour rien : c'est la liaison qui dira que l'appel ne passe pas.
            engine()?.MediaOpened(asked.Ask, null, asked.Camera);
        }
        foreach (var call in lines.Keys.ToArray())
        {
            // La page n'est plus là pour dire au revoir.
            lines.Remove(call);
            engine()?.Described(call, null);
            // En pleine conversation, il ne reste qu'à raccrocher.
            HangUp();
        }
    }

    /// <summary>Quelles images la page montre.</summary>
    private void Show()
    {
        if (!open) return;
        var call = Now;
        var wanted = (
            Friend: !Folded && call is { FriendCamera: true, Stage: Stage.Talking } ? Words.CallImage(Name) : null,
            Self: !Folded && call is { Camera: true } ? Words.CallSelf : null);
        if (wanted == shown) return;
        shown = wanted;
        Tell(new() { ["do"] = "show", ["friend"] = wanted.Friend, ["self"] = wanted.Self });
    }

    /// <summary>Ferme la page peu après le dernier appel.</summary>
    private void Rest()
    {
        if (!open || closing != null || lines.Count > 0 || opening != null || Active) return;
        var mine = closing = new();
        Session.Launch(Rested());

        async Task Rested()
        {
            await Task.Delay(Linger, mine.Token).ContinueWith(_ => { }, TaskScheduler.Default);
            if (closing == mine) Shut();
        }
    }

    /// <summary>L'app se ferme : l'ami doit le voir tout de suite.</summary>
    internal async Task Finish()
    {
        if (!Busy) return;
        HangUp();
        // Le temps que l'au revoir parte.
        await Task.Delay(TimeSpan.FromMilliseconds(600));
    }

    internal void Close()
    {
        opening = null;
        lines.Clear();
        Now = null;
        Changed(nameof(Rings));
        Shut();
    }

    /// <summary>Ferme la page. Ce que l'écran dit de l'appel reste.</summary>
    private void Shut()
    {
        closing?.Cancel();
        closing = null;
        shown = default;
        if (open) Media?.Close();
        open = false;
    }
}
