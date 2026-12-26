using System.Collections.ObjectModel;
using System.ComponentModel;
using Messagerie.Parts;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

public sealed partial class ConversationsPage : UserControl, IEntered, IDisposable
{
    /// <summary>De quoi dépasse le fond de la discussion ouverte.</summary>
    private const double Spill = 12;
    private readonly Session session = App.Session;
    private readonly DispatcherQueueTimer minute;

    /// <summary>La dernière ouverte.</summary>
    private string? last;

    private ObservableCollection<LineRow> Lines { get; } = [];

    public ConversationsPage()
    {
        InitializeComponent();
        session.PropertyChanged += Changed;
        App.Alerts.PropertyChanged += Changed;
        // Le bouton touché s'en va : le clavier va à la suite.
        Offer.Answered += Enter;
        minute = DispatcherQueue.CreateTimer();
        minute.Interval = TimeSpan.FromMinutes(1);
        minute.Tick += (_, _) => Show();
        minute.Start();
        SizeChanged += (_, _) => Settle();
        Show();
    }

    /// <summary>À côté d'une discussion, la liste a un titre plus petit.</summary>
    public bool Beside
    {
        get;
        set
        {
            field = value;
            Named.Style = App.Of<Style>(value ? "BarText" : "TitleText");
            Settle();
        }
    }

    /// <summary>La discussion ouverte à côté.</summary>
    public string? Current
    {
        get;
        set
        {
            field = value;
            List.SelectedItem = Lines.FirstOrDefault(line => line.Key == value);
        }
    }

    public void Dispose()
    {
        session.PropertyChanged -= Changed;
        App.Alerts.PropertyChanged -= Changed;
        minute.Stop();
    }

    /// <summary>Le clavier va à la discussion d'où l'on revient, sinon à la première.</summary>
    public void Enter()
    {
        var line = Lines.FirstOrDefault(line => line.Key == last) ?? Lines.FirstOrDefault();
        var there = line == null ? null : List.ContainerFromItem(line) as Control;
        (there ?? Adding).Focus(FocusState.Programmatic);
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName is nameof(Session.Conversations) or nameof(Session.Typing) or nameof(Session.Known) or nameof(Session.Online) or nameof(Alerts.State)) Show();
    }

    private void Show()
    {
        Lists.Settle(Lines, Rows.Of(session.Conversations, session.Typing, Dates.Now), line => line.Id, (key, line) => new(key, line));
        // Une ligne déplacée perd sa sélection.
        Current = Current;
        Offline.On = !session.Online;
        Offer.Visibility = See.If(App.Alerts.Offered && Lines.Count > 0);
        Nobody.Visibility = See.If(session.Known && Lines.Count == 0);
        Searching.On = !session.Known && Lines.Count == 0;
    }

    /// <summary>Pas plus large qu'une page, mais la barre de défilement reste au bord.</summary>
    private void Settle()
    {
        var side = Math.Max(20, (ActualWidth - 432) / 2) - Spill;
        List.Padding = new(side, 0, side, 0);
    }

    private void Open(object sender, ItemClickEventArgs click)
    {
        last = ((LineRow)click.ClickedItem).Key;
        session.OpenConversation(last);
    }

    private void Account() => session.Go(new Screen.Account());

    private void Add() => session.Go(new Screen.AddFriend());
}
