using Messagerie.Native;

namespace Messagerie;

/// <summary>
/// La nouvelle version de l'app. Le site l'annonce et Arthur l'a signée : c'est le moteur qui
/// le vérifie. Rien ne se télécharge sans que la personne le demande.
/// </summary>
/// <param name="installed">La version ouverte.</param>
/// <param name="key">La clé publique d'Arthur.</param>
/// <param name="dir">Où attend l'installateur.</param>
/// <param name="run">
/// Lance l'installateur, et l'attend. Il ferme l'app et la rouvre : s'il rend la main, c'est
/// qu'il a renoncé.
/// </param>
public sealed class Updates(Session session, uint installed, byte[] key, string dir, Func<string, Task> run) : Observable
{
    public enum States
    {
        None,
        Offered,
        Fetching,

        /// <summary>L'installateur va fermer l'app.</summary>
        Installing,
    }

    /// <summary>Au démarrage, le réseau manque parfois : on redemande souvent, c'est une petite page.</summary>
    private static readonly TimeSpan Between = TimeSpan.FromHours(1);
    private readonly string file = Path.Combine(dir, "Messagerie-installer.exe");
    private DateTime? looked;
    private Update? found;

    public States State { get; private set => Set(ref field, value); }

    /// <summary>Pourquoi la dernière fois n'a pas marché.</summary>
    public string? Error { get; private set => Set(ref field, value); }

    /// <summary>De 0 à 1.</summary>
    public float Done { get; private set => Set(ref field, value); }

    /// <summary>À appeler souvent : ne demande au site que de temps en temps.</summary>
    public async Task Look()
    {
        if (session.Stage != Session.Stages.Ready || State is States.Fetching or States.Installing) return;
        if (looked is { } last && DateTime.UtcNow - last < Between) return;
        looked = DateTime.UtcNow;
        // Celle qui vient de s'installer a laissé son installateur.
        await Task.Run(Tidy);
        await Ask();
    }

    private async Task Ask()
    {
        Update? newer = null;
        await session.Attempt(async engine => newer = await engine.Update(installed, key));
        // Sans réponse, ce qu'on a trouvé avant reste bon.
        if (newer == null) return;
        found = newer;
        if (State == States.None) State = States.Offered;
    }

    private void Tidy()
    {
        try
        {
            Directory.Delete(dir, true);
        }
        // Il n'y a rien, ou l'installateur finit de se fermer : ce sera pour plus tard.
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
        }
    }

    /// <summary>Télécharge la nouvelle version et l'installe.</summary>
    public async Task Take()
    {
        if (State != States.Offered) return;
        (Error, Done, State) = (null, 0, States.Fetching);
        session.Advancing += Advance;
        // Une autre a pu sortir depuis : le fichier du site ne serait plus celui annoncé.
        await Ask();
        var error = await session.Attempt(engine => engine.FetchUpdate(found!, file));
        session.Advancing -= Advance;
        if (error == null)
        {
            State = States.Installing;
            // On ne coupe pas une conversation.
            while (session.Calls.Active) await Task.Delay(500);
            try
            {
                await run(file);
            }
            // Un antivirus, ou l'administrateur de cet ordinateur.
            catch (Exception refused) when (refused is System.ComponentModel.Win32Exception or IOException or UnauthorizedAccessException)
            {
                error = "blocked";
            }
        }
        (Error, State) = (error, States.Offered);
    }

    private void Advance(string file, float done)
    {
        if (file == "mise-a-jour") Done = done;
    }
}
