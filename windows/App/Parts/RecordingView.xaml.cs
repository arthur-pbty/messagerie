using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Messagerie.Parts;

/// <summary>Un message vocal pendant qu'on le dit, à la place du champ.</summary>
public sealed partial class RecordingView : UserControl
{
    private Recorder? recorder;

    public RecordingView() => InitializeComponent();

    public event Action? Dropped;

    public event Action? Sent;

    /// <param name="now">`null` : plus rien à montrer.</param>
    internal void Show(Recorder? now)
    {
        if (recorder != null) recorder.PropertyChanged -= Changed;
        recorder = now;
        Visibility = See.If(now != null);
        Stopped.Text = null;
        if (now == null) return;
        now.PropertyChanged += Changed;
        Colour();
        Paint();
    }

    private void Colour()
    {
        if (recorder?.Full == true) Stopped.Text = Words.VoiceStopped;
        Sounds.Ink = App.Of<Brush>(recorder?.Full == true ? "InkSoft" : "Red");
    }

    /// <summary>Le clavier est sur « Envoyer » : Entrée suffit pour finir.</summary>
    public void Enter() => Sending.Focus(FocusState.Programmatic);

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Recorder.Full)) Colour();
        Paint();
    }

    private void Paint()
    {
        if (recorder is not { } now) return;
        Sounds.Show([.. now.Latest]);
        Clock.Text = Messagerie.Voice.Clock(now.Seconds);
        AutomationProperties.SetName(Clock, $"{Words.VoiceRecording}, {Clock.Text}");
    }

    private void Forget() => Dropped?.Invoke();

    private void Send()
    {
        // Un double clic par erreur.
        if (recorder?.Seconds >= Messagerie.Voice.Shortest) Sent?.Invoke();
    }
}
