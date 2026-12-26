using System.ComponentModel;
using System.Security;
using Messagerie.Native;

namespace Messagerie;

/// <summary>Les notifications de l'app, selon Windows.</summary>
public enum Allowed
{
    Yes,

    /// <summary>Coupées dans ses réglages.</summary>
    No,

    /// <summary>Impossibles ici.</summary>
    Never,
}

/// <summary>Quelqu'un appelle.</summary>
public sealed record Caller(string Id, string Text);

/// <summary>Ce que Windows fait pour prévenir.</summary>
public interface IDesktop : IBoard
{
    Allowed Allows { get; }

    /// <summary>Affiche l'appel et sonne, sauf si la personne ne veut pas être dérangée.</summary>
    void Ring(Caller caller);

    void StopRinging();

    /// <summary>Lance l'app, cachée, à chaque ouverture de Windows.</summary>
    void OpenWithWindows(bool on);
}

/// <summary>
/// « Me prévenir », le seul réglage : l'app reste ouverte une fois sa fenêtre fermée, et
/// Windows annonce ce qui arrive quand la personne n'est pas devant.
/// </summary>
/// <param name="dir">Où se garde la réponse.</param>
public sealed class Alerts : Observable, Session.IEar
{
    public enum States
    {
        /// <summary>Rien à proposer : pas de compte, ou pas de notifications ici.</summary>
        Silent,

        Off,
        On,

        /// <summary>Voulu, mais coupé dans Windows.</summary>
        Blocked,
    }

    /// <summary>Ce que porte une notification, et ses boutons : l'ID de la discussion, ou de l'appel.</summary>
    public const string Opening = "discussion", Answering = "repondre", Declining = "refuser", Calling = "appel";

    private const string Yes = "oui", No = "non";
    private readonly string file;
    private readonly Session session;
    private readonly IDesktop desktop;
    private readonly Notices notices;

    /// <summary>`null` : jamais répondu.</summary>
    private string? answer;

    /// <summary>L'appel que Windows fait sonner.</summary>
    private string? ringing;

    /// <summary>Depuis le lancement, Windows sait ce qu'on attend de lui.</summary>
    private bool retold;

    /// <summary>Touché avant que l'app soit prête.</summary>
    private IDictionary<string, string>? early;

    public Alerts(string dir, Session session, IDesktop desktop)
    {
        (this.session, this.desktop) = (session, desktop);
        file = Path.Combine(dir, "prevenir");
        notices = new(desktop);
        try
        {
            answer = System.IO.File.Exists(file) ? System.IO.File.ReadAllText(file) : null;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Comme si on n'avait rien demandé.
        }
        session.Listen(this);
        session.PropertyChanged += Changed;
        session.Calls.PropertyChanged += (_, _) => Ring();
        Settle();
    }

    public States State => session.Account == null || desktop.Allows == Allowed.Never ? States.Silent
        : answer != Yes ? States.Off
        : desktop.Allows == Allowed.No ? States.Blocked : States.On;

    /// <summary>À proposer sur l'accueil.</summary>
    public bool Offered => State == States.Off && answer == null;

    /// <summary>Fermer la fenêtre ne ferme pas l'app.</summary>
    public bool Stays => answer == Yes && desktop.Allows != Allowed.Never && session.Stage != Session.Stages.Unavailable;

    /// <summary>La personne est devant l'app.</summary>
    public bool Watched
    {
        private get;
        set
        {
            if (field == value) return;
            field = value;
            if (value) notices.Seen();
            Ring();
            // Elle revient peut-être des réglages de Windows.
            Refresh();
        }
    }

    /// <summary>L'air que l'app joue elle-même.</summary>
    public Tune? Rings => ringing == null ? session.Calls.Rings : null;

    public string? TurnOn() => Keep(Yes);

    public string? TurnOff() => Keep(No);

    public void Later() => Keep(No);

    /// <summary>Windows a pu changer d'avis.</summary>
    public void Refresh()
    {
        Changed(nameof(State));
        Ring();
    }

    /// <summary>Rend le code de l'erreur, s'il y en a une.</summary>
    private string? Keep(string? next)
    {
        try
        {
            desktop.OpenWithWindows(next == Yes);
            Directory.CreateDirectory(Path.GetDirectoryName(file)!);
            if (next == null) System.IO.File.Delete(file);
            else System.IO.File.WriteAllText(file, next);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or SecurityException)
        {
            return "storage";
        }
        answer = next;
        if (next != Yes) notices.Seen();
        Refresh();
        return null;
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName is nameof(Session.Account) or nameof(Session.Stage) or nameof(Session.Known)) Settle();
    }

    private void Settle()
    {
        if (session.Stage != Session.Stages.Ready)
        {
            Refresh();
            return;
        }
        if (session.Account == null)
        {
            notices.Forget();
            // Ce choix était celui du compte parti.
            if (answer != null) Keep(null);
        }
        // L'app a pu changer de dossier depuis.
        else if (answer == Yes && !retold) Keep(Yes);
        retold = true;
        Refresh();
        if (early is not { } touched || (session.Account != null && !session.Known)) return;
        early = null;
        Clicked(touched);
    }

    public void Heard(News news) => notices.Heard(news, State == States.On && !Watched);

    public void Posted(Posted posted)
    {
    }

    private void Ring()
    {
        var calls = session.Calls;
        var call = calls.Rings == Tune.Incoming && State == States.On && !Watched ? calls.Now : null;
        if (call?.Id == ringing) return;
        ringing = call?.Id;
        if (call == null) desktop.StopRinging();
        else desktop.Ring(new(call.Id, Words.CallIncoming(calls.With?.ShownName() ?? Words.AppName, call.Video)));
        Changed(nameof(Rings));
    }

    /// <summary>Une notification touchée, ou un de ses boutons. Rend `true` s'il faut montrer la fenêtre.</summary>
    public bool Clicked(IDictionary<string, string> what)
    {
        if (session.Stage == Session.Stages.Opening || (session.Account != null && !session.Known))
        {
            early = what;
            return true;
        }
        var calls = session.Calls;
        bool Rung(string button) => what.TryGetValue(button, out var id) && calls.Now is { Stage: Stage.Ringing } call && call.Id == id;
        if (Rung(Declining))
        {
            calls.Decline();
            return false;
        }
        if (Rung(Answering)) calls.Answer(calls.Now!.Video);
        if (what.TryGetValue(Opening, out var conversation) && session.Conversations.Any(one => one.Id == conversation))
        {
            if (calls.Covers) calls.Fold();
            session.OpenConversation(conversation);
        }
        return true;
    }
}
