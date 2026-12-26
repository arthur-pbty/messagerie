using System.ComponentModel;
using Messagerie.Native;
using Messagerie.Parts;
using Messagerie.Screens;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Messagerie;

/// <summary>
/// Toute la fenêtre : l'enveloppe, les bandeaux, et l'écran ouvert. S'il y a la place, la
/// liste des discussions reste à côté.
/// </summary>
public sealed partial class Shell : UserControl
{
    private const double Wide = 800;
    private const double Short = 480;

    /// <summary>Le rabat quand l'écran a mieux à montrer.</summary>
    private const double Narrow = 48;
    private readonly Session session = App.Session;
    private readonly Calling calls = App.Session.Calls;
    private readonly Updates updates = App.Updates;
    private readonly Microsoft.UI.Dispatching.DispatcherQueueTimer second;

    /// <summary>L'appel dont on s'est déjà occupé.</summary>
    private string? answered;

    /// <summary>L'appel a le micro.</summary>
    private bool busy;
    private bool calling;

    /// <summary>Ceux qui sont ouverts, même recouverts : en revenant, on retrouve ce qu'on y a écrit.</summary>
    private readonly Dictionary<object, FrameworkElement> open = [];
    private bool pending;

    public Shell()
    {
        InitializeComponent();
        session.PropertyChanged += Changed;
        session.Screens.CollectionChanged += (_, _) => Later();
        calls.PropertyChanged += Ring;
        App.Alerts.PropertyChanged += Ring;
        updates.PropertyChanged += (_, _) => Later();
        second = DispatcherQueue.CreateTimer();
        second.Interval = TimeSpan.FromMilliseconds(250);
        second.Tick += (_, _) =>
        {
            if (calling) Called.Tick();
            else Folded.Tick();
        };
        SizeChanged += (_, _) => Settle();
        Reach(VirtualKey.Escape);
        Reach(VirtualKey.Left, VirtualKeyModifiers.Menu);
        // Le bouton « Précédent » de la souris.
        PointerPressed += (_, press) =>
        {
            if (press.GetCurrentPoint(this).Properties.PointerUpdateKind == PointerUpdateKind.XButton1Pressed) Return();
        };
        Settle();
    }

    /// <summary>Ce par quoi on déplace la fenêtre.</summary>
    public UIElement Handle => Flap;

    /// <summary>Une touche pour revenir.</summary>
    private void Reach(VirtualKey key, VirtualKeyModifiers with = VirtualKeyModifiers.None)
    {
        var back = new KeyboardAccelerator { Key = key, Modifiers = with };
        back.Invoked += (_, press) =>
        {
            press.Handled = true;
            Return();
        };
        KeyboardAccelerators.Add(back);
        KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;
    }

    private void Return()
    {
        // D'abord le silence, sans refuser l'appel.
        if (calls.Now?.Stage == Stage.Ringing && calls.Rings != null) calls.Hush();
        else if (Question.IsOpen) Question.Escape();
        else if (calling) calls.Fold();
        else session.Back();
    }

    private void Ring(object? sender, PropertyChangedEventArgs change)
    {
        // La fenêtre fermée, rien ici ne dirait qui sonne.
        Ringer.Play(App.Window.Away ? null : App.Alerts.Rings);
        User32.StayAwake(calls.Busy);
        if (calls.Active) second.Start();
        else second.Stop();
        var rings = calls.Now?.Stage == Stage.Ringing;
        // On n'enregistre ni ce qui sonne ni ce qui se dit, et on n'écoute rien par-dessus.
        if ((calls.Busy && !busy) || (rings && calls.Now!.Id != answered))
        {
            Recorder.Hush();
            Sound.Hush();
        }
        busy = calls.Busy;
        if (calls.Now?.Id != answered)
        {
            answered = calls.Now?.Id;
            if (rings) Question.Leave();
            App.Window.Beckon(rings);
        }
        else if (!rings) App.Window.Beckon(false);
        Later();
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Session.Account) && session.Account == null) Images.Forget();
        if (change.PropertyName is nameof(Session.Stage) or nameof(Session.Account) or nameof(Session.Invitation)
            or nameof(Session.Busy) or nameof(Session.Accepting) or nameof(Session.Conversations) or nameof(Session.Stuck)) Later();
    }

    /// <summary>Une fois que tout a fini de changer.</summary>
    private void Later()
    {
        if (pending) return;
        pending = true;
        DispatcherQueue.TryEnqueue(() =>
        {
            pending = false;
            Settle();
        });
    }

    private void Settle()
    {
        var account = session.Account;
        // Ce qui passe avant tout le reste.
        object? first = session.Stage != Session.Stages.Ready ? session.Stage : account?.UnconfirmedCode;
        var viewer = first == null ? session.Screens[^1] as Screen.Viewer : null;
        var screen = session.Screens.Last(one => one is not Screen.Viewer);
        var beside = first == null && ActualWidth >= Wide && screen is Screen.Conversations or Screen.OfFriend;

        foreach (var gone in open.Keys.Where(one => !one.Equals(first) && !(one is Screen kept && session.Screens.Contains(kept))).ToArray())
        {
            if (open.Remove(gone, out var view)) (view as IDisposable)?.Dispose();
        }
        var list = beside ? (ConversationsPage?)View(new Screen.Conversations()) : null;
        var main = first != null ? View(first) : beside && screen is Screen.Conversations ? null : View(screen);
        Choose.Visibility = See.If(main == null);

        // Un écran ne peut pas être à deux endroits, même un instant.
        if (!ReferenceEquals(Side.Content, list)) Side.Content = null;
        var moved = !ReferenceEquals(Middle.Content, main);
        if (moved) Middle.Content = null;
        Side.Content = list;
        if (moved) Middle.Content = main;
        Room.Width = new(beside ? Math.Clamp(ActualWidth * 0.4, 288, 384) : 0);
        Edge.Visibility = See.If(beside);
        if (open.GetValueOrDefault(new Screen.Conversations()) is ConversationsPage all)
        {
            all.Beside = beside;
            all.Current = beside ? (screen as Screen.OfFriend)?.Id : null;
        }
        if (main is ConversationPage conversation) conversation.Alone = !beside;

        var call = calls.Now;
        var was = calling;
        calling = calls.Covers;
        Rings.Show(call?.Stage == Stage.Ringing ? call : null);
        Folded.Show(call?.Stage != Stage.Ringing && calls.Folded ? call : null);
        Called.Show(calling ? call : null);

        var mixed = session.Busy || session.Accepting || session.Invitation is Received.Opening;
        if (calling) Flap.Show(calls.With?.Friend ?? Lining.ExampleId, Narrow, call!.Stage is Stage.Calling or Stage.Connecting);
        else Flap.Show(Owner(screen) ?? Lining.ExampleId, Tall(first, screen, beside), mixed);
        Banners.MaxHeight = Math.Max(1, ActualHeight * 0.4);
        Unsaved.Text = account?.Unsaved == true ? Words.Unsaved : null;
        var calm = first == null && screen is Screen.Conversations or Screen.Account;
        Doubt.Text = calm && account?.RecoveryInDoubt == true ? Words.RecoveryInDoubt : null;

        Offer(first == null, calm || (first == null && screen is Screen.Welcome));

        var over = viewer == null ? null : View(viewer);
        var viewed = !ReferenceEquals(Over.Content, over);
        Over.Content = over;
        Over.Visibility = Banners.Visibility = See.Not(calling);
        Under.Visibility = See.If(over == null && !calling);
        Flap.Above(calling ? Called.Pictured ? "Around" : "Lining" : over == null ? "Paper" : "Over");
        var arrived = calling != was || (!calling && (viewed || (moved && over == null)));
        if (arrived && (calling ? Called : over ?? main ?? list) is IEntered next) Enter(next);
    }

    /// <summary>La nouvelle version se propose là où elle ne dérange pas. Une fois demandée, elle se voit partout.</summary>
    private void Offer(bool open, bool calm)
    {
        Newer.Text = !open ? null : updates.State switch
        {
            Updates.States.Fetching => Words.UpdateFetching,
            Updates.States.Installing => Words.UpdateInstalling,
            Updates.States.Offered when calm => updates.Error is { } error ? Words.UpdateFailed(error) : Words.UpdateOffer,
            _ => null,
        };
        Newer.Link = updates.State != Updates.States.Offered ? null : updates.Error == null ? Words.UpdateTake : Words.Retry;
        Newer.Done = updates.State == Updates.States.Fetching ? updates.Done : null;
    }

    private async void Update() => await updates.Take();

    /// <summary>Le clavier suit, une fois l'écran dessiné.</summary>
    private void Enter(IEntered next)
    {
        var view = (FrameworkElement)next;
        if (!view.IsLoaded) view.Loaded += Ready;
        else Later();

        void Ready(object sender, RoutedEventArgs drawn)
        {
            view.Loaded -= Ready;
            Later();
        }

        // S'il est encore là.
        void Later() => DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
        {
            if (view.IsLoaded) next.Enter();
        });
    }

    private FrameworkElement? View(object what)
    {
        if (open.TryGetValue(what, out var kept)) return kept;
        FrameworkElement? made = what switch
        {
            Session.Stages.Opening => new OpeningPage(),
            Session.Stages.Unavailable => new UnavailablePage(),
            string when session.Account is { } account => new SaveCodePage(account),
            Screen.Welcome => new WelcomePage(),
            Screen.SignUp => new SignUpPage(),
            Screen.Login => new LoginPage(),
            Screen.Recover => new RecoverPage(),
            Screen.Arrival => new ArrivalPage(),
            Screen.Invited => new InvitedPage(),
            Screen.Conversations => new ConversationsPage(),
            Screen.AddFriend => new AddFriendPage(),
            Screen.Account when session.Account != null => new AccountPage(),
            Screen.RenewCode => new RenewCodePage(),
            Screen.DeleteAccount => new DeleteAccountPage(),
            Screen.Conversation { Id: var id } => new ConversationPage(id),
            Screen.Scheduled { Id: var id } => new ScheduledPage(id),
            Screen.Viewer { Id: var id, Message: var message } => new ViewerPage(id, message),
            Screen.Friend { Id: var id } when session.Conversations.FirstOrDefault(one => one.Id == id) is { } friend => new FriendPage(friend),
            _ => null,
        };
        if (made != null) open[what] = made;
        return made;
    }

    /// <summary>L'enveloppe est celle de la personne dont parle l'écran.</summary>
    private string? Owner(Screen screen) => screen switch
    {
        Screen.OfFriend friend => session.Conversations.FirstOrDefault(one => one.Id == friend.Id)?.Friend,
        Screen.Invited when session.Invitation is Received.Open { From: var from } => from.Id,
        _ => session.Account?.Id,
    };

    private double Tall(object? first, Screen screen, bool beside)
    {
        if (beside || ActualHeight < Short || (first == null && screen is Screen.Conversation)) return Narrow;
        var tall = first is Session.Stages || (first == null && screen is Screen.Welcome or Screen.Invited);
        return tall ? Math.Clamp(ActualHeight * 0.3, 160, 272) : 112;
    }

    private void Renew() => session.Go(new Screen.RenewCode());
}
