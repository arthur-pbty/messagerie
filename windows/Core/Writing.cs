using Messagerie.Native;

namespace Messagerie;

/// <summary>Un message commencé.</summary>
public sealed class Writing : Observable
{
    public string Text { get; set => Set(ref field, value); } = "";

    /// <summary>Le message auquel il répond.</summary>
    public string? ReplyTo { get; set => Set(ref field, value); }

    /// <summary>Les fichiers à envoyer. Fermée, l'app les oublie.</summary>
    public IReadOnlyList<Chosen> Chosen { get; set => Set(ref field, value); } = [];

    /// <summary>Ses fichiers se préparent, puis partent : pas deux fois.</summary>
    public bool Leaving { get; set => Set(ref field, value); }

    /// <summary>Rien d'écrit ni de choisi.</summary>
    public bool IsEmpty => string.IsNullOrWhiteSpace(Text) && Chosen.Count == 0;

    /// <summary>Un message qui n'est pas parti rend son texte, devant la suite.</summary>
    public void GiveBack(string written)
    {
        if (written.Length > 0) Text = Text.Length == 0 ? written : $"{written}\n{Text}";
    }

    /// <summary>Ajoute ce fichier. `false` : il y en a déjà trop.</summary>
    public bool Add(Func<Chosen> one)
    {
        if (Chosen.Count >= Messagerie.Chosen.Most) return false;
        Chosen = [.. Chosen, one()];
        return true;
    }

    /// <summary>La personne retire ce fichier.</summary>
    public void Remove(Chosen one)
    {
        if (!Chosen.Contains(one)) return;
        Chosen = [.. Chosen.Where(other => other != one)];
        one.Forget();
    }
}

/// <summary>Un fichier prêt à partir. Le moteur le garde déjà, chiffré.</summary>
/// <param name="Thumbnail">Une petite image, en JPEG.</param>
/// <param name="Unreadable">Une photo que cet ordinateur ne sait pas lire : elle garderait son lieu.</param>
public sealed record Ready(Prepared File, byte[]? Thumbnail = null, bool Unreadable = false);

/// <summary>Un fichier choisi, pas encore envoyé. Il se prépare tout de suite.</summary>
public sealed class Chosen : Observable
{
    /// <summary>À la fois.</summary>
    public const int Most = 10;
    private const int Piece = 256 * 1024;

    private readonly Session session;
    private readonly Task work;

    public Chosen(string name, Session session, Func<Engine, Task<Ready>> prepare)
    {
        Name = name;
        this.session = session;
        work = Prepare(prepare);
    }

    public string Name { get; }

    public Ready? Ready { get; private set => Set(ref field, value); }

    /// <summary>Le code de l'erreur, s'il ne peut pas partir.</summary>
    public string? Failure { get; private set => Set(ref field, value); }

    private async Task Prepare(Func<Engine, Task<Ready>> prepare)
    {
        await session.Preparing.WaitAsync();
        try
        {
            Failure = await session.Attempt(async engine => Ready = await prepare(engine));
        }
        // Repris par ce qui l'avait prêté, ou ouvert ailleurs.
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Failure = "file_unreadable";
        }
        finally
        {
            session.Preparing.Release();
        }
    }

    /// <summary>`null` : il ne peut pas partir.</summary>
    public async Task<Ready?> Wait()
    {
        await work;
        return Ready;
    }

    /// <summary>Il ne partira pas.</summary>
    public void Forget()
    {
        Session.Launch(Forgotten());

        async Task Forgotten()
        {
            if (await Wait() is not { } ready) return;
            await session.Attempt(engine =>
            {
                engine.ForgetStored(ready.File.Stored.Id);
                return Task.CompletedTask;
            });
        }
    }

    /// <summary>Le moteur garde ce fichier, chiffré, en attendant l'envoi.</summary>
    public static Task<Prepared> Keep(Engine engine, string name, FileKind kind, Stream from) => Task.Run(async () =>
    {
        // Abandonné avant la fin, il s'efface.
        using var storing = engine.Store();
        var piece = new byte[Piece];
        while (await from.ReadAtLeastAsync(piece, piece.Length, throwOnEndOfStream: false) is var count and > 0)
        {
            storing.Write(count == piece.Length ? piece : piece[..count]);
        }
        return new Prepared(storing.Finish(), name, kind);
    });
}
