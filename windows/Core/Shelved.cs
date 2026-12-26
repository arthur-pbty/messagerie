using Messagerie.Native;

namespace Messagerie;

/// <summary>Le fichier d'un message à l'écran : à demander, en route, ou là.</summary>
public sealed class Shelved(Session session, string conversation, Message message) : Observable
{
    /// <summary>Au-delà, la personne décide.</summary>
    public const long LargestUnasked = 10 * 1024 * 1024;

    public Native.File File { get; } = ((Content.File)message.Content).FileValue;

    public bool Arriving { get; private set => Set(ref field, value); }

    /// <summary>Le code de l'erreur.</summary>
    public string? Failure { get; private set => Set(ref field, value); }

    /// <summary>`true` : il est ici. Arrêté, il reprendra au même endroit.</summary>
    public async Task<bool> Load()
    {
        if (IsHere) return true;
        Arriving = true;
        Failure = null;
        var failure = await session.Attempt(engine => engine.Download(conversation, message));
        Arriving = false;
        Failure = failure == "stopped" ? null : failure;
        return failure == null;
    }

    public void Stop() => Session.Launch(session.Attempt(engine =>
    {
        engine.StopDownload(File.Id);
        return Task.CompletedTask;
    }));

    private bool IsHere
    {
        get
        {
            using var contents = Open();
            return contents != null;
        }
    }

    /// <summary>De quoi le lire, à refermer. `null` : il n'est pas ici.</summary>
    public Contents? Open() => session.Contents(File);
}
