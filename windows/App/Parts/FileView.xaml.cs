using System.ComponentModel;
using Messagerie.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Messagerie.Parts;

/// <summary>Le fichier d'un message : une image, ou une carte à enregistrer.</summary>
public sealed partial class FileView : UserControl
{
    /// <summary>De quoi rester net sur un écran agrandi deux fois.</summary>
    private const uint Side = 720;

    /// <summary>Une grande photo prend beaucoup de mémoire, le temps de la réduire.</summary>
    private static readonly SemaphoreSlim drawing = new(2);
    private Shelved? shelf;
    private double room = 300;

    /// <summary>Fait au premier message vocal.</summary>
    private VoiceView? voice;

    /// <summary>Le nôtre, en train de partir.</summary>
    private bool leaving;

    public FileView()
    {
        InitializeComponent();
        Opening.Click += (_, _) => Opened?.Invoke();
    }

    /// <summary>À montrer en grand.</summary>
    public event Action? Opened;

    /// <summary>Notre fichier ne doit plus partir.</summary>
    public event Action? Withdrawn;

    private bool IsSeen => shelf is { File.Kind: FileKind.Video } or { File.Kind: FileKind.Image, Broken: false };

    private bool IsHeard => shelf is { File.Kind: FileKind.Voice, Broken: false };

    /// <summary>La largeur de l'image. Zéro : ce n'en est pas une.</summary>
    public double Wide => IsSeen ? Frame.Width : 0;

    /// <param name="wide">La largeur que la bulle peut prendre.</param>
    public void Fit(double wide)
    {
        room = wide;
        (uint Width, uint Height) size = shelf?.File.Kind switch
        {
            FileKind.Image image => (image.Width, image.Height),
            FileKind.Video video => (video.Width, video.Height),
            _ => default,
        };
        (Frame.Width, Frame.Height) = Files.Place(size.Width, size.Height, room);
    }

    /// <param name="ink">La couleur du texte dans cette bulle.</param>
    public void Show(Balloon balloon, Brush ink)
    {
        Trouble.Foreground = Saved.Foreground = Named.Foreground = Detail.Foreground = Again.Foreground = Halting.Foreground = Leaf.Ink = ink;
        leaving = balloon.Shown.Outgoing is { Failure: null };
        var now = balloon.Shelf;
        if (shelf != now)
        {
            if (shelf != null) shelf.PropertyChanged -= Changed;
            shelf = now;
            Blur.Source = Photo.Source = null;
            Fit(room);
            if (now != null)
            {
                now.PropertyChanged += Changed;
                Start(now);
            }
        }
        if (now?.File.Kind is FileKind.Voice)
        {
            Heard.Child = voice ??= new();
            voice.Show(now, ink, leaving);
        }
        Paint();
    }

    /// <summary>Ce que fait la touche Entrée sur ce message.</summary>
    public void Act()
    {
        if (leaving) return;
        if (IsSeen) Opened?.Invoke();
        else if (IsHeard) voice?.Toggle();
        else Save();
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (shelf is not { } now) return;
        if (change.PropertyName == nameof(Shelved.Arriving) && now is { Arriving: false, Failure: null }) Draw(now);
        if (change.PropertyName == nameof(Shelved.Told) && now.Told is { } told) Saved.Tell(told);
        Paint();
    }

    private async void Start(Shelved now)
    {
        if (now is { File.Kind: FileKind.Voice, Light: true, IsHere: false, Arriving: false, Failure: null, Broken: false }) Load(now);
        var preview = (now.File.Kind as FileKind.Image)?.Preview ?? (now.File.Kind as FileKind.Video)?.Preview;
        if (preview == null) return;
        if (Images.Kept(now.File.Id) is { } kept)
        {
            Photo.Source = kept;
            return;
        }
        if (now.IsHere) Draw(now);
        else if (now is { File.Kind: FileKind.Image, Light: true, Arriving: false, Failure: null, Broken: false }) Load(now);
        var blurred = await Images.Blurred(preview);
        if (shelf == now) Blur.Source = blurred;
    }

    private static async void Load(Shelved one) => await one.Load();

    private async void Draw(Shelved now)
    {
        if (now is not { File.Kind: FileKind.Image kind, Broken: false }) return;
        await drawing.WaitAsync();
        try
        {
            // Sortie de l'écran, ou déjà dessinée, pendant l'attente.
            if (shelf != now || Photo.Source != null || now.Open() is not { } contents) return;
            var drawn = await Images.Drawn(contents, kind, Side);
            if (drawn == null)
            {
                now.Broken = true;
                return;
            }
            Images.Keep(now.File.Id, drawn);
            if (shelf != now) return;
            Photo.Source = drawn;
            Paint();
        }
        finally
        {
            drawing.Release();
        }
    }

    private void Paint()
    {
        if (shelf is not { } now) return;
        var film = now.File.Kind is FileKind.Video;
        // Une photo légère arrive toute seule : rien à en dire.
        var going = leaving || (now.Arriving && (film || !now.Light || !(IsSeen || IsHeard)));
        var size = going ? Words.Percent(now.Done) : Words.Size(now.File.Size);

        Frame.Visibility = See.If(IsSeen);
        Opening.IsHitTestVisible = Opening.IsTabStop = !leaving;
        AutomationProperties.SetName(Opening, film ? Words.FilePlay : Words.FileOpen);
        var absent = !film && Photo.Source == null && !now.Light;
        Round.Visibility = See.If(film || absent);
        Told.Kind = film ? Signs.Play : Signs.Down;
        Pill.Visibility = See.If(film || absent || going);
        Weight.Text = Detail.Text = size;
        Stopping.Visibility = See.If(going);

        Heard.Visibility = See.If(IsHeard);
        Card.Visibility = See.Not(IsSeen || IsHeard);
        Card.IsHitTestVisible = Card.IsTabStop = !leaving;
        var name = Names.Shown(now.File.Name);
        Named.Text = name;
        AutomationProperties.SetName(Card, Words.SaveNamed(name, size));
        Halting.Visibility = See.If(going && !IsSeen);

        var failure = (IsSeen || IsHeard) && !leaving ? now.Failure : null;
        var broken = !now.Broken || film ? null : now.File.Kind is FileKind.Voice ? Words.BrokenVoice : Words.BrokenImage;
        var trouble = failure != null ? Words.NotReceived(failure) : broken;
        (Trouble.Text, Trouble.Visibility) = (trouble ?? "", See.Any(trouble));
        Again.Visibility = See.If(failure != null);
        // Une seule fois la même phrase.
        var told = now.Told == trouble ? null : now.Told;
        (Saved.Text, Saved.Visibility) = (told ?? "", See.Any(told));
    }

    private void Stop()
    {
        if (leaving) Withdrawn?.Invoke();
        else shelf?.Stop();
    }

    private void Retry()
    {
        if (shelf != null) Load(shelf);
    }

    private void Save()
    {
        if (shelf != null) Downloads.Save(shelf);
    }
}
