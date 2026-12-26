using Messagerie.Native;
using Microsoft.UI.Dispatching;
using Windows.Media.MediaProperties;
using Windows.Media.Transcoding;
using Windows.Storage.Streams;

namespace Messagerie;

/// <summary>Un message vocal pendant qu'on le dit.</summary>
internal sealed partial class Recorder : Observable
{
    /// <summary>Le plus faible que Windows sache écrire.</summary>
    private const uint BitRate = 96_000;
    private readonly DispatcherQueue screen = DispatcherQueue.GetForCurrentThread();
    private readonly DispatcherQueueTimer beat;
    private readonly Tape tape = new();

    /// <summary>Le micro écoute, ou le code de l'erreur.</summary>
    private readonly TaskCompletionSource<string?> opened = new(TaskCreationOptions.RunContinuationsAsynchronously);
    private volatile bool stopped;
    private static Recorder? last;

    private Recorder()
    {
        beat = screen.CreateTimer();
        beat.Interval = TimeSpan.FromMilliseconds(100);
        beat.Tick += (_, _) => Seconds = tape.Seconds;
        new Thread(Listen) { IsBackground = true, Name = "micro" }.Start();
    }

    /// <summary>La durée enregistrée. Change à chaque fois qu'il y a du nouveau.</summary>
    public double Seconds { get; private set => Set(ref field, value); }

    public IReadOnlyList<byte> Latest => tape.Latest;

    /// <summary>Arrêté tout seul : il reste à l'envoyer ou à le jeter.</summary>
    public bool Full { get; private set => Set(ref field, value); }

    /// <summary>Ouvre le micro, ou dit pourquoi il ne s'ouvre pas.</summary>
    public static async Task<(Recorder? Made, string? Error)> Start()
    {
        var made = last = new Recorder();
        if (await made.opened.Task is { } error) return (null, error);
        // Perdu à peine ouvert.
        if (made.stopped) return (made, null);
        // On n'enregistre pas ce qu'on écoute.
        Sound.Hush();
        Sound.Started += made.Stop;
        made.beat.Start();
        return (made, null);
    }

    /// <summary>Plus aucun micro ouvert.</summary>
    public static void Hush() => last?.Stop();

    /// <summary>Le fil du micro.</summary>
    private void Listen()
    {
        try
        {
            using var microphone = new Microphone(Tape.Rate);
            opened.SetResult(null);
            while (!stopped && microphone.Read(tape)) Thread.Sleep(20);
        }
        // Un pilote peut échouer de mille façons, et l'app ne doit pas s'arrêter pour autant.
        catch (Exception error)
        {
            opened.TrySetResult(error.HResult switch
            {
                Microphone.Refused => "microphone_refused",
                Microphone.Missing or Microphone.Lost => "microphone_missing",
                _ => "microphone_busy",
            });
        }
        screen.TryEnqueue(Stop);
    }

    /// <summary>Ce qui a été dit reste.</summary>
    private void Stop()
    {
        if (stopped) return;
        Close();
        Seconds = tape.Seconds;
        Full = true;
    }

    /// <summary>Rend le micro. `Keep` peut suivre, ou rien : tout est alors oublié.</summary>
    public void Close()
    {
        stopped = true;
        Sound.Started -= Stop;
        beat.Stop();
    }

    /// <summary>Allège ce qui a été dit, et le confie au moteur.</summary>
    public Task<Ready> Keep(Engine engine) => Task.Run(async () =>
    {
        using var raw = tape.Wav().AsRandomAccessStream();
        using var light = new InMemoryRandomAccessStream();
        try
        {
            var profile = MediaEncodingProfile.CreateM4a(AudioEncodingQuality.Medium);
            profile.Audio = AudioEncodingProperties.CreateAac(Tape.Rate, 1, BitRate);
            var ready = await new MediaTranscoder().PrepareStreamTranscodeAsync(raw, light, profile);
            if (!ready.CanTranscode) throw new Failure.Refused("voice_unwritable");
            await ready.TranscodeAsync();
        }
        // Certains Windows n'ont rien pour le son ni la vidéo.
        catch (Exception error) when (error is not Failure)
        {
            throw new Failure.Refused("voice_unwritable");
        }
        var seconds = (uint)Math.Max(1, Math.Round(tape.Seconds));
        light.Seek(0);
        return new Ready(await Chosen.Keep(engine, "vocal.m4a", new FileKind.Voice(seconds, tape.Bars), light.AsStreamForRead()));
    });
}
