using System.ComponentModel;
using System.Globalization;
using Messagerie.Native;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;

namespace Messagerie.Parts;

/// <summary>Un message vocal : l'écouter, y avancer, aller plus vite.</summary>
public sealed partial class VoiceView : UserControl
{
    private Shelved? shelf;
    private bool leaving;

    /// <summary>La barre bouge toute seule, pas la personne.</summary>
    private bool showing;

    public VoiceView()
    {
        InitializeComponent();
        // Dans la liste, Windows peut annoncer le départ après le retour.
        Loaded += (_, _) => Follow();
        Unloaded += (_, _) => Follow();
    }

    private void Follow()
    {
        Listening.Changed -= Paint;
        App.Session.Calls.PropertyChanged -= Changed;
        if (!IsLoaded) return;
        Listening.Changed += Paint;
        App.Session.Calls.PropertyChanged += Changed;
        Paint();
    }

    /// <param name="going">Le nôtre, en train de partir.</param>
    internal void Show(Shelved now, Brush ink, bool going)
    {
        Drawn.Ink = Sounds.Ink = Clock.Foreground = Hurrying.Foreground = ink;
        leaving = going;
        if (shelf != now)
        {
            if (shelf != null) shelf.PropertyChanged -= Changed;
            shelf = now;
            now.PropertyChanged += Changed;
            Sounds.Show(((FileKind.Voice)now.File.Kind).Bars);
        }
        Paint();
    }

    private void Changed(object? sender, PropertyChangedEventArgs change) => Paint();

    private void Paint()
    {
        if (shelf?.File.Kind is not FileKind.Voice voice) return;
        var sound = Listening.Of(shelf);
        // Un vocal du site ne dit pas toujours combien il dure.
        var length = Math.Max(1, sound?.Length > 0 ? sound.Length : voice.Seconds);
        var at = sound != null && sound.At < length ? sound.At : 0;

        Playing.Visibility = See.If(!leaving);
        Playing.IsEnabled = !App.Session.Calls.Busy;
        var act = sound?.Playing == true ? Words.SoundPause : Words.SoundPlay;
        Drawn.Kind = sound?.Playing == true ? Signs.Pause : Signs.Play;
        AutomationProperties.SetName(Playing, act);
        ToolTipService.SetToolTip(Playing, act);

        Sounds.Done = at > 0 ? at / length : 1;
        showing = true;
        (Bar.Maximum, Bar.Value) = (length, at);
        showing = false;
        Bar.Visibility = See.If(!leaving);
        AutomationProperties.SetHelpText(Bar, Words.SoundPosition(Messagerie.Voice.Clock(at), Messagerie.Voice.Clock(length)));
        var going = leaving || (shelf.Arriving && !shelf.Light);
        Clock.Text = going ? Words.Percent(shelf.Done) : Messagerie.Voice.Clock(at > 0 ? at : voice.Seconds);

        Hurrying.Visibility = See.If(!leaving);
        Hurrying.Content = $"{Listening.Speed.ToString(CultureInfo.GetCultureInfo("fr-FR"))}×";
        AutomationProperties.SetName(Hurrying, Words.SoundSpeed(Listening.Speed));
    }

    public void Toggle()
    {
        if (leaving || shelf == null) return;
        if (Listening.Of(shelf) is not { } sound) Listening.Play(shelf);
        else if (sound.Playing) sound.Pause();
        else sound.Play();
    }

    private void Move(object sender, RangeBaseValueChangedEventArgs change)
    {
        if (showing || shelf == null) return;
        if (Listening.Of(shelf) is { } sound) sound.Seek(change.NewValue);
        else Listening.Play(shelf, change.NewValue);
    }

    private void Hurry() => Listening.Hurry();
}
