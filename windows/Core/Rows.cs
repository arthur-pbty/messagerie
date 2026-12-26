using Messagerie.Native;

namespace Messagerie;

/// <summary>Une discussion, dans la liste.</summary>
/// <param name="Same">Son ID, si un autre ami est affiché sous le même nom.</param>
public sealed record Line(string Id, string Friend, string Name, string? Same, string? Preview, uint Unread, string? When)
{
    public bool IsUnread => Unread > 0;
}

public sealed class LineRow(string key, Line line) : Row<Line>(key, line)
{
    /// <summary>Ce que lit le Narrateur.</summary>
    public override string ToString() => string.Join(", ", new[]
    {
        Value.Name, Value.Same, Value.IsUnread ? Words.Unread(Value.Unread) : null, Value.Preview, Value.When,
    }.Where(one => one != null));
}

/// <summary>Un appareil du compte.</summary>
public sealed record DeviceLine(string Id, string Name, string Seen, bool Current, bool Verified);

/// <summary>Un message, dans la discussion.</summary>
/// <param name="Day">Le jour, au-dessus du premier message de ce jour.</param>
/// <param name="Last">Le dernier d'une suite : lui seul porte l'heure.</param>
/// <param name="Read">Le dernier de nos messages que l'ami a lu.</param>
public sealed record Balloon(Shown Shown, string? Day, bool Last, bool Read)
{
    public Message Message => Shown.Message;

    public bool Mine => Message.FromMe;

    public bool Stuck => Message.State is State.Refused or State.Lost || Shown.Outgoing?.Failure != null;

    /// <summary>Un message que personne n'a écrit : un appel, un réglage, une suppression.</summary>
    public bool Notice => Message.Content is not (Content.Text or Content.File);

    public bool Waiting => Message.State == State.Pending;

    /// <summary>Pourquoi il n'est pas parti.</summary>
    public string? Trouble => !Stuck ? null
        : Shown.Outgoing?.Failure is { } failure ? Words.Error(failure)
        : Message.State == State.Lost ? Words.LostFile : Words.Refused;

    /// <summary>Ce qui est écrit dessous.</summary>
    public string? Under
    {
        get
        {
            if (Stuck) return null;
            if (Last && Waiting) return Shown.Unsaved ? Words.Saving : Words.Waiting;
            string?[] told =
            [
                Last && Message.At is { } at ? Dates.Time(at) : null,
                Message.Edited ? Words.MessageEdited : null,
                Last && Message.Lasts != null ? Words.MessageVanishing : null,
            ];
            var all = string.Join(", ", told.Where(one => one != null));
            return all.Length > 0 ? all : null;
        }
    }

    /// <summary>Ce que lit le Narrateur. À l'écran, seule la place dit de qui il est.</summary>
    public string Aloud(string friend) => string.Join(", ", new[]
    {
        Words.Said(Mine ? Words.Me : friend, Words.Summary(Message)), Trouble ?? Under, Read ? Words.Read : null,
    }.Where(one => one != null));
}

/// <param name="friend">Le nom de l'ami, pour le Narrateur.</param>
public sealed class BalloonRow(string key, Balloon balloon, string friend) : Row<Balloon>(key, balloon)
{
    public override string ToString() => Value.Aloud(friend);
}

public static class Rows
{
    /// <summary>Deux messages aussi proches n'ont qu'une heure pour deux.</summary>
    private const int Together = 5 * 60;

    /// <summary>Les messages d'une discussion. `friendRead` : jusqu'où l'ami a lu.</summary>
    public static Balloon[] Of(IReadOnlyList<Shown> messages, long? friendRead, long now)
    {
        long At(Shown shown) => shown.Message.At ?? now;
        var days = messages.Select(shown => Dates.Day(At(shown), now)).ToArray();
        var read = messages.LastOrDefault(shown => shown.Message.FromMe && shown.Message.Seq <= friendRead);
        return
        [
            .. messages.Select((shown, i) =>
            {
                var next = i + 1 < messages.Count ? messages[i + 1] : null;
                var together = next != null && days[i] == days[i + 1] && At(next) - At(shown) < Together &&
                    shown.Message.FromMe == next.Message.FromMe && shown.Message.State == next.Message.State;
                return new Balloon(shown, i > 0 && days[i - 1] == days[i] ? null : days[i], !together, ReferenceEquals(shown, read));
            }),
        ];
    }

    /// <summary>Les discussions. `typing` : celles où l'ami est en train d'écrire.</summary>
    public static Line[] Of(IReadOnlyList<Conversation> all, IReadOnlyCollection<string> typing, long now) =>
    [
        .. all.Select(one => new Line(
            one.Id, one.Friend, one.ShownName(),
            all.Any(other => other.Id != one.Id && other.ShownName() == one.ShownName()) ? one.Friend : null,
            typing.Contains(one.Id) ? Words.Typing : one.Last is { } last ? Preview(last) : null,
            one.Unread,
            one.Last?.At is { } at ? Dates.Short(at, now) : null)),
    ];

    /// <summary>Les appareils du compte.</summary>
    public static DeviceLine[] Of(IReadOnlyList<Device> devices, long now) =>
    [
        .. devices.Select(one => new DeviceLine(
            one.Id, one.Name ?? Words.AccountUnknownDevice, one.Current ? Words.AccountCurrent : Dates.LastSeen(one.LastSeenAt, now),
            one.Current, one.Verified)),
    ];

    private static string Preview(Message message)
    {
        if (message.State is State.Refused or State.Lost) return Words.ConversationsRefused;
        var said = Words.Summary(message);
        var written = message is { FromMe: true, Content: Content.Text or Content.File };
        return (written ? Words.Said(Words.Me, said) : said).ReplaceLineEndings(" ");
    }

    /// <summary>Le nom sous lequel la personne connaît son ami.</summary>
    public static string ShownName(this Conversation one) => one.Nickname ?? one.Name;

    public static bool AreFriends(this Conversation one) => one.Friendship == Friendship.Friends;
}
