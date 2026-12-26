using System.Collections.ObjectModel;
using System.ComponentModel;
using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using VirtualKey = Windows.System.VirtualKey;
using Windows.UI.Core;

namespace Messagerie.Screens;

public sealed partial class ConversationPage : UserControl, IEntered, IDisposable
{
    /// <summary>On lit la suite avant que la personne n'arrive en haut, en hauteurs d'écran.</summary>
    private const double Ahead = 1.5;

    /// <summary>Plus haut que cela, on ne suit plus ce qui arrive.</summary>
    private const double Near = 80;
    private readonly Session session = App.Session;
    private readonly string id;
    private readonly long opened = Dates.Now;
    private readonly Discussion discussion;
    private readonly Writing writing;
    private readonly Action stop;
    private readonly DispatcherQueueTimer minute;
    private ScrollViewer? scroll;
    private string? latest;
    private bool arrived;
    private bool marking;
    private bool gone;

    private ObservableCollection<BalloonRow> Balloons { get; } = [];

    public ConversationPage(string id)
    {
        InitializeComponent();
        this.id = id;
        writing = session.Draft(id);
        Entry.Text = writing.Text;
        writing.PropertyChanged += Rewrite;
        discussion = new(
            id,
            before => session.Ask(engine => engine.Messages(id, before)),
            () => session.Ask(engine => engine.Kept(id)),
            messages => session.Ask(engine => engine.Find(id, messages)));
        discussion.PropertyChanged += Read;
        stop = session.Listen(discussion);
        session.PropertyChanged += Changed;
        App.Window.WatchedChanged += Mark;
        minute = DispatcherQueue.CreateTimer();
        minute.Interval = TimeSpan.FromMinutes(1);
        minute.Tick += (_, _) => Show();
        minute.Start();
        SizeChanged += (_, _) => Settle();
        Entry.GotFocus += (_, _) => Look();
        Entry.LostFocus += (_, _) => Look();
        List.Loaded += (_, _) => Watch();
        Loaded += (_, _) => Mark();
        Introduce();
        discussion.Load();
    }

    /// <summary>Toute la largeur : une flèche ramène à la liste.</summary>
    public bool Alone
    {
        set => Back.Visibility = See.If(value);
    }

    private Conversation? Now => session.Conversations.FirstOrDefault(one => one.Id == id);

    public void Dispose()
    {
        gone = true;
        stop();
        minute.Stop();
        writing.PropertyChanged -= Rewrite;
        discussion.PropertyChanged -= Read;
        session.PropertyChanged -= Changed;
        App.Window.WatchedChanged -= Mark;
    }

    public void Enter()
    {
        if (Composer.Visibility == Visibility.Visible) Entry.Focus(FocusState.Programmatic);
        else List.Focus(FocusState.Programmatic);
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        switch (change.PropertyName)
        {
            case nameof(Session.Conversations):
                Introduce();
                Show();
                Mark();
                break;
            case nameof(Session.Typing):
                Introduce();
                break;
            case nameof(Session.Online):
                Introduce();
                // Une lecture ratée faute de réseau reprend avec lui.
                if (session.Online && discussion.Failure != null) discussion.Retry();
                Mark();
                break;
        }
    }

    /// <summary>L'ami, et si on peut encore lui écrire.</summary>
    private void Introduce()
    {
        if (Now is not { } now) return;
        var name = now.ShownName();
        Named.Text = name;
        AutomationProperties.SetName(this, name);
        Offline.On = !session.Online;
        var same = session.Conversations.Any(one => one.Id != id && one.ShownName() == name);
        var doing = !session.Online ? null : session.Typing.Contains(id) ? Words.Typing : same ? now.Friend : null;
        (Doing.Text, Doing.Visibility) = (doing ?? "", See.Any(doing));
        Composer.Visibility = See.If(now.AreFriends());
        Closed.Visibility = See.Not(now.AreFriends());
        Closed.Text = now.Friendship == Friendship.Deleted ? Words.DeletedAccount : Words.Removed;
    }

    private void Read(object? sender, PropertyChangedEventArgs change)
    {
        Show();
        Mark();
    }

    private void Show()
    {
        if (Now is not { } now) return;
        var name = now.ShownName();
        Lists.Settle(
            Balloons, Rows.Of(discussion.Messages, now.FriendRead, Dates.Now),
            balloon => balloon.Shown.Key, (key, balloon) => new(key, balloon, name));
        var empty = Balloons.Count == 0;
        // Sans réseau, le haut de l'écran le dit déjà.
        var failure = session.Online || empty ? discussion.Failure : null;
        if (failure != null || Unread.Text != null) Unread.Text = failure == null ? null : Words.Error(failure);
        Again.Visibility = See.If(failure != null);
        Nothing.Visibility = See.If(empty && !discussion.Loading && failure == null && now.AreFriends());
        Arrive(name);
        Reach();
    }

    /// <summary>Un nouveau message : on le suit si on est en bas, ou si c'est le nôtre.</summary>
    private void Arrive(string friend)
    {
        if (discussion.Messages is not [.., var newest] || newest.Key == latest) return;
        var first = latest == null;
        latest = newest.Key;
        var theirs = !newest.Message.FromMe && newest.Message.At >= opened;
        if (theirs && !first) List.Tell(Words.Said(friend, Words.Summary(newest.Message)));
        if (first || newest.Unsaved || !IsAway) Follow();
        else
        {
            arrived = true;
            Place();
        }
    }

    private bool IsAway => scroll != null && scroll.ScrollableHeight - scroll.VerticalOffset > Near;

    private void Follow()
    {
        if (Balloons.Count > 0) List.ScrollIntoView(Balloons[^1], ScrollIntoViewAlignment.Leading);
    }

    private void Watch()
    {
        if (scroll != null || Inner(List) is not { } found) return;
        scroll = found;
        scroll.ViewChanged += (_, _) =>
        {
            Place();
            Reach();
        };
        Follow();
        Reach();
    }

    private static ScrollViewer? Inner(DependencyObject from)
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(from); i++)
        {
            var child = VisualTreeHelper.GetChild(from, i);
            if ((child as ScrollViewer ?? Inner(child)) is { } found) return found;
        }
        return null;
    }

    /// <summary>Le bouton qui ramène en bas.</summary>
    private void Place()
    {
        if (!IsAway) arrived = false;
        Under.Visibility = See.If(IsAway);
        Down.Content = arrived ? Words.Arrived : Words.Down;
        Down.Style = App.Of<Style>(arrived ? "SmallPrimaryButton" : "SmallButton");
    }

    /// <summary>Lit la page d'avant quand on s'approche du haut.</summary>
    private void Reach()
    {
        if (scroll == null || !discussion.More || discussion.Loading || discussion.Failure != null) return;
        if (scroll.VerticalOffset < scroll.ViewportHeight * Ahead) discussion.Older();
    }

    /// <summary>
    /// Lu, si la personne regarde. Tant que l'appareil n'a pas tout reçu, c'est à redire.
    /// </summary>
    private async void Mark()
    {
        if (marking || !IsLoaded || !App.Window.Watched || !session.Online || discussion.Loading || discussion.Failure != null) return;
        if (Now is not { Unread: > 0 }) return;
        marking = true;
        await session.Attempt(engine => engine.MarkRead(id));
        marking = false;
    }

    /// <summary>Le texte reste au milieu, la barre de défilement au bord.</summary>
    private void Settle()
    {
        var side = Math.Max(20, (ActualWidth - 736) / 2);
        List.Padding = new(side, 0, side, 0);
    }

    private void Look()
    {
        var here = Entry.FocusState != FocusState.Unfocused;
        Frame.BorderBrush = App.Of<Brush>(here ? "Action" : "Line");
        Frame.BorderThickness = new(here ? 3 : 2);
        Frame.Margin = new(here ? -1 : 0);
    }

    private void Type(object sender, TextChangedEventArgs change)
    {
        if (writing.Text == Written) return;
        writing.Text = Written;
        if (Written.Length > 0) session.Wrote(id);
    }

    /// <summary>Un message qui n'est pas parti a rendu son texte, peut-être à une page fermée depuis.</summary>
    private void Rewrite(object? sender, PropertyChangedEventArgs change)
    {
        if (writing.Text == Written) return;
        Entry.Text = writing.Text;
        Entry.SelectionStart = Entry.Text.Length;
    }

    /// <summary>Windows sépare les lignes à sa façon.</summary>
    private string Written => Entry.Text.ReplaceLineEndings("\n");

    /// <summary>Entrée envoie, Maj + Entrée va à la ligne.</summary>
    private void Press(object sender, KeyRoutedEventArgs press)
    {
        if (press.Key != VirtualKey.Enter) return;
        var shift = InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift);
        if (shift.HasFlag(CoreVirtualKeyStates.Down)) return;
        press.Handled = true;
        Send();
    }

    private async void Send()
    {
        var text = Written;
        Entry.Focus(FocusState.Programmatic);
        if (string.IsNullOrWhiteSpace(text)) return;
        Trouble.Text = null;
        writing.Text = "";
        session.Sent(id);
        var error = await session.Attempt(
            _ => discussion.Send(text, null, () => session.Keep(engine => engine.Send(id, new(text, null, null, null)))));
        if (error == null) return;
        writing.GiveBack(text);
        if (gone) session.Notice = Words.Error(error);
        else Trouble.Text = Words.Error(error);
    }

    private async void Discard(object? sender, Balloon balloon)
    {
        var message = balloon.Message.Id;
        if (await session.Attempt(engine => engine.Discard(id, message)) == null) discussion.Forget(message);
    }

    private void Retry() => discussion.Retry();

    private void Return() => session.Back();

    private void Card() => session.Go(new Screen.Friend(id));
}
