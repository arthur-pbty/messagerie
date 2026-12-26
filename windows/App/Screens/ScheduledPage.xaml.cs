using System.Collections.ObjectModel;
using System.ComponentModel;
using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

/// <summary>Les messages programmés d'une discussion.</summary>
public sealed partial class ScheduledPage : UserControl, IEntered, IDisposable
{
    private readonly Session session = App.Session;
    private readonly string id;
    private readonly Scheduled scheduled;
    private readonly Action stop;
    private readonly DispatcherQueueTimer minute;
    private string? failed;
    private bool busy;

    private ObservableCollection<PlannedRow> Lines { get; } = [];

    public ScheduledPage(string id)
    {
        InitializeComponent();
        this.id = id;
        scheduled = new(session, id);
        stop = session.Listen(scheduled);
        scheduled.PropertyChanged += Changed;
        session.PropertyChanged += Heard;
        minute = DispatcherQueue.CreateTimer();
        minute.Interval = TimeSpan.FromMinutes(1);
        minute.Tick += (_, _) => Show();
        minute.Start();
        Show();
        Read();
    }

    public void Dispose()
    {
        stop();
        minute.Stop();
        scheduled.PropertyChanged -= Changed;
        session.PropertyChanged -= Heard;
    }

    public void Enter() => Sheet.Enter();

    private Conversation? Now => session.Conversations.FirstOrDefault(one => one.Id == id);

    private void Read()
    {
        failed = null;
        scheduled.Read();
    }

    private void Heard(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Session.Conversations)) Show();
        // Avec le réseau reviennent ceux des autres appareils.
        if (change.PropertyName == nameof(Session.Online)) Read();
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Scheduled.Notice))
        {
            (Told.Text, Told.Visibility) = (scheduled.Notice ?? "", See.Any(scheduled.Notice));
            if (scheduled.Notice is { } notice) Told.Tell(notice);
        }
        Show();
    }

    private void Show()
    {
        if (Now is not { } now) return;
        // Il peut être dans la liste des discussions, à côté.
        var here = See.IsHeld(this);
        To.Text = Words.ScheduledTo(now.ShownName());
        Lists.Settle(
            Lines, Rows.Of(scheduled.Messages ?? [], Dates.Now, now.AreFriends()), line => line.Message.Id, (key, line) => new(key, line));
        var failure = failed ?? scheduled.Failure;
        var told = failure == null ? null : Words.Error(failure);
        if (Trouble.Text != told) Trouble.Text = told;
        Again.Visibility = See.If(scheduled.Failure != null);
        Nothing.Visibility = See.If(scheduled.Messages is { Count: 0 } && failure == null);
        if (here) Sheet.Hold();
    }

    private static Message Of(object sender) => ((PlannedRow)((FrameworkElement)sender).DataContext).Value.Message;

    private async void Change(object sender, RoutedEventArgs click)
    {
        var message = Of(sender);
        await Schedule.Ask(this, message, (at, text) => scheduled.Change(message, text, at));
    }

    private async void SendNow(object sender, RoutedEventArgs click)
    {
        if (busy) return;
        busy = true;
        var message = Of(sender);
        failed = await scheduled.Change(message, message.Text, null);
        busy = false;
        Show();
    }

    private async void Remove(object sender, RoutedEventArgs click)
    {
        var message = Of(sender);
        await Confirm.Ask(
            this, Words.UnscheduleTitle, Words.UnscheduleText, Words.Keep,
            new Answer(Words.Delete, Danger: true, () => scheduled.Remove(message)));
    }
}
