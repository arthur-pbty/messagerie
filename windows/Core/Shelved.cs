using Messagerie.Native;

namespace Messagerie;

/// <summary>Le fichier d'un message à l'écran : à demander, en route, ou là.</summary>
public sealed class Shelved(Session session, string conversation, Message message) : Observable
{
    /// <summary>Au-delà, la personne décide.</summary>
    public const long LargestUnasked = 10 * 1024 * 1024;
    private bool saving;

    public string Conversation => conversation;

    public string Message => message.Id;

    public Native.File File { get; } = ((Content.File)message.Content).FileValue;

    /// <summary>Il arrive sans qu'on le demande.</summary>
    public bool Light => File.Size <= LargestUnasked;

    /// <summary>Où en est son envoi ou sa réception, de 0 à 1.</summary>
    public float Done { get; internal set => Set(ref field, value); } = session.ProgressOf(((Content.File)message.Content).FileValue.Id);

    public bool Arriving { get; private set => Set(ref field, value); }

    /// <summary>Le code de l'erreur.</summary>
    public string? Failure { get; private set => Set(ref field, value); }

    /// <summary>`true` : il est ici. Arrêté, il reprendra au même endroit.</summary>
    public async Task<bool> Load()
    {
        if (IsHere) return true;
        Done = session.ProgressOf(File.Id);
        Arriving = true;
        Failure = null;
        var failure = await session.Attempt(engine => engine.Download(conversation, message));
        Arriving = false;
        Failure = failure == "stopped" ? null : failure;
        return failure == null;
    }

    /// <summary>Ce qu'il y a à dire de son enregistrement.</summary>
    public string? Told { get; private set => Set(ref field, value); }

    /// <summary>Cet ordinateur ne sait pas le montrer, ou il est piégé.</summary>
    public bool Broken { get; set => Set(ref field, value); }

    /// <summary>Le copie hors de l'app, une fois arrivé.</summary>
    /// <param name="named">Le nom de ce dossier, à l'écran.</param>
    public async Task Save(string folder, string named)
    {
        if (saving) return;
        saving = true;
        Told = null;
        try
        {
            if (!await Load())
            {
                Told = Failure is { } failure ? Words.NotReceived(failure) : null;
                return;
            }
            using var contents = Open() ?? throw new IOException();
            await Task.Run(() => Files.Save(contents, folder, File.Name));
            Told = Words.SavedIn(named);
        }
        catch (Failure.Refused refused)
        {
            Told = Words.NotReceived(refused.code);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Told = Words.SaveFailed;
        }
        finally
        {
            saving = false;
        }
    }

    public void Stop() => Session.Launch(session.Attempt(engine =>
    {
        engine.StopDownload(File.Id);
        return Task.CompletedTask;
    }));

    public bool IsHere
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
