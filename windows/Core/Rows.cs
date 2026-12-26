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

/// <summary>Un message programmé.</summary>
/// <param name="Trouble">Pourquoi il ne partira pas.</param>
/// <param name="Waits">Ce qu'il attend.</param>
/// <param name="CanChange">Sinon, il ne reste qu'à le supprimer.</param>
public sealed record Planned(Message Message, string Moment, string Text, string? Trouble, string? Waits, bool CanChange);

public sealed class PlannedRow(string key, Planned planned) : Row<Planned>(key, planned);

public sealed class DeviceRow(string key, DeviceLine device) : Row<DeviceLine>(key, device);

/// <summary>Le message auquel un autre répond, en deux lignes.</summary>
/// <param name="Author">Absent : introuvable, ou pas encore trouvé.</param>
/// <param name="Said">Vide : pas encore trouvé.</param>
public sealed record Quote(string Id, string? Author, string Said);

/// <summary>Un emoji sous un message.</summary>
/// <param name="Told">Qui l'a mis.</param>
public sealed record Mark(string Emoji, int Count, bool Mine, string Told);

/// <summary>Ce qu'on peut faire d'un message.</summary>
[Flags]
public enum Deeds
{
    None = 0,

    /// <summary>Y répondre, et y réagir.</summary>
    Answer = 1,
    Copy = 2,
    Edit = 4,
    Save = 8,
    Delete = 16,
    DeleteForAll = 32,
}

/// <summary>Un message, dans la discussion.</summary>
/// <param name="Friend">Le nom de l'ami.</param>
/// <param name="Day">Le jour, au-dessus du premier message de ce jour.</param>
/// <param name="Last">Le dernier d'une suite : lui seul porte l'heure.</param>
/// <param name="Read">Le dernier de nos messages que l'ami a lu.</param>
/// <param name="Quote">Ce à quoi il répond.</param>
/// <param name="Leaves">Quand il partira, s'il est programmé.</param>
/// <param name="Offline">Rien ne part pour le moment.</param>
/// <param name="Friends">Sinon, on ne réagit plus.</param>
/// <param name="Shelf">Son fichier, s'il en a un.</param>
public sealed record Balloon(
    Shown Shown, string Friend, string? Day, bool Last, bool Read, Quote? Quote = null, string? Leaves = null, bool Offline = false,
    bool Friends = true, Shelved? Shelf = null)
{
    /// <summary>Pour ces erreurs, le même fichier serait refusé de nouveau.</summary>
    private static readonly string[] Hopeless = ["invalid_file", "file_too_large", "not_friends"];

    public Message Message => Shown.Message;

    public bool Mine => Message.FromMe;

    public Native.File? File => (Message.Content as Content.File)?.FileValue;

    /// <summary>Ce qui est écrit dedans, sans parler de son fichier.</summary>
    public string Text => File != null ? Message.Text : Words.Summary(Message);

    public bool Stuck => Message.State is State.Refused or State.Lost || Shown.Outgoing?.Failure != null;

    /// <summary>Un message que personne n'a écrit : un appel, un réglage, une suppression.</summary>
    public bool Notice => Message.Content is not (Content.Text or Content.File);

    /// <summary>L'appel dont il est la trace.</summary>
    public Content.Call? Call => Message.Content as Content.Call;

    /// <summary>L'ami a appelé pour rien.</summary>
    public bool Missed => !Mine && Call?.Outcome is Outcome.Missed;

    /// <summary>Personne n'a répondu : on peut essayer de nouveau.</summary>
    public bool Redials => Friends && Call is { Outcome: not Outcome.Answered };

    /// <summary>L'envoi d'un fichier se voit déjà avancer.</summary>
    public bool Waiting => Message.State == State.Pending && (Shown.Outgoing == null || Offline);

    /// <summary>Pourquoi il n'est pas parti.</summary>
    public string? Trouble => !Stuck ? null
        : Shown.Outgoing?.Failure is { } failure ? Words.Error(failure)
        : Message.State == State.Lost ? Words.LostFile : Words.Refused;

    public bool CanRetry => Shown.Outgoing?.Failure is { } failure && !Hopeless.Contains(failure);

    /// <summary>L'ami d'abord.</summary>
    public IReadOnlyList<Mark> Marks =>
    [
        .. Message.Reactions.GroupBy(one => one.Emoji).Select(by =>
        {
            var mine = by.Any(one => one.FromMe);
            return new Mark(by.Key, by.Count(), mine, Words.Reacted(by.Key, by.Any(one => !one.FromMe), mine, Friend));
        }),
    ];

    /// <summary>Ce qui est écrit dessous.</summary>
    public string? Under
    {
        get
        {
            if (Stuck) return null;
            if (Leaves != null) return Leaves;
            if (Shown.Outgoing != null) return Offline ? Words.Waiting : null;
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

    /// <summary>Entre anciens amis, il ne reste qu'à copier, enregistrer et effacer pour soi.</summary>
    public Deeds Deeds()
    {
        // Le serveur ne l'a pas encore : il n'y a rien à en faire.
        if (Message.Seq == null) return Messagerie.Deeds.None;
        var content = Message.Content;
        var alive = Friends && content is not Content.Deleted;
        var can = Messagerie.Deeds.Delete;
        if (alive && content is not (Content.Call or Content.Timer)) can |= Messagerie.Deeds.Answer;
        if (Message.Text.Length > 0) can |= Messagerie.Deeds.Copy;
        if (Friends && Mine && content is Content.Text) can |= Messagerie.Deeds.Edit;
        if (File != null) can |= Messagerie.Deeds.Save;
        if (alive && Mine) can |= Messagerie.Deeds.DeleteForAll;
        return can;
    }

    /// <summary>Ce que lit le Narrateur. À l'écran, seule la place dit de qui il est.</summary>
    public string Aloud() => string.Join(", ",
    [
        .. new[]
        {
            Words.Said(Mine ? Words.Me : Friend, Words.Summary(Message)),
            Quote?.Author is { } author ? Words.InReplyTo(author, Quote.Said) : null,
            Trouble ?? Under,
            Read ? Words.Read : null,
        }.OfType<string>(),
        .. Marks.Select(one => one.Told),
    ]);
}

public sealed class BalloonRow(string key, Balloon balloon) : Row<Balloon>(key, balloon)
{
    public override string ToString() => Value.Aloud();
}

public static class Rows
{
    /// <summary>Deux messages aussi proches n'ont qu'une heure pour deux.</summary>
    private const int Together = 5 * 60;

    /// <summary>Les messages d'une discussion.</summary>
    /// <param name="quote">Ce qu'on montre de ce message, quand un autre y répond.</param>
    /// <param name="shelf">Le fichier d'un message, toujours le même pour un même message.</param>
    public static Balloon[] Of(
        IReadOnlyList<Shown> messages, Conversation with, long now, bool online = true, Func<string, string, Quote>? quote = null,
        Func<Shown, Shelved>? shelf = null)
    {
        var friend = with.ShownName();
        long At(Shown shown) => shown.Message.At ?? now;
        var days = messages.Select(shown => Dates.Day(At(shown), now)).ToArray();
        var read = messages.LastOrDefault(shown => shown.Message.FromMe && shown.Message.Seq <= with.FriendRead);
        return
        [
            .. messages.Select((shown, i) =>
            {
                var next = i + 1 < messages.Count ? messages[i + 1] : null;
                var together = next != null && days[i] == days[i + 1] && At(next) - At(shown) < Together &&
                    shown.Message.FromMe == next.Message.FromMe && shown.Message.State == next.Message.State;
                return new Balloon(
                    shown, friend, i > 0 && days[i - 1] == days[i] ? null : days[i], !together, ReferenceEquals(shown, read),
                    shown.Message.ReplyTo is { } to ? quote?.Invoke(to, friend) : null,
                    shown.Outgoing?.At is { } leaves ? Words.WillLeave(Dates.Moment(leaves, now)) : null,
                    !online, with.AreFriends(), shown.Message.Content is Content.File ? shelf?.Invoke(shown) : null);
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

    /// <summary>Les messages programmés d'une discussion.</summary>
    public static Planned[] Of(IReadOnlyList<Message> messages, long now, bool friends) =>
    [
        .. messages.Select(one => new Planned(
            one, Dates.Capitalized(Dates.Moment(one.At ?? now, now)), Words.Summary(one),
            one.State switch
            {
                State.Missed => Words.ScheduleMissed,
                State.Refused => Words.ScheduleRefused,
                State.Lost => Words.LostFile,
                _ => null,
            },
            one.State == State.Pending ? Words.SchedulePending : null, friends && one.State != State.Lost)),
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
