using System.ComponentModel;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Être prévenu, ou non.</summary>
public sealed partial class AlertsChoice : UserControl
{
    private readonly Alerts alerts = App.Alerts;

    public AlertsChoice()
    {
        InitializeComponent();
        Loaded += (_, _) =>
        {
            alerts.PropertyChanged -= Changed;
            alerts.PropertyChanged += Changed;
            Show();
        };
        Unloaded += (_, _) =>
        {
            // Peut arriver après le retour à l'écran.
            if (!IsLoaded) alerts.PropertyChanged -= Changed;
        };
        Show();
    }

    /// <summary>Proposé sur l'accueil, avec « Plus tard ».</summary>
    public bool Offer
    {
        get;
        set
        {
            field = value;
            Show();
        }
    }

    /// <summary>La personne a choisi : la question s'en va.</summary>
    public event Action? Answered;

    private bool On => alerts.State is Alerts.States.On or Alerts.States.Blocked;

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Alerts.State)) Show();
    }

    private void Show()
    {
        Told.Text = alerts.State switch
        {
            Alerts.States.On => Words.NotifyOn,
            Alerts.States.Blocked => Words.NotifyBlocked,
            _ => Offer ? Words.NotifyOffer : Words.NotifyHint,
        };
        Turning.Content = On ? Words.NotifyTurnOff : Words.NotifyTurnOn;
        Settings.Visibility = See.If(alerts.State == Alerts.States.Blocked);
        Waiting.Visibility = See.If(Offer);
    }

    private void Turn()
    {
        var error = On ? alerts.TurnOff() : alerts.TurnOn();
        Trouble.Text = error == null ? null : Words.Error(error);
        if (error != null) return;
        // La question partie, il faut bien dire où trouver l'app.
        if (Offer) App.Session.Notice = Told.Text;
        else Told.Tell(Told.Text);
        Answered?.Invoke();
    }

    private void Wait()
    {
        alerts.Later();
        Answered?.Invoke();
    }

    private async void Open() => await Windows.System.Launcher.LaunchUriAsync(new("ms-settings:notifications"));
}
