using System.ComponentModel;
using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Windows.Foundation;
using VirtualKey = Windows.System.VirtualKey;

namespace Messagerie.Screens;

/// <summary>Une photo ou une vidéo en grand.</summary>
public sealed partial class ViewerPage : UserControl, IEntered, IDisposable
{
    /// <summary>Au double clic.</summary>
    private const float Closer = 2.5f;

    /// <summary>Une petite image n'est pas étirée davantage.</summary>
    private const double Stretched = 2;
    private readonly Session session = App.Session;
    private readonly Shelved shelf;
    private Sound? sound;
    private Size natural;
    private Point? held;
    private bool showing;
    private bool gone;

    public ViewerPage(string id, Message message)
    {
        InitializeComponent();
        shelf = session.Shelf(id, message);
        shelf.PropertyChanged += Changed;
        session.Calls.PropertyChanged += Changed;
        AutomationProperties.SetName(this, Words.Summary(message));
        AutomationProperties.SetName(Zoom, Words.Summary(message));
        App.Window.VisibilityChanged += Hide;
        Stage.SizeChanged += (_, _) => Fit();
        Photo.DoubleTapped += (_, tap) => Magnify(Zoom.ZoomFactor > 1.05f ? 1 : Closer, tap.GetPosition(Zoom));
        Photo.PointerPressed += Hold;
        Photo.PointerMoved += Drag;
        Photo.PointerReleased += (_, _) => Photo.ReleasePointerCaptures();
        Photo.PointerCaptureLost += (_, _) => held = null;
        Paint();
        Load();
    }

    public void Enter() => Closing.Focus(FocusState.Programmatic);

    public void Dispose()
    {
        gone = true;
        shelf.PropertyChanged -= Changed;
        session.Calls.PropertyChanged -= Changed;
        App.Window.VisibilityChanged -= Hide;
        Film?.SetMediaPlayer(null);
        sound?.Dispose();
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Shelved.Told) && shelf.Told is { } told) Told.Tell(told);
        Paint();
    }

    private async void Load()
    {
        if (!await shelf.Load() || gone || shelf.Open() is not { } contents) return;
        if (shelf.File.Kind is FileKind.Image kind) await Draw(contents, kind);
        else Listen(contents);
        if (!gone) Paint();
    }

    private async Task Draw(Contents contents, FileKind.Image kind)
    {
        var drawn = await Images.Drawn(contents, kind, Images.LargestSide);
        if (drawn == null) shelf.Broken = true;
        natural = new(kind.Width, kind.Height);
        Photo.Source = drawn;
        Zoom.Visibility = See.If(drawn != null);
        Fit();
    }

    private void Listen(Contents contents)
    {
        sound?.Dispose();
        sound = null;
        try
        {
            FindName(nameof(Film));
            sound = new(contents);
            sound.PropertyChanged += (_, _) => Paint();
            Film.SetMediaPlayer(sound.Player);
            sound.Play();
        }
        catch (Exception)
        {
            sound?.Dispose();
            sound = null;
            contents.Dispose();
            shelf.Broken = true;
        }
    }

    /// <summary>L'image tient entière dans la place qu'il y a.</summary>
    private void Fit()
    {
        if (natural.Width <= 0 || Stage.ActualWidth <= 0 || Stage.ActualHeight <= 0) return;
        var scale = Math.Min(Stretched, Math.Min(Stage.ActualWidth / natural.Width, Stage.ActualHeight / natural.Height));
        (Photo.Width, Photo.Height) = (natural.Width * scale, natural.Height * scale);
        // La plus petite dimension reste au milieu.
        Photo.Margin = new(
            Math.Max(0, (Stage.ActualWidth - Photo.Width) / 2), Math.Max(0, (Stage.ActualHeight - Photo.Height) / 2),
            Math.Max(0, (Stage.ActualWidth - Photo.Width) / 2), Math.Max(0, (Stage.ActualHeight - Photo.Height) / 2));
    }

    /// <param name="at">Ce point de l'écran ne bouge pas.</param>
    private void Magnify(float zoom, Point at)
    {
        zoom = Math.Clamp(zoom, Zoom.MinZoomFactor, Zoom.MaxZoomFactor);
        var by = zoom / Zoom.ZoomFactor;
        Zoom.ChangeView((Zoom.HorizontalOffset + at.X) * by - at.X, (Zoom.VerticalOffset + at.Y) * by - at.Y, zoom);
    }

    private void Press(object sender, KeyRoutedEventArgs press)
    {
        // Les deux « + » et les deux « - » du clavier.
        float? by = press.Key switch
        {
            VirtualKey.Add or (VirtualKey)187 => 1.5f,
            VirtualKey.Subtract or (VirtualKey)189 => 1 / 1.5f,
            _ => null,
        };
        if (by is not { } times) return;
        press.Handled = true;
        Magnify(Zoom.ZoomFactor * times, new(Zoom.ActualWidth / 2, Zoom.ActualHeight / 2));
    }

    /// <summary>La souris tire l'image agrandie. Au doigt, Windows le fait déjà.</summary>
    private void Hold(object sender, PointerRoutedEventArgs press)
    {
        if (press.Pointer.PointerDeviceType != PointerDeviceType.Mouse || Zoom.ZoomFactor <= 1) return;
        held = press.GetCurrentPoint(this).Position;
        Photo.CapturePointer(press.Pointer);
    }

    private void Drag(object sender, PointerRoutedEventArgs move)
    {
        if (held is not { } from) return;
        var at = move.GetCurrentPoint(this).Position;
        Zoom.ChangeView(Zoom.HorizontalOffset + from.X - at.X, Zoom.VerticalOffset + from.Y - at.Y, null, disableAnimation: true);
        held = at;
    }

    private void Paint()
    {
        var film = shelf.File.Kind is FileKind.Video;
        var broken = shelf.Broken || sound?.Broken == true;
        var says = broken ? film ? Words.BrokenVideo : Words.BrokenImage
            : shelf.Failure is { } failure ? Words.NotReceived(failure)
            : shelf.Arriving ? Words.Percent(shelf.Done) : null;
        (Saying.Text, Saying.Visibility) = (says ?? "", See.Any(says));
        Again.Visibility = See.If(!broken && shelf.Failure != null);
        Stopping.Visibility = See.If(shelf.Arriving);
        var told = shelf.Told == says ? null : shelf.Told;
        (Told.Text, Told.Visibility) = (told ?? "", See.Any(told));

        var watched = sound is { Broken: false };
        Controls.Visibility = See.If(watched);
        if (Film != null) Film.Visibility = Controls.Visibility;
        if (sound is not { Broken: false } now) return;
        Drawn.Kind = now.Playing ? Signs.Pause : Signs.Play;
        var act = now.Playing ? Words.SoundPause : Words.SoundPlay;
        AutomationProperties.SetName(Playing, act);
        Playing.IsEnabled = !session.Calls.Busy;
        ToolTipService.SetToolTip(Playing, act);
        showing = true;
        (Bar.Maximum, Bar.Value) = (Math.Max(0.1, now.Length), now.At);
        showing = false;
        Clock.Text = Words.SoundPosition(Voice.Clock(now.At), Voice.Clock(now.Length));
    }

    /// <summary>La personne choisit une place. Sinon, c'est la vidéo qui avance.</summary>
    private void Move(object sender, RangeBaseValueChangedEventArgs change)
    {
        if (!showing) sound?.Seek(change.NewValue);
    }

    private void Toggle()
    {
        if (sound?.Playing == true) sound.Pause();
        else sound?.Play();
    }

    /// <summary>Réduite, l'app se tait.</summary>
    private void Hide(object sender, WindowVisibilityChangedEventArgs change)
    {
        if (!change.Visible) sound?.Pause();
    }

    private void Stop()
    {
        shelf.Stop();
        Return();
    }

    private void Save() => Downloads.Save(shelf);

    private void Return() => session.Back();
}
