using System.Text;
using Messagerie.Native;

namespace Messagerie;

/// <summary>
/// Ce qui part d'une discussion ouverte. Chaque réponse est le code de l'erreur, s'il y en a
/// une : ce qui était écrit et choisi est alors revenu.
/// </summary>
public sealed class Composer(Session session, Discussion discussion, string id)
{
    private const int MostScheduled = 100;

    /// <summary>Ce que le moteur accepte dans un message.</summary>
    private const int Longest = 4_000;

    private readonly Writing writing = session.Draft(id);

    public Task<string?> Send() => session.Unbroken(writing.Chosen.Count > 0 ? SendFiles(null) : SendText());

    private async Task<string?> SendText()
    {
        var (text, replyTo) = (writing.Text, writing.ReplyTo);
        if (string.IsNullOrWhiteSpace(text)) return null;
        (writing.Text, writing.ReplyTo) = ("", null);
        session.Sent(id);
        var error = await session.Attempt(engine => discussion.Send(text, replyTo, () => engine.Send(id, new(text, null, replyTo, null))));
        if (error != null) GiveBack(text, replyTo);
        return error;
    }

    private void GiveBack(string text, string? replyTo)
    {
        writing.GiveBack(text);
        writing.ReplyTo ??= replyTo;
    }

    /// <summary>Un seul fichier part avec le texte. Plusieurs partent un par un, puis le texte.</summary>
    private async Task<string?> SendFiles(long? at)
    {
        if (writing.Leaving) return "files_preparing";
        var files = writing.Chosen;
        var warned = files.Where(one => one.Ready?.Unreadable == true).ToArray();
        var ready = new List<Ready>();
        writing.Leaving = true;
        foreach (var one in files)
        {
            if (await one.Wait() is { } done) ready.Add(done);
        }
        writing.Leaving = false;
        // Entre-temps, un fichier refusé ou retiré : la personne décide à nouveau. Ou elle n'a
        // pas pu lire l'avertissement avant d'appuyer sur « Envoyer ».
        var changed = writing.Chosen != files || ready.Count < files.Count;
        if (changed || files.Any(one => one.Ready!.Unreadable && !warned.Contains(one)))
        {
            return files.FirstOrDefault(one => one.Failure != null)?.Failure ?? "files_changed";
        }
        // Lu seulement maintenant : elle a pu écrire pendant la préparation.
        var text = writing.Text.Trim();
        if (text.EnumerateRunes().Count() > Longest) return "invalid_message";
        var replyTo = writing.ReplyTo;
        writing.Chosen = [];
        (writing.Text, writing.ReplyTo) = ("", null);
        var alone = ready.Count == 1;
        List<Post> posts = [.. ready.Select((one, place) => new Post(alone ? text : "", one.File, place == 0 ? replyTo : null, at))];
        if (!alone && text.Length > 0) posts.Add(new(text, null, null, at));
        var error = await session.Attempt(engine => engine.Post(id, [.. posts]));
        if (error == null)
        {
            session.Sent(id);
            return null;
        }
        // Rien n'est parti : tout revient, devant la suite.
        writing.Chosen = [.. files, .. writing.Chosen];
        GiveBack(text, replyTo);
        return error;
    }

    /// <summary>Un message vocal part tout seul. Ce qui était écrit ou choisi attend.</summary>
    public Task<string?> Speak(Chosen voice)
    {
        var replyTo = writing.ReplyTo;
        writing.ReplyTo = null;
        return session.Unbroken(Spoken());

        async Task<string?> Spoken()
        {
            if (await voice.Wait() is not { } ready)
            {
                writing.ReplyTo ??= replyTo;
                return voice.Failure;
            }
            var error = await session.Attempt(engine => engine.Post(id, [new("", ready.File, replyTo, null)]));
            if (error == null)
            {
                session.Sent(id);
                return null;
            }
            // Il n'est pas parti : à envoyer de nouveau, ou à retirer.
            writing.Chosen = [voice, .. writing.Chosen];
            writing.ReplyTo ??= replyTo;
            return error;
        }
    }

    /// <param name="at">L'heure à laquelle il partira.</param>
    public Task<string?> Schedule(long at)
    {
        return session.Unbroken(Scheduled());

        async Task<string?> Scheduled()
        {
            var (text, files, replyTo) = (writing.Text, writing.Chosen.Count, writing.ReplyTo);
            var count = Math.Max(1, files) + (files > 1 && !string.IsNullOrWhiteSpace(text) ? 1 : 0);
            if (session.Conversations.Sum(one => one.Scheduled) + count > MostScheduled) return "schedule_too_many";
            if (files > 0) return await SendFiles(at);
            var error = await session.Attempt(engine => engine.Send(id, new(text, null, replyTo, at)));
            if (error == null) (writing.Text, writing.ReplyTo) = ("", null);
            return error;
        }
    }

    public Task<string?> Edit(Message message, string text) => Change(
        message, new What.Edited(text), engine => engine.Edit(id, message.Id, text, message.ReplyTo));

    /// <param name="emoji">Absent : retire notre réaction.</param>
    public Task<string?> React(Message message, string? emoji) => Change(
        message, new What.Reaction(emoji), engine => engine.React(id, message.Id, emoji));

    public Task<string?> DeleteForAll(Message message) => Change(
        message, new What.Deleted(), engine => engine.DeleteForAll(id, message.Id));

    /// <summary>De tous nos appareils.</summary>
    public async Task<string?> DeleteForMe(Message message)
    {
        var error = await session.Attempt(engine => engine.DeleteForMe(id, message.Id));
        if (error == null) discussion.Forget(message.Id);
        return error;
    }

    /// <summary>Ce changement se voit tout de suite. S'il échoue, il se défait.</summary>
    private Task<string?> Change(Message message, What what, Func<Engine, Task> save) =>
        session.Unbroken(session.Attempt(engine => discussion.Change(message.Id, what, () => save(engine))));

    /// <summary>Retire un message qui n'est pas parti.</summary>
    public async Task<string?> Discard(Shown shown)
    {
        if (shown.Outgoing is not { } outgoing)
        {
            var error = await session.Attempt(engine => engine.Discard(id, shown.Message.Id));
            if (error == null) discussion.Forget(shown.Message.Id);
            return error;
        }
        return await session.Attempt(engine =>
        {
            // Trop tard, il est parti : rendre son texte le ferait envoyer deux fois.
            if (engine.Cancel(outgoing.Id)) writing.GiveBack(outgoing.Text);
            return Task.CompletedTask;
        });
    }

    public Task<string?> Retry(Outgoing outgoing) => session.Attempt(engine =>
    {
        engine.Retry(outgoing.Id);
        return Task.CompletedTask;
    });
}
