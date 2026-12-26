using Messagerie.Native;

namespace Messagerie;

/// <summary>Une discussion où il y a du nouveau. Jamais ce qui y est écrit : Windows garde les notifications en clair.</summary>
public sealed record Notice(string Id, string Name, string Text, Notice.Manner How)
{
    public enum Manner
    {
        /// <summary>Elle s'affiche, avec un son.</summary>
        Loud,

        /// <summary>Elle s'affiche, sans un bruit.</summary>
        Quiet,

        /// <summary>Elle change là où elle est, si la personne ne l'a pas retirée.</summary>
        Silent,
    }
}

/// <summary>Là où Windows range les notifications.</summary>
public interface IBoard
{
    /// <summary>Prend la place de celle de la même discussion.</summary>
    void Show(Notice notice);

    void Remove(string id);
}

/// <summary>Les nouveaux messages, quand l'app n'est pas sous les yeux.</summary>
public sealed class Notices(IBoard board)
{
    /// <summary>Où en est une discussion.</summary>
    private sealed class Known
    {
        /// <summary>Le dernier message de l'ami, vu ou annoncé. -1 avant le premier.</summary>
        public long Last { get; set; } = -1;

        /// <summary>L'ami a appelé, et n'a rien envoyé depuis.</summary>
        public string? Call { get; set; }

        public Notice? Shown { get; set; }
    }

    private readonly Dictionary<string, Known> known = [];

    /// <summary>L'app vient de s'ouvrir, ou de changer de compte.</summary>
    private bool first = true;

    /// <param name="telling">La personne veut être prévenue, et n'est pas devant l'app.</param>
    public void Heard(News news, bool telling)
    {
        foreach (var gone in known.Keys.Except(news.Conversations.Select(one => one.Id)).ToArray())
        {
            Quiet(gone, known[gone]);
            known.Remove(gone);
        }
        foreach (var one in news.Conversations)
        {
            if (!known.TryGetValue(one.Id, out var place)) known[one.Id] = place = new();
            bool Told(Message message) => !message.FromMe && message.Seq != null && message.Content switch
            {
                Content.Deleted => false,
                // Refusé, ou pris sur un autre appareil : rien n'a été manqué.
                Content.Call call => call.Outcome is Outcome.Missed,
                _ => true,
            };
            var arrived = news.Messages.Where(told => told.Conversation == one.Id).Select(told => told.Message).Where(Told).ToArray();
            // Le moteur dit parfois qu'il y a un message avant de dire lequel.
            var newest = arrived.Concat(news.Missed.Where(told => told.Conversation == one.Id).Select(told => told.Message))
                .Concat(one.Last is { } last ? [last] : []).Where(Told).MaxBy(message => message.Seq);
            var top = newest?.Seq ?? -1;
            if (one.Unread == 0)
            {
                // Arrivé après que le serveur a compté : la nouvelle suivante dira s'il est lu.
                if (arrived.Any(message => message.Seq > place.Last)) continue;
                place.Last = Math.Max(place.Last, top);
                Quiet(one.Id, place);
                continue;
            }
            var isNew = top > place.Last;
            if (isNew)
            {
                place.Last = top;
                place.Call = newest!.Content is Content.Call ? Words.Summary(newest) : null;
            }
            var text = one.Unread > 1 ? Words.Unread(one.Unread) : place.Call ?? Words.NewMessage;
            var said = new Notice(one.Id, one.ShownName(), text, first ? Notice.Manner.Quiet : Notice.Manner.Loud);
            if (telling && isNew) Show(place, said);
            else if (place.Shown is { } shown && (shown.Name, shown.Text) != (said.Name, said.Text)) Show(place, said with { How = Notice.Manner.Silent });
        }
        if (news.Known) first = false;
    }

    /// <summary>L'app est sous les yeux : il n'y a plus rien à annoncer.</summary>
    public void Seen()
    {
        foreach (var (id, place) in known) Quiet(id, place);
    }

    /// <summary>Le compte est parti.</summary>
    public void Forget()
    {
        Seen();
        known.Clear();
        first = true;
    }

    private void Show(Known place, Notice notice)
    {
        place.Shown = notice;
        board.Show(notice);
    }

    private void Quiet(string id, Known place)
    {
        if (place.Shown == null) return;
        place.Shown = null;
        board.Remove(id);
    }
}
