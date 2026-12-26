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
    private readonly Composer composer;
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
        discussion = session.Discuss(id);
        composer = Writes.Open(id, discussion);
        discussion.PropertyChanged += Read;
        stop = session.Listen(discussion);
        session.PropertyChanged += Changed;
        session.Calls.PropertyChanged += Engage;
        App.Window.WatchedChanged += Mark;
        minute = DispatcherQueue.CreateTimer();
        minute.Interval = TimeSpan.FromMinutes(1);
        minute.Tick += (_, _) => Show();
        minute.Start();
        SizeChanged += (_, _) => Settle();
        List.GettingFocus += Land;
        List.Loaded += (_, _) => Watch();
        Loaded += (_, _) => Mark();
        Accept();
        Introduce();
        Engage(null, new(null));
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
        Listening.Stop(id);
        session.Unshelve(id);
        minute.Stop();
        Writes.Close();
        discussion.PropertyChanged -= Read;
        session.PropertyChanged -= Changed;
        session.Calls.PropertyChanged -= Engage;
        App.Window.WatchedChanged -= Mark;
    }

    public void Enter()
    {
        if (Resume()) return;
        if (Writes.Visibility == Visibility.Visible) Writes.Enter();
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
            case nameof(Session.Sending):
                Show();
                break;
            case nameof(Session.Typing):
                Introduce();
                break;
            case nameof(Session.Online):
                Introduce();
                Show();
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
        Writes.Introduce(now);
        Writes.Visibility = Phones.Visibility = See.If(now.AreFriends());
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
        // Ce qui attend l'envoi d'un fichier vient après tout le reste.
        var sending = session.Sending.Where(one => one.Conversation == id).Select(Shown.Of);
        Lists.Settle(
            Balloons, Rows.Of([.. discussion.Messages, .. sending], now, Dates.Now, session.Online, discussion.Quote,
                shown => session.Shelf(id, shown.Message)),
            balloon => balloon.Shown.Key, (key, balloon) => new(key, balloon));
        var empty = Balloons.Count == 0;
        // Sans réseau, le haut de l'écran le dit déjà.
        var failure = session.Online || empty ? discussion.Failure : null;
        if (failure != null || Unread.Text != null) Unread.Text = failure == null ? null : Words.Error(failure);
        Again.Visibility = See.If(failure != null);
        Nothing.Visibility = See.If(empty && !discussion.Loading && failure == null && now.AreFriends());
        Arrive(name);
        Reach();
        Leave();
    }

    /// <summary>Un nouveau message : on le suit si on est en bas, ou si c'est le nôtre.</summary>
    private void Arrive(string friend)
    {
        if (Balloons is not [.., { Value.Shown: var newest }] || newest.Key == latest) return;
        var first = latest == null;
        latest = newest.Key;
        var theirs = !newest.Message.FromMe && newest.Message.At >= opened;
        if (theirs && !first) List.Tell(Words.Said(friend, Words.Summary(newest.Message)));
        if (first || newest.Unsaved || newest.Outgoing != null || !IsAway) Descend();
        else
        {
            arrived = true;
            Place();
        }
    }

    /// <summary>Venu d'ailleurs avec Tab, le clavier va au message le plus récent, tout près.</summary>
    private void Land(UIElement sender, GettingFocusEventArgs moving)
    {
        if (moving.Direction is not (FocusNavigationDirection.Next or FocusNavigationDirection.Previous)) return;
        if (Over(moving.OldFocusedElement as DependencyObject) != null || Balloons.Count == 0) return;
        if (List.ContainerFromItem(Balloons[^1]) is not Control newest || newest == moving.NewFocusedElement) return;
        // La liste remet le clavier où elle veut, sans fin, si on le change ici : on y va juste après.
        if (moving.TryCancel()) DispatcherQueue.TryEnqueue(() => newest.Focus(FocusState.Keyboard));
    }

    private bool IsAway => scroll != null && scroll.ScrollableHeight - scroll.VerticalOffset > Near;

    private void Descend()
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
        Descend();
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
        if (marking || !IsLoaded || !App.Window.Watched || session.Calls.Covers || !session.Online || discussion.Loading || discussion.Failure != null) return;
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

    /// <summary>Un seul appel à la fois, et le micro est à lui.</summary>
    private void Engage(object? sender, PropertyChangedEventArgs change)
    {
        Phoning.IsEnabled = Filming.IsEnabled = !session.Calls.Active;
        Writes.Listens = !session.Calls.Busy;
        // L'écran d'appel vient peut-être de découvrir des messages.
        Mark();
    }

    private void Phone() => session.Calls.Start(id, video: false);

    private void Film() => session.Calls.Start(id, video: true);

    private void Redial(object? sender, Balloon balloon) => session.Calls.Start(id, balloon.Call!.Video);

    private void Retry() => discussion.Retry();

    private void Return() => session.Back();

    private void Card()
    {
        Writes.Put();
        session.Go(new Screen.Friend(id));
    }
}
