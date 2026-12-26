using Messagerie.Native;

namespace Messagerie;

/// <summary>Les messages programmés d'une discussion. Sur le fil de l'écran.</summary>
public sealed class Scheduled(Session session, string id) : Observable, Session.IEar
{
    /// <summary>Par heure. `null` tant que rien n'a été lu.</summary>
    public IReadOnlyList<Message>? Messages { get; private set => Set(ref field, value); }

    /// <summary>Le code de l'erreur, si la liste n'a pas pu être lue.</summary>
    public string? Failure { get; private set => Set(ref field, value); }

    /// <summary>Ce qui vient d'arriver à un message.</summary>
    public string? Notice { get; private set => Set(ref field, value); }

    /// <summary>Seule la dernière lecture compte.</summary>
    private int readings;

    public void Heard(News news)
    {
        if (news.Reload.Contains(id)) Read();
    }

    public void Posted(Posted posted)
    {
        if (posted.Conversation == id && posted.Message.At != null) Read();
    }

    public void Read()
    {
        Session.Launch(Reading());

        async Task Reading()
        {
            var reading = ++readings;
            Message[] found = [], here = [];
            var failure = await session.Attempt(async engine => found = await engine.Scheduled(id));
            // Sans réseau, ce que cet ordinateur n'a pas encore pu envoyer.
            if (failure != null) await session.Attempt(async engine => here = await engine.ScheduledHere(id));
            if (reading != readings) return;
            if (failure == null) Messages = found;
            else Messages = [.. (Messages ?? []).Where(one => here.All(other => other.Id != one.Id)).Concat(here).OrderBy(one => one.At)];
            Failure = failure;
        }
    }

    /// <summary>Ce que le serveur a accepté se voit tout de suite, sans attendre de relire.</summary>
    private void Settle(Message message, string told)
    {
        Notice = told;
        Messages = Messages?.Where(one => one.Id != message.Id).ToArray();
        Read();
    }

    /// <summary>Il n'est plus dans la liste : parti, ou supprimé ailleurs.</summary>
    private async Task Gone(Message message)
    {
        var sent = false;
        await session.Attempt(async engine => sent = (await engine.Find(id, [message.Id])).Length > 0);
        Settle(message, sent ? Words.TooLate : Words.RemovedElsewhere);
    }

    /// <summary>Sans heure, il part tout de suite. Rend le code de l'erreur, s'il y en a une.</summary>
    public async Task<string?> Change(Message message, string text, long? at)
    {
        Notice = null;
        var file = (message.Content as Content.File)?.FileValue;
        var error = await session.Attempt(engine => engine.Reschedule(id, message.Id, new(text, file, message.ReplyTo, at)));
        if (error == "message_gone") await Gone(message);
        else if (error != null) return error;
        else if (at is not { } later) Settle(message, Words.Sent);
        else
        {
            Notice = Words.WillLeave(Dates.Moment(later, Dates.Now));
            Read();
        }
        return null;
    }

    public async Task<string?> Remove(Message message)
    {
        Notice = null;
        var error = await session.Attempt(engine => engine.Unschedule(id, message.Id));
        if (error == "message_gone") await Gone(message);
        else if (error != null) return error;
        else Settle(message, Words.MessageRemoved);
        return null;
    }
}
