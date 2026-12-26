using System.ComponentModel;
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
    private readonly Session session = App.Session;

    /// <summary>Ceux qui sont ouverts, même recouverts : en revenant, on retrouve ce qu'on y a écrit.</summary>
    private readonly Dictionary<object, FrameworkElement> open = [];
    private bool pending;

    public Shell()
    {
        InitializeComponent();
        session.PropertyChanged += Changed;
        session.Screens.CollectionChanged += (_, _) => Later();
        SizeChanged += (_, _) => Settle();
        Reach(VirtualKey.Escape);
        Reach(VirtualKey.Left, VirtualKeyModifiers.Menu);
        // Le bouton « Précédent » de la souris.
        PointerPressed += (_, press) =>
        {
            if (press.GetCurrentPoint(this).Properties.PointerUpdateKind == PointerUpdateKind.XButton1Pressed) session.Back();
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
            if (Question.IsOpen) return;
            press.Handled = true;
            session.Back();
        };
        KeyboardAccelerators.Add(back);
        KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;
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

        Flap.Show(Owner(screen) ?? Lining.ExampleId, Tall(first, screen, beside), session.Busy || session.Accepting || session.Invitation is Received.Opening);
        Banners.MaxHeight = Math.Max(1, ActualHeight * 0.4);
        Unsaved.Text = account?.Unsaved == true ? Words.Unsaved : null;
        var calm = first == null && screen is Screen.Conversations or Screen.Account;
        Doubt.Text = calm && account?.RecoveryInDoubt == true ? Words.RecoveryInDoubt : null;

        var over = viewer == null ? null : View(viewer);
        var viewed = !ReferenceEquals(Over.Content, over);
        Over.Content = over;
        Under.Visibility = See.If(over == null);
        Flap.Above(over == null ? "Paper" : "Over");
        if ((over ?? main ?? list) is IEntered next && (viewed || (moved && over == null))) Enter(next);
    }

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
        if (beside || ActualHeight < Short || (first == null && screen is Screen.Conversation)) return 48;
        var tall = first is Session.Stages || (first == null && screen is Screen.Welcome or Screen.Invited);
        return tall ? Math.Clamp(ActualHeight * 0.3, 160, 272) : 112;
    }

    private void Renew() => session.Go(new Screen.RenewCode());
}
