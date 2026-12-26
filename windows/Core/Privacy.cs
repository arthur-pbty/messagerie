using Messagerie.Native;

namespace Messagerie;

/// <summary>Les réglages du compte, les mêmes sur tous ses appareils.</summary>
public sealed class Privacy(Session session) : Observable
{
    /// <summary>Combien de temps garder ses messages : 30, 7 et 1 jours.</summary>
    public static readonly uint[] Choices = [30 * 86_400, 7 * 86_400, 86_400];

    /// <summary>Comme sur le serveur. `null` : il n'a pas encore répondu.</summary>
    public Settings? Known { get; private set => Set(ref field, value); }

    /// <summary>La place prise. Sans importance si elle manque.</summary>
    public StorageUse? Storage { get; private set => Set(ref field, value); }

    /// <summary>La durée cochée, pas encore appliquée si elle n'est pas celle de `Known`.</summary>
    public uint? Keep
    {
        get;
        set
        {
            if (field == value) return;
            Saved = false;
            Set(ref field, value);
        }
    }

    /// <summary>La durée vient d'être appliquée.</summary>
    public bool Saved { get; private set => Set(ref field, value); }

    /// <summary>Le code de l'erreur.</summary>
    public string? Failure { get; private set => Set(ref field, value); }

    /// <summary>La durée cochée ferait disparaître des messages.</summary>
    public bool Shortens => Known is { } known && Keep is { } chosen && (known.Keep is not { } before || chosen < before);

    /// <summary>Demande tout au serveur. Relu en revenant sur l'écran : ce qu'on savait reste s'il ne répond pas.</summary>
    public async Task Read()
    {
        var error = await session.Attempt(async engine =>
        {
            var found = await engine.Settings();
            // Un choix en cours reste.
            if (Keep == Known?.Keep) Keep = found.Keep;
            Known = found;
        });
        Failure = Known == null ? error : null;
        await Weigh();
    }

    /// <summary>Se voit tout de suite, et se défait si le serveur refuse.</summary>
    public async Task Show(bool presence)
    {
        if (Known is not { } known || known.Presence == presence) return;
        Known = known with { Presence = presence };
        Failure = await session.Attempt(engine => engine.ShowPresence(presence));
        if (Failure != null) Known = Known with { Presence = !presence };
    }

    /// <summary>Applique la durée cochée. Rend le code de l'erreur.</summary>
    public async Task<string?> Apply()
    {
        var chosen = Keep;
        var error = await session.Attempt(engine => engine.KeepMessages(chosen));
        if (error != null) return error;
        Known = Known! with { Keep = chosen };
        Saved = Keep == chosen;
        await Weigh();
        return null;
    }

    private Task Weigh() => session.Attempt(async engine => Storage = await engine.StorageUse());
}
