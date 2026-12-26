using System.ComponentModel;
using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

public sealed partial class AddFriendPage : UserControl, IEntered, IDisposable
{
    private readonly Session session = App.Session;
    private readonly DispatcherQueueTimer second;

    /// <summary>Les amis d'avant ce lien. Avant de les connaître, un ancien passerait pour nouveau.</summary>
    private HashSet<string>? known;
    private DateTime? until;

    public AddFriendPage()
    {
        InitializeComponent();
        second = DispatcherQueue.CreateTimer();
        second.Interval = TimeSpan.FromSeconds(1);
        second.Tick += (_, _) => Count();
        session.PropertyChanged += Changed;
        Make();
    }

    public void Dispose()
    {
        second.Stop();
        session.PropertyChanged -= Changed;
    }

    public void Enter() => Sheet.Enter();

    private async void Make()
    {
        until = null;
        Show(Making);
        Trouble.Text = null;
        var error = await session.Attempt(async engine =>
        {
            var made = await engine.Invite();
            known ??= [.. session.Conversations.Where(one => one.AreFriends()).Select(one => one.Id)];
            until = DateTime.UtcNow.AddSeconds(made.ExpiresIn);
            var link = $"{session.Server}/#ami/{made.Secret}";
            Link.Text = Copying.Copied = link;
            Code.Squares = MessagerieMethods.Qr(link);
            Show(Ready);
            Count();
            second.Start();
        });
        if (error == null) return;
        Trouble.Text = Words.Error(error);
        Again.Content = Words.Retry;
        Show(Again);
    }

    private void Show(params UIElement[] parts)
    {
        foreach (var one in (UIElement[])[Making, Expired, Again, Ready]) one.Visibility = See.If(parts.Contains(one));
    }

    private void Count()
    {
        if (until is not { } end) return;
        var left = (int)Math.Ceiling((end - DateTime.UtcNow).TotalSeconds);
        if (left > 0)
        {
            Left.Text = Dates.Remaining(left);
            return;
        }
        second.Stop();
        Again.Content = Words.AddAgain;
        Show(Expired, Again);
    }

    /// <summary>Quand le lien sert, un nouvel ami arrive : autant ouvrir sa discussion.</summary>
    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName != nameof(Session.Conversations) || known == null) return;
        var arrived = session.Conversations.FirstOrDefault(one => one.AreFriends() && !known.Contains(one.Id));
        if (arrived != null) session.OpenConversation(arrived.Id);
    }

    private void Open()
    {
        var secret = Links.Invitation(Received.Text, session.Server);
        Received.Error = secret == null ? Words.ReceivedWrong : null;
        if (secret != null) session.OpenLink(secret);
    }
}

public sealed partial class InvitedPage : UserControl, IEntered, IDisposable
{
    private readonly Session session = App.Session;

    public InvitedPage()
    {
        InitializeComponent();
        Yes.Click += (_, _) => Accept();
        session.PropertyChanged += Changed;
        Show();
    }

    public void Dispose() => session.PropertyChanged -= Changed;

    public void Enter() => Sheet.Enter();

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName is nameof(Session.Invitation) or nameof(Session.Accepting) or nameof(Session.Account)) Show();
    }

    private void Show()
    {
        var stranger = session.Account == null;
        var (title, said, who, trouble) = session.Invitation switch
        {
            Received.Open { From: var from, Error: var error } => (
                Words.InvitedTitle(from.Name), stranger ? Words.InvitedSignUpFirst : null, Words.InvitedId(from.Name, from.Id),
                error == null ? null : Words.Error(error)),
            Received.Failed failed => (Words.InvitedFailed, Words.Error(failed.Error), null, null),
            _ => (Words.InvitedOpening, (string?)null, (string?)null, (string?)null),
        };
        Sheet.Title = title;
        (Said.Text, Said.Visibility) = (said ?? "", See.Any(said));
        (Who.Text, Who.Visibility) = (who ?? "", See.Any(who));
        Trouble.Text = trouble;
        var open = session.Invitation is Received.Open;
        Entrances.Visibility = See.If(open && stranger);
        Answers.Visibility = See.If(session.Invitation is Received.Failed || (open && !stranger));
        Yes.Content = !open ? Words.Retry : session.Accepting ? Words.InvitedAccepting : Words.InvitedAccept;
        Yes.Visibility = See.Not(session.Invitation is Received.Failed gone && Session.IsGone(gone.Error));
        No.Content = open ? Words.InvitedRefuse : Words.Next;
    }

    private void Accept()
    {
        if (session.Invitation is Received.Failed failed) session.OpenLink(failed.Secret);
        else session.Accept();
    }

    private void Refuse() => session.Refuse();
}

public sealed partial class FriendPage : UserControl, IEntered, IDisposable
{
    private readonly Session session = App.Session;
    private readonly string id;

    /// <summary>Combien de temps durent les messages éphémères : 1 heure, 1, 7 et 30 jours.</summary>
    private static readonly uint[] Choices = [3_600, 86_400, 7 * 86_400, 30 * 86_400];

    /// <summary>Le réglage en vigueur.</summary>
    private uint? lasts;

    private Form Form { get; } = new(App.Session);

    public FriendPage(Conversation conversation)
    {
        InitializeComponent();
        id = conversation.Id;
        Nickname.Text = conversation.Nickname ?? "";
        lasts = conversation.Lasts;
        Lasts.Fill(Words.NoTimer, Choices, lasts);
        Lasts.Chosen += Offer;
        session.PropertyChanged += Changed;
        Show();
    }

    public void Dispose() => session.PropertyChanged -= Changed;

    public void Enter() => Sheet.Enter();

    private Conversation? Now => session.Conversations.FirstOrDefault(one => one.Id == id);

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Session.Conversations)) Show();
    }

    private void Show()
    {
        // Retiré, l'écran s'en va.
        if (Now is not { } now) return;
        var name = now.ShownName();
        Sheet.Title = name;
        Real.Visibility = See.If(now.Nickname != null);
        RealName.Text = now.Name;
        Id.Text = now.Friend;
        var friends = now.AreFriends();
        Checked.Visibility = Vanishing.Visibility = See.If(friends);
        VanishingUse.Text = Words.TimerHint(name);
        if (lasts != now.Lasts)
        {
            // Changé, ici ou par l'ami.
            lasts = now.Lasts;
            Lasts.Fill(Words.NoTimer, Choices, lasts);
        }
        Offer();
        CodeUse.Text = Words.FriendCodeUse(name);
        Code.Children.Clear();
        foreach (var part in now.VerificationCode.Split(' '))
        {
            Code.Children.Add(new TextBlock { Style = App.Of<Style>("DigitsText"), Text = part });
        }
        Remove.Content = friends ? Words.FriendRemove(name) : Words.FriendErase;
    }

    private void Offer()
    {
        var changed = Lasts.Value != lasts;
        // Avant qu'il parte, le clavier va juste à côté : la page ne bouge pas.
        if (!changed && Applying.FocusState != FocusState.Unfocused) Lasts.Enter();
        Applying.Visibility = See.If(changed);
    }

    private async void Apply()
    {
        var wanted = Lasts.Value;
        var error = await session.Attempt(engine => engine.SetTimer(id, wanted));
        Trouble.Text = error == null ? null : Words.Error(error);
    }

    private async void Rename() => await Form.Submit(async engine =>
    {
        var wanted = Nickname.Text.Trim();
        await engine.SetNickname(id, wanted.Length == 0 ? null : wanted);
    });

    private async void Leave()
    {
        if (Now is not { } now) return;
        var name = now.ShownName();
        var (title, text, action) = now.AreFriends()
            ? (Words.FriendRemoveTitle(name), Words.FriendRemoveText(name), Words.FriendRemoveAction)
            : (Words.FriendEraseTitle(name), Words.FriendEraseText, Words.FriendEraseAction);
        await Confirm.Ask(this, title, text, Words.Cancel,
            new Answer(action, Danger: true, () => session.Attempt(engine => engine.RemoveFriend(id))));
    }
}
