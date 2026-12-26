using System.Runtime.InteropServices;

namespace Messagerie;

/// <summary>Joue la sonnerie en boucle.</summary>
internal static partial class Ringer
{
    private const uint Async = 0x1;
    private const uint NoDefault = 0x2;
    private const uint Memory = 0x4;
    private const uint Loop = 0x8;
    private static Tune? playing;

    /// <summary>Windows la lit pendant qu'elle joue : elle ne doit ni bouger, ni disparaître.</summary>
    private static byte[]? sound;

    /// <param name="tune">`null` : se tait.</param>
    public static void Play(Tune? tune)
    {
        if (tune == playing) return;
        playing = tune;
        PlaySound(0, 0, 0);
        sound = null;
        if (tune == null) return;
        var wav = tune.Wav();
        sound = GC.AllocateUninitializedArray<byte>(wav.Length, pinned: true);
        wav.CopyTo(sound, 0);
        // Sans haut-parleur, elle ne joue pas, et c'est tout.
        PlaySound(Marshal.UnsafeAddrOfPinnedArrayElement(sound, 0), 0, Async | NoDefault | Memory | Loop);
    }

    [LibraryImport("winmm.dll", EntryPoint = "PlaySoundW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool PlaySound(nint sound, nint module, uint how);
}
