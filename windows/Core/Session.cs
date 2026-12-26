using System.Collections.ObjectModel;
using System.Diagnostics;
using System.Security.Cryptography;
using Messagerie.Native;

namespace Messagerie;

/// <summary>Un écran, et ce qu'il montre.</summary>
public abstract record Screen
{
    public sealed record Welcome : Screen;

    public sealed record SignUp : Screen;

    public sealed record Login : Screen;

    public sealed record Recover : Screen;

    /// <summary>Attend d'être connecté depuis un téléphone.</summary>
    public sealed record Arrival : Screen;

    public sealed record Invited : Screen;

    public sealed record Conversations : Screen;

    public sealed record AddFriend : Screen;

    public sealed record Account : Screen;

    public sealed record RenewCode : Screen;

    public sealed record DeleteAccount : Screen;

    /// <summary>Ceux qui n'existent qu'avec cette discussion.</summary>
    public abstract record OfFriend(string Id) : Screen;

    public sealed record Conversation(string Id) : OfFriend(Id);

    public sealed record Friend(string Id) : OfFriend(Id);

    public sealed record Scheduled(string Id) : OfFriend(Id);

    /// <summary>Une photo ou une vidéo en grand.</summary>
    public sealed record Viewer(string Id, Message Message) : OfFriend(Id);
}

/// <summary>Un lien d'ami reçu.</summary>
public abstract record Received
{
    public sealed record Opening : Received;

    public sealed record Open(Invited From, string? Error = null) : Received;

    public sealed record Failed(string Secret, string Error) : Received;
}

/// <summary>
/// L'app ouverte : ce que les écrans montrent, et ce qu'ils demandent. Sur le fil de l'écran.
/// </summary>
/// <param name="device">Le nom de cet ordinateur, montré dans « Tes appareils ».</param>
/// <param name="post">Fait ce travail sur le fil de l'écran, dans l'ordre.</param>
public sealed class Session(string dir, string server, string device, Vault vault, Action<Action> post) : Observable
{
    public enum Stages
    {
        Opening,
        Ready,
        Unavailable,
    }

    /// <summary>Une discussion ouverte.</summary>
    public interface IEar
    {
        void Heard(News news);

        void Posted(Posted posted);
    }

    /// <summary>Le nom de la base du moteur, et de ses fichiers voisins.</summary>
    private const string Data = "messagerie.db";

    /// <summary>Le temps qu'on montre « Écrit… » sans nouveau signe de l'ami.</summary>
    private static readonly TimeSpan TypingShown = TimeSpan.FromSeconds(6);

    /// <summary>Moins que ce temps : tant qu'on écrit, l'ami le voit sans interruption.</summary>
    private static readonly TimeSpan ToldEvery = TimeSpan.FromSeconds(4);

    /// <summary>Un message commencé est gardé sans attendre la fermeture : Windows peut s'éteindre.</summary>
    private static readonly TimeSpan DraftKeptAfter = TimeSpan.FromSeconds(1);

    /// <summary>Fermée, l'app ne reste pas plus longtemps à finir ce qu'elle faisait.</summary>
    private static readonly TimeSpan LongestFinish = TimeSpan.FromSeconds(15);

    public string Server => server;

    /// <summary>L'appel en cours, s'il y en a un.</summary>
    public Calling Calls => field ??= new(this, () => engine);

    public Stages Stage { get; private set => Set(ref field, value); } = Stages.Opening;

    public Account? Account { get; private set => Set(ref field, value); }

    public IReadOnlyList<Conversation> Conversations { get; private set => Set(ref field, value); } = [];

    /// <summary>`false` : la liste des amis n'est pas encore connue.</summary>
    public bool Known { get; private set => Set(ref field, value); }

    public bool Online { get; private set => Set(ref field, value); } = true;

    /// <summary>L'app n'a pas pu lire ce que cet ordinateur garde.</summary>
    public bool Unreadable { get; private set => Set(ref field, value); }

    /// <summary>Illisible plusieurs fois de suite : réessayer n'y changera rien.</summary>
    public bool Stuck { get; private set => Set(ref field, value); }

    /// <summary>Les discussions où l'ami est en train d'écrire.</summary>
    public IReadOnlyCollection<string> Typing => typing.Keys;

    /// <summary>Ce qui attend l'envoi d'un fichier, dans toutes les discussions.</summary>
    public IReadOnlyList<Outgoing> Sending { get; private set; } = [];

    /// <summary>De 0 à 1, par fichier en route.</summary>
    private readonly Dictionary<string, float> progress = [];

    /// <summary>Les fichiers des discussions ouvertes. Avant d'être envoyé, un message en a un autre.</summary>
    private readonly Dictionary<(string Message, bool Sent), Shelved> shelves = [];

    public Received? Invitation { get; private set => Set(ref field, value); }

    public bool Accepting { get; private set => Set(ref field, value); }

    /// <summary>Une phrase à montrer en haut de l'écran, une fois.</summary>
    public string? Notice { get; set => Set(ref field, value); }

    /// <summary>Un formulaire attend sa réponse.</summary>
    public bool Busy { get; private set => Set(ref field, value); }

    /// <summary>Les écrans ouverts, le dernier au-dessus. Le premier dépend du compte.</summary>
    public ObservableCollection<Screen> Screens { get; } = [new Screen.Welcome()];

    /// <summary>Ce qui est commencé, par discussion.</summary>
    private readonly Dictionary<string, Writing> drafts = [];

    /// <summary>Ceux que le moteur n'a pas encore gardés.</summary>
    private readonly HashSet<string> unsaved = [];

    /// <summary>Ce que la fermeture ne doit pas couper.</summary>
    private readonly HashSet<Task> saving = [];

    /// <summary>Une grande photo prend beaucoup de mémoire, le temps de l'alléger.</summary>
    internal SemaphoreSlim Preparing { get; } = new(2);

    /// <summary>Un enregistrement à la fois : le dernier doit gagner.</summary>
    private Task drafting = Task.CompletedTask;
    private readonly Dictionary<string, CancellationTokenSource> typing = [];
    private readonly Dictionary<string, long> told = [];
    private readonly List<IEar> ears = [];
    private Engine? engine;
    private bool active;
    private bool departing;
    private string? linked;

    /// <summary>
    /// Lance un travail que personne n'attend. Ce qu'il n'a pas prévu arrête l'app, comme
    /// partout ailleurs.
    /// </summary>
    internal static async void Launch(Task work) => await work;

    public void Open()
    {
        Stage = Stages.Opening;
        Launch(Opened());

        async Task Opened()
        {
            try
            {
                await Start();
                Stuck = Unreadable = false;
            }
            // Le disque, le coffre de Windows ou le moteur.
            catch (Exception error)
            {
                var again = Unreadable;
                Unreadable = error is CryptographicException or Failure.Refused { code: "unreadable" };
                Stuck = again && Unreadable;
                Stage = Stages.Unavailable;
            }
        }
    }

    /// <summary>Efface ce que l'appareil garde, quand il n'arrive plus à le lire.</summary>
    public async Task<string?> StartOver()
    {
        try
        {
            await Task.Run(() =>
            {
                vault.Forget();
                foreach (var file in Directory.GetFiles(dir, Data + "*")) System.IO.File.Delete(file);
            });
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return "storage";
        }
        Open();
        return null;
    }

    private sealed class Listening(Session session, Action<Action> post) : Listener
    {
        // Dans l'ordre où le moteur les dit. Ses réponses, elles, peuvent passer devant.
        public void News(News news) => post(() => session.Heard(news));

        public void Leaving(Outgoing[] leaving, Posted? posted) => post(() => session.Left(leaving, posted));

        public void Progress(string file, float done) => post(() => session.Advanced(file, done));

        public void Call(CallNow? call) => post(() => session.Calls.Changed(call));

        public void Act(CallAct act) => post(() => session.Calls.Act(act));
    }

    private async Task Start()
    {
        var key = await Task.Run(() =>
        {
            Directory.CreateDirectory(dir);
            return vault.Key();
        });
        var opened = await Engine.Open(dir, key, server, device, new Listening(this, post));
        Array.Clear(key);
        engine = opened;
        opened.SetActive(active);
        foreach (var (id, text) in await opened.Drafts()) drafts[id] = Started(id, text);
        var kept = await opened.PendingInvitation();
        // Peut passer devant la nouvelle qui le dit.
        Account = await opened.Account();
        var secret = linked;
        Invitation = kept is null ? null : new Received.Open(kept);
        if ((Account == null) != Screens[0] is Screen.Welcome) Home();
        Stage = Stages.Ready;
        ForgetGone();
        if (secret != null) OpenLink(secret);
        else if (kept != null) Reopen(kept);
    }

    /// <summary>À attendre avant `Close` : finit un formulaire, un envoi, un message commencé.</summary>
    public async Task Finish()
    {
        await Calls.Finish();
        var limit = Task.Delay(LongestFinish);
        await Task.WhenAny(KeepDrafts(), limit);
        foreach (var one in saving.ToArray()) await Task.WhenAny(one, limit);
        // Un envoi raté rend son texte.
        await Task.WhenAny(KeepDrafts(), limit);
    }

    public void Close()
    {
        foreach (var one in typing.Values) one.Cancel();
        Calls.Close();
        engine?.Destroy();
        engine = null;
    }

    public void SetActive(bool value)
    {
        active = value;
        engine?.SetActive(value);
    }

    public void NetworkChanged() => engine?.NetworkChanged();

    /// <summary>Prévient cette discussion de ce qui arrive, jusqu'à ce que la réponse soit appelée.</summary>
    public Action Listen(IEar ear)
    {
        ears.Add(ear);
        return () => ears.Remove(ear);
    }

    private void Left(Outgoing[] leaving, Posted? posted)
    {
        // D'abord : le message qui prend la place d'un envoi ne doit pas se voir deux fois.
        Sending = leaving;
        if (posted != null)
        {
            foreach (var ear in ears.ToArray()) ear.Posted(posted);
        }
        Changed(nameof(Sending));
    }

    /// <summary>Un fichier avance, ou la mise à jour de l'app.</summary>
    internal event Action<string, float>? Advancing;

    private void Advanced(string file, float done)
    {
        Advancing?.Invoke(file, done);
        if (done < 1) progress[file] = done;
        else progress.Remove(file);
        foreach (var one in shelves.Values.Where(one => one.File.Id == file)) one.Done = done;
    }

    /// <summary>Où en est l'envoi ou la réception de ce fichier, de 0 à 1.</summary>
    public float ProgressOf(string file) => progress.GetValueOrDefault(file);

    /// <summary>Le fichier de ce message, le même pour tous les écrans.</summary>
    public Shelved Shelf(string conversation, Message message)
    {
        var key = (message.Id, message.Seq != null);
        return shelves.TryGetValue(key, out var kept) ? kept : shelves[key] = new(this, conversation, message);
    }

    /// <summary>Cette discussion se ferme.</summary>
    public void Unshelve(string conversation)
    {
        foreach (var (key, _) in shelves.Where(one => one.Value.Conversation == conversation).ToArray()) shelves.Remove(key);
    }

    /// <summary>De quoi lire un fichier de cet ordinateur, à refermer. `null` : il n'est pas ici.</summary>
    public Contents? Contents(Native.File file) => engine?.Contents(file);

    /// <summary>Une discussion à ouvrir. Pour la tenir à jour, il faut aussi `Listen`.</summary>
    public Discussion Discuss(string id) => new(
        id,
        before => Ask(engine => engine.Messages(id, before)),
        () => Ask(engine => engine.Kept(id)),
        messages => Ask(engine => engine.Find(id, messages)));

    private void Heard(News news)
    {
        // Une session fermée entend encore un instant.
        if (engine == null && Stage == Stages.Ready) return;
        Known = news.Known;
        Conversations = news.Conversations;
        var back = !Online && news.Online;
        Online = news.Online;
        // Une photo qui n'a pas pu arriver faute de réseau revient avec lui.
        if (back)
        {
            foreach (var one in shelves.Values.Where(one => one is { Light: true, Failure: not null }).ToArray()) Launch(one.Load());
        }
        foreach (var id in news.Typing) ShowTyping(id);
        // Ce qu'il écrivait est arrivé.
        foreach (var one in news.Messages.Where(one => !one.Message.FromMe)) HideTyping(one.Conversation);
        var before = Account;
        Account = news.Account;
        if (Stage == Stages.Ready)
        {
            if (before == null && news.Account != null) Entered();
            if (before != null && news.Account == null) Gone();
        }
        foreach (var ear in ears.ToArray()) ear.Heard(news);
        if (Stage == Stages.Ready) ForgetGone();
    }

    /// <summary>Ferme les écrans des discussions retirées, d'ici ou d'un autre appareil.</summary>
    private void ForgetGone()
    {
        if (!Known && Account != null) return;
        bool Left(string id) => Conversations.All(one => one.Id != id);
        RemoveScreens(screen => screen is Screen.OfFriend friend && Left(friend.Id));
        foreach (var id in drafts.Keys.Where(Left).ToArray())
        {
            if (drafts.Remove(id, out var left)) Forget(left);
        }
    }

    /// <summary>Ses fichiers ne partiront pas.</summary>
    private static void Forget(Writing writing)
    {
        foreach (var one in writing.Chosen) one.Forget();
    }

    private void RemoveScreens(Predicate<Screen> which)
    {
        for (var i = Screens.Count - 1; i >= 0; i--)
        {
            if (which(Screens[i])) Screens.RemoveAt(i);
        }
    }

    private void Entered()
    {
        var open = Invitation is Received.Open;
        Home();
        if (!open) return;
        Screens.Add(new Screen.Invited());
        Accept(joining: true);
    }

    private void Gone()
    {
        drafts.Clear();
        unsaved.Clear();
        foreach (var id in typing.Keys.ToArray()) HideTyping(id);
        told.Clear();
        Home();
        if (!departing)
        {
            Screens.Add(new Screen.Login());
            Notice = Words.ErrorSessionRevoked;
        }
        departing = false;
    }

    /// <summary>Ferme tout, sauf le premier écran.</summary>
    public void Home()
    {
        Screen first = Account == null ? new Screen.Welcome() : new Screen.Conversations();
        while (Screens.Count > 1) Screens.RemoveAt(Screens.Count - 1);
        if (Screens[0] != first) Screens[0] = first;
    }

    public void Go(Screen screen)
    {
        Notice = null;
        if (Screens[^1] != screen) Screens.Add(screen);
    }

    public void Back()
    {
        Notice = null;
        if (Screens.Count > 1) Screens.RemoveAt(Screens.Count - 1);
    }

    public void OpenConversation(string id)
    {
        Notice = null;
        // Une seule discussion à la fois : la précédente laisse sa place d'un coup.
        while (Screens.Count > 2) Screens.RemoveAt(Screens.Count - 1);
        var screen = new Screen.Conversation(id);
        if (Screens.Count == 1) Screens.Add(screen);
        else if (Screens[1] != screen) Screens[1] = screen;
    }

    /// <summary>Le message commencé dans cette discussion.</summary>
    public Writing Draft(string id) => drafts.TryGetValue(id, out var kept) ? kept : drafts[id] = Started(id, "");

    private Writing Started(string id, string text)
    {
        var writing = new Writing { Text = text };
        writing.PropertyChanged += (_, change) =>
        {
            if (change.PropertyName != nameof(Writing.Text)) return;
            // Sinon, l'enregistrement déjà prévu la prendra.
            if (unsaved.Add(id) && unsaved.Count == 1) Launch(Later());
        };
        return writing;

        async Task Later()
        {
            await Task.Delay(DraftKeptAfter);
            await KeepDrafts();
        }
    }

    private async Task KeepDrafts()
    {
        var (before, done) = (drafting, new TaskCompletionSource());
        drafting = done.Task;
        await before;
        var ids = unsaved.ToArray();
        unsaved.Clear();
        foreach (var id in ids)
        {
            // Le disque est peut-être plein : le texte reste à l'écran.
            if (drafts.TryGetValue(id, out var draft)) await Attempt(engine => engine.KeepDraft(id, draft.Text));
        }
        done.SetResult();
    }

    /// <summary>Ce que fait un formulaire. Rend le code de l'erreur, s'il y en a une.</summary>
    public Task<string?> Submit(Func<Engine, Task> work)
    {
        return Busy ? Task.FromResult<string?>(null) : Unbroken(Submitted());

        async Task<string?> Submitted()
        {
            Busy = true;
            try
            {
                return await Attempt(work);
            }
            finally
            {
                Busy = false;
            }
        }
    }

    /// <summary>La fermeture de l'app attendra la fin de ce travail.</summary>
    public Task<T> Unbroken<T>(Task<T> work)
    {
        saving.Add(work);
        Launch(Forgotten());
        return work;

        async Task Forgotten()
        {
            await Task.WhenAny(work);
            saving.Remove(work);
        }
    }

    /// <summary>Fait ce travail et rend le code de l'erreur, s'il y en a une.</summary>
    public async Task<string?> Attempt(Func<Engine, Task> work)
    {
        try
        {
            await work(Ready);
            return null;
        }
        catch (Failure.Refused refused)
        {
            return refused.code;
        }
    }

    /// <summary>Demande quelque chose au moteur. Lance `Failure.Refused` s'il ne peut pas.</summary>
    public Task<T> Ask<T>(Func<Engine, Task<T>> work) => work(Ready);

    private Engine Ready => engine ?? throw new Failure.Refused("server");

    /// <summary>
    /// Le compte va disparaître de cet appareil, et la personne l'a voulu. La réponse peut
    /// passer devant la nouvelle : c'est `Gone` qui clôt un départ réussi.
    /// </summary>
    public async Task Leaving(Func<Task> work)
    {
        departing = true;
        try
        {
            await work();
        }
        catch
        {
            departing = false;
            throw;
        }
    }

    /// <summary>Un lien d'ami, collé ou ouvert depuis une autre app.</summary>
    public void OpenLink(string secret)
    {
        // Avant l'ouverture, ou pendant que la personne note son code.
        if (Stage != Stages.Ready)
        {
            linked = secret;
            return;
        }
        linked = null;
        Invitation = new Received.Opening();
        // Déjà ouvert plus bas, il y serait deux fois.
        RemoveScreens(screen => screen is Screen.Invited);
        Go(new Screen.Invited());
        Launch(Opened());

        async Task Opened()
        {
            var error = await Attempt(async engine =>
            {
                switch (await engine.OpenInvitation(secret))
                {
                    case Native.Opened.Invited invited:
                        Invitation = new Received.Open(invited.From);
                        break;
                    case Native.Opened.AlreadyFriends friends:
                        CloseInvitation(friends.Conversation);
                        Notice = Words.ErrorAlreadyFriends;
                        break;
                }
            });
            if (error != null) Invitation = new Received.Failed(secret, error);
        }
    }

    /// <summary>Au lancement, un lien gardé qui ne marche plus est oublié sans rien dire.</summary>
    private void Reopen(Invited kept)
    {
        var before = Invitation;
        Launch(Reopened());

        async Task Reopened()
        {
            Opened? opened = null;
            var error = await Attempt(async engine => opened = await engine.OpenInvitation(kept.Secret));
            // La personne a déjà répondu.
            if (Invitation != before) return;
            if (opened is Opened.AlreadyFriends friends) CloseInvitation(friends.Conversation);
            else if (opened != null && Screens.Count == 1) Go(new Screen.Invited());
            else if (IsGone(error)) Refuse();
        }
    }

    /// <summary>`joining` : la personne vient d'ouvrir son compte pour cela.</summary>
    public void Accept(bool joining = false)
    {
        if (Accepting || Invitation is not Received.Open { From: var from }) return;
        Accepting = true;
        Launch(Accepted());

        async Task Accepted()
        {
            var error = await Attempt(async engine => CloseInvitation(await engine.AcceptInvitation()));
            Accepting = false;
            if (error == null) return;
            if (joining && error == "expired_invitation")
            {
                CloseInvitation(null);
                Notice = Words.InvitedTooLate(from.Name);
            }
            else Invitation = IsGone(error) ? new Received.Failed(from.Secret, error) : new Received.Open(from, error);
        }
    }

    /// <summary>Le lien reste valable : il peut être rouvert plus tard.</summary>
    public void Refuse()
    {
        CloseInvitation(null);
        Launch(Attempt(engine => engine.ForgetInvitation()));
    }

    private void CloseInvitation(string? conversation)
    {
        Invitation = null;
        // Ailleurs, la personne fait déjà autre chose.
        var here = Screens[^1] is Screen.Invited;
        RemoveScreens(screen => screen is Screen.Invited);
        if (here && conversation != null)
        {
            Home();
            OpenConversation(conversation);
        }
    }

    /// <summary>Réessayer n'y changera rien.</summary>
    public static bool IsGone(string? error) => error is "expired_invitation" or "own_invitation";

    /// <summary>À appeler à chaque touche.</summary>
    public void Wrote(string id)
    {
        if (told.TryGetValue(id, out var at) && Stopwatch.GetElapsedTime(at) < ToldEvery) return;
        told[id] = Stopwatch.GetTimestamp();
        Launch(Attempt(engine => engine.Typing(id)));
    }

    /// <summary>Le message est parti : la suite est un nouveau message.</summary>
    public void Sent(string id) => told.Remove(id);

    private void ShowTyping(string id)
    {
        HideTyping(id);
        var shown = typing[id] = new();
        Changed(nameof(Typing));
        Launch(Hidden());

        async Task Hidden()
        {
            await Task.Delay(TypingShown, shown.Token).ContinueWith(_ => { }, TaskScheduler.Default);
            if (typing.GetValueOrDefault(id) == shown) HideTyping(id);
        }
    }

    private void HideTyping(string id)
    {
        if (!typing.Remove(id, out var shown)) return;
        shown.Cancel();
        Changed(nameof(Typing));
    }
}
