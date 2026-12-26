using Messagerie.Native;

namespace Messagerie;

/// <param name="Key">Reste la même quand le message part : il garde sa place à l'écran.</param>
/// <param name="Unsaved">Pas encore enregistré par le moteur.</param>
/// <param name="Outgoing">Il attend l'envoi d'un fichier.</param>
public sealed record Shown(Message Message, string Key, bool Unsaved = false, Outgoing? Outgoing = null)
{
    public Shown(Message message) : this(message, message.Id)
    {
    }

    /// <summary>Montre ce qui attend l'envoi d'un fichier comme un message de plus.</summary>
    public static Shown Of(Outgoing one) => new(
        new(one.Id, null, true, null, one.Text, one.File is { } file ? new Content.File(file) : new Content.Text(),
            null, false, one.ReplyTo, [], State.Pending),
        one.Id, Outgoing: one);
}

/// <summary>Les messages d'une discussion ouverte. Sur le fil de l'écran.</summary>
/// <param name="ask">Une page de messages, avant celui-ci.</param>
/// <param name="kept">Ce que l'appareil a gardé, à montrer en attendant `ask`.</param>
/// <param name="find">Ceux de ces messages qui existent encore.</param>
public sealed class Discussion(
    string id, Func<long?, Task<Page>> ask, Func<Task<Page>>? kept = null, Func<string[], Task<Message[]>>? find = null)
    : Observable, Session.IEar
{
    /// <summary>Une relecture reprend tout ce qui était à l'écran, et jusqu'à autant de nouveaux.</summary>
    private const int PageLength = 50;

    /// <summary>Dans l'ordre, ceux qui attendent en dernier.</summary>
    public IReadOnlyList<Shown> Messages { get; private set => Set(ref field, value); } = [];

    /// <summary>Il en reste de plus anciens.</summary>
    public bool More { get; private set => Set(ref field, value); }

    /// <summary>Le code de l'erreur, si la discussion n'a pas pu être lue.</summary>
    public string? Failure { get; private set => Set(ref field, value); }

    public bool Loading { get; private set => Set(ref field, value); } = true;

    /// <summary>Ce que le moteur en sait, dans l'ordre d'arrivée ici.</summary>
    private readonly OrderedDictionary<string, Message> known = [];
    private readonly Dictionary<string, string> keys = [];

    /// <summary>Écrits à l'instant, pas encore enregistrés par le moteur.</summary>
    private readonly List<Shown> sending = [];
    private int written;

    /// <summary>Décidés à l'instant, pas encore enregistrés par le moteur.</summary>
    private readonly List<ToldChange> acting = [];

    /// <summary>Cités, mais pas à l'écran. `null` : introuvable.</summary>
    private readonly Dictionary<string, Message?> quotes = [];

    /// <summary>Déjà demandés.</summary>
    private readonly HashSet<string> wanted = [];

    /// <summary>Celui auquel la personne est en train de répondre.</summary>
    private string? answered;

    /// <summary>Une lecture à la fois : la seconde part de ce que la première a trouvé.</summary>
    private Task reading = Task.CompletedTask;

    /// <summary>Ce qui est arrivé pendant cette lecture.</summary>
    private readonly List<News> meanwhile = [];

    /// <summary>Ce qui a échoué, à refaire.</summary>
    private Action? last;

    public void Retry() => (last ?? Load)();

    /// <summary>Relit tout ce qui était à l'écran.</summary>
    public void Load() => Session.Launch(Read(Load, Reread));

    private async Task<Page> Reread()
    {
        var count = Messages.Count;
        if (count == 0 && kept != null)
        {
            foreach (var message in (await kept()).Messages) known[message.Id] = message;
            meanwhile.ForEach(Learn);
            Show();
        }
        var oldest = Oldest ?? long.MaxValue;
        var page = await ask(null);
        var read = page.Messages;
        while (page.More && read.Length < count + PageLength && (read.FirstOrDefault()?.Seq ?? 0) > oldest)
        {
            page = await ask(read[0].Seq);
            read = [.. page.Messages, .. read];
        }
        known.Clear();
        quotes.Clear();
        return new(read, page.More);
    }

    private long? Oldest => Messages.FirstOrDefault()?.Message.Seq;

    public void Older()
    {
        if (!Loading) Session.Launch(Before());
    }

    private Task Before() => More && Oldest is { } first ? Read(Older, () => ask(first)) : Task.CompletedTask;

    /// <summary>Lit les pages d'avant jusqu'à ce message. `false` s'il n'y est pas.</summary>
    public async Task<bool> Reach(string message)
    {
        await reading;
        while (!known.ContainsKey(message))
        {
            var first = Oldest;
            await Before();
            if (Oldest == first) return false;
        }
        return true;
    }

    private async Task Read(Action again, Func<Task<Page>> work)
    {
        var (before, done) = (reading, new TaskCompletionSource());
        reading = done.Task;
        await before;
        Loading = true;
        last = again;
        Failure = null;
        meanwhile.Clear();
        try
        {
            var page = await work();
            foreach (var message in page.Messages) known[message.Id] = message;
            meanwhile.ForEach(Learn);
            More = page.More;
            Show();
        }
        catch (Failure.Refused refused)
        {
            Failure = refused.code;
        }
        finally
        {
            Loading = false;
            done.SetResult();
        }
    }

    public void Heard(News news)
    {
        if (Loading) meanwhile.Add(news);
        Learn(news);
        Show();
        if (news.Reload.Contains(id)) Load();
    }

    /// <summary>Un fichier est parti : son message prend la place de l'envoi.</summary>
    public void Posted(Posted posted)
    {
        // Programmé, il n'est pas encore dans la discussion.
        if (posted.Conversation != id || posted.Message.At != null) return;
        keys[posted.Message.Id] = posted.Outgoing;
        Heard(new(null, true, [], [new(id, posted.Message)], [], [], [], [], true));
    }

    private void Learn(News news)
    {
        foreach (var told in news.Messages.Where(told => told.Conversation == id)) known[told.Message.Id] = told.Message;
        foreach (var change in news.Changes.Where(change => change.Conversation == id)) Apply(change);
    }

    private void Apply(ToldChange change)
    {
        if (known.TryGetValue(change.Message, out var message)) known[change.Message] = Changed(message, change);
        if (quotes.TryGetValue(change.Message, out var quote) && quote != null) quotes[change.Message] = Changed(quote, change);
    }

    /// <summary>Montre ce changement tout de suite, et le défait s'il n'a pas pu être enregistré.</summary>
    public async Task Change(string message, What what, Func<Task> save)
    {
        var change = new ToldChange(id, message, true, what);
        acting.Add(change);
        Show();
        try
        {
            await save();
            Apply(change);
        }
        finally
        {
            acting.RemoveAll(one => ReferenceEquals(one, change));
            Show();
        }
    }

    /// <summary>Montre le message tout de suite, même si le moteur est occupé.</summary>
    public async Task Send(string text, string? replyTo, Func<Task<Message>> send)
    {
        var key = $"written-{written++}";
        var draft = new Message(key, null, true, null, text.Trim(), new Content.Text(), null, false, replyTo, [], State.Pending);
        sending.Add(new(draft, key, Unsaved: true));
        Show();
        try
        {
            var message = await send();
            keys[message.Id] = key;
            // Le moteur a pu dire entre-temps qu'il était arrivé.
            _ = known.TryAdd(message.Id, message);
        }
        finally
        {
            sending.RemoveAll(one => one.Key == key);
            Show();
        }
    }

    public void Forget(string message)
    {
        known.Remove(message);
        Show();
    }

    /// <summary>Le message cité. `null` : pas trouvé, ou pas encore.</summary>
    public Message? Quoted(string message) =>
        Messages.FirstOrDefault(one => one.Message.Id == message)?.Message ?? quotes.GetValueOrDefault(message);

    /// <summary>Cité, mais introuvable.</summary>
    public bool IsLost(string message) => quotes.TryGetValue(message, out var quote) && quote == null;

    /// <summary>Ce qu'on montre du message cité.</summary>
    public Quote Quote(string message, string friend) => Quoted(message) is { } said
        ? new(message, said.FromMe ? Words.Me : friend, Words.Summary(said))
        : new(message, null, IsLost(message) ? Words.LostQuote : "");

    /// <summary>La personne répond à ce message, ou à aucun.</summary>
    public void Answers(string? message)
    {
        answered = message;
        Session.Launch(FindQuoted());
    }

    private async Task FindQuoted()
    {
        if (find == null) return;
        string[] missing =
        [
            .. Messages.Select(one => one.Message.ReplyTo).Append(answered).OfType<string>().Distinct()
                .Where(one => !known.ContainsKey(one) && !quotes.ContainsKey(one) && !wanted.Contains(one)),
        ];
        if (missing.Length == 0) return;
        wanted.UnionWith(missing);
        try
        {
            var found = await find(missing);
            foreach (var one in missing) quotes[one] = found.FirstOrDefault(message => message.Id == one);
            Changed(nameof(Messages));
        }
        catch (Failure.Refused)
        {
            // Un nouvel essai viendra avec la prochaine nouveauté.
        }
        finally
        {
            wanted.ExceptWith(missing);
        }
    }

    private void Show()
    {
        var settled = known.Values.OrderBy(message => message.Seq ?? long.MaxValue);
        Messages =
        [
            .. settled.Select(message => new Shown(acting.Aggregate(message, Changed), keys.GetValueOrDefault(message.Id, message.Id))),
            .. sending,
        ];
        Session.Launch(FindQuoted());
    }

    /// <summary>
    /// Ce que fait `Change::apply` en Rust, pour les messages déjà à l'écran. On ne modifie et
    /// ne supprime que ce qu'on a écrit.
    /// </summary>
    private static Message Changed(Message message, ToldChange change)
    {
        if (message.Id != change.Message || message.Content is Content.Deleted) return message;
        if (change.What is What.Reaction reaction)
        {
            var others = message.Reactions.Where(one => one.FromMe != change.FromMe);
            Reaction[] now = reaction.Emoji is { } emoji ? [new(change.FromMe, emoji)] : [];
            // L'ami d'abord.
            return message with { Reactions = [.. others.Concat(now).OrderBy(one => one.FromMe)] };
        }
        if (message.FromMe != change.FromMe) return message;
        return change.What is What.Edited edited
            ? message with { Text = edited.Text, Content = new Content.Text(), Edited = true }
            : message with { Text = "", Content = new Content.Deleted(), Lasts = null, Edited = false, ReplyTo = null, Reactions = [] };
    }
}
