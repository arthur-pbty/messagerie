using Messagerie.Native;

namespace Messagerie;

/// <summary>Le message vocal qu'on écoute. Il continue quand il sort de l'écran.</summary>
internal static class Listening
{
    private static readonly double[] speeds = [1, 1.5, 2];
    private static Shelved? asked;

    /// <summary>D'où partir, en secondes. Peut encore changer tant qu'il arrive.</summary>
    private static double start;
    private static Sound? sound;

    public static event Action? Changed;

    /// <summary>La même pour tous les messages vocaux.</summary>
    public static double Speed { get; private set; } = speeds[0];

    /// <summary>Le message demandé dans cette discussion.</summary>
    public static string? In(string conversation) => asked?.Conversation == conversation ? asked.Message : null;

    /// <summary>`null` : ce n'est pas celui-là.</summary>
    public static Sound? Of(Shelved shelf) => asked == shelf ? sound : null;

    public static async void Play(Shelved shelf, double from = 0)
    {
        if (asked != shelf || sound != null) Stop();
        (asked, start) = (shelf, from);
        // Entre-temps, la personne a pu en demander un autre, ou partir.
        if (!await shelf.Load() || asked != shelf || sound != null || shelf.Open() is not { } contents) return;
        Sound made;
        try
        {
            made = sound = new(contents) { Speed = Speed };
        }
        // Certains Windows n'ont rien pour le son ni la vidéo.
        catch (Exception)
        {
            contents.Dispose();
            shelf.Broken = true;
            Stop();
            return;
        }
        made.PropertyChanged += (_, change) =>
        {
            if (change.PropertyName == nameof(Sound.Broken) && sound == made)
            {
                shelf.Broken = true;
                Stop();
            }
            else Changed?.Invoke();
        };
        if (start > 0) made.Seek(start);
        made.Play();
        Changed?.Invoke();
    }

    /// <summary>La vitesse suivante.</summary>
    public static void Hurry()
    {
        Speed = speeds[(Array.IndexOf(speeds, Speed) + 1) % speeds.Length];
        if (sound != null) sound.Speed = Speed;
        Changed?.Invoke();
    }

    /// <param name="conversation">Seulement s'il en vient.</param>
    public static void Stop(string? conversation = null)
    {
        if (asked == null || (conversation != null && asked.Conversation != conversation)) return;
        asked = null;
        sound?.Dispose();
        sound = null;
        Changed?.Invoke();
    }
}
