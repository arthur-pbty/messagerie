using Messagerie.Native;
using Microsoft.UI.Dispatching;
using Windows.Media.Core;
using Windows.Media.Playback;

namespace Messagerie;

/// <summary>Un son ou une vidéo, déchiffré à mesure qu'on l'écoute. Un seul joue à la fois.</summary>
internal sealed partial class Sound : Observable, IDisposable
{
    private static Sound? heard;
    private readonly DispatcherQueue screen = DispatcherQueue.GetForCurrentThread();
    private readonly DispatcherQueueTimer beat;
    private readonly SealedStream stream;
    private readonly MediaSource source;
    private bool opened;
    private bool ended;
    private bool gone;

    /// <param name="contents">Refermé avec ce son.</param>
    public Sound(Contents contents)
    {
        stream = new(contents);
        source = MediaSource.CreateFromStream(stream.AsRandomAccessStream(), "");
        beat = screen.CreateTimer();
        beat.Interval = TimeSpan.FromMilliseconds(100);
        beat.Tick += (_, _) =>
        {
            if (opened) At = Player.PlaybackSession.Position.TotalSeconds;
        };
        // Windows ne doit ni le montrer ni le commander hors de l'app.
        Player.CommandManager.IsEnabled = false;
        Player.MediaOpened += (player, _) => Later(() =>
        {
            opened = true;
            Length = player.PlaybackSession.NaturalDuration.TotalSeconds;
            // Demandé avant qu'il soit prêt.
            if (At > 0) Seek(At);
            player.PlaybackSession.PlaybackRate = Speed;
        });
        Player.MediaFailed += (_, _) => Later(() =>
        {
            Rest();
            Broken = true;
        });
        Player.MediaEnded += (_, _) => Later(() =>
        {
            Rest();
            ended = true;
            At = Length;
        });
        Player.Source = source;
    }

    public MediaPlayer Player { get; } = new() { AutoPlay = false };

    public bool Playing { get; private set => Set(ref field, value); }

    /// <summary>Windows ne sait pas le lire.</summary>
    public bool Broken { get; private set => Set(ref field, value); }

    /// <summary>En secondes, comme `At`.</summary>
    public double Length { get; private set => Set(ref field, value); }

    public double At { get; private set => Set(ref field, value); }

    public double Speed
    {
        get;
        set
        {
            field = value;
            if (opened && !gone) Player.PlaybackSession.PlaybackRate = value;
        }
    } = 1;

    /// <summary>Un son commence, n'importe lequel.</summary>
    public static event Action? Started;

    /// <summary>Plus aucun son.</summary>
    public static void Hush() => heard?.Pause();

    /// <summary>Windows prévient sur un autre fil, et parfois trop tard.</summary>
    private void Later(Action act) => screen.TryEnqueue(() =>
    {
        if (!gone) act();
    });

    public void Play()
    {
        // L'ami l'entendrait.
        if (gone || Broken || App.Session.Calls.Busy) return;
        if (heard != this) heard?.Pause();
        heard = this;
        // Fini, il recommence.
        if (ended) Seek(0);
        Started?.Invoke();
        Player.Play();
        Playing = true;
        beat.Start();
    }

    public void Pause()
    {
        if (gone || !Playing) return;
        Player.Pause();
        Rest();
    }

    private void Rest()
    {
        beat.Stop();
        Playing = false;
    }

    public void Seek(double at)
    {
        if (gone) return;
        ended = false;
        if (opened) Player.PlaybackSession.Position = TimeSpan.FromSeconds(at);
        At = at;
    }

    public void Dispose()
    {
        if (gone) return;
        Pause();
        gone = true;
        if (heard == this) heard = null;
        Player.Source = null;
        Player.Dispose();
        source.Dispose();
        stream.Dispose();
    }
}
