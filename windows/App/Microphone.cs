using System.Runtime.InteropServices;

namespace Messagerie;

/// <summary>
/// Le micro choisi dans Windows, sans intermédiaire : il marche même sans haut-parleur, et on
/// sait tout de suite s'il est débranché. Tout se passe sur un seul fil, qui n'est pas l'écran.
/// </summary>
internal sealed unsafe partial class Microphone : IDisposable
{
    public const int Refused = unchecked((int)0x80070005);

    /// <summary>Aucun micro.</summary>
    public const int Missing = unchecked((int)0x80070490);

    /// <summary>Débranché.</summary>
    public const int Lost = unchecked((int)0x88890004);

    /// <summary>Windows convertit ce que donne le micro.</summary>
    private const uint Converted = 0x80000000 | 0x08000000;

    /// <summary>Ce que Windows garde si on tarde à lire, en dixièmes de microseconde.</summary>
    private const long Room = 5_000_000;
    private const uint Silent = 2;
    private readonly IAudioClient client;
    private readonly IAudioCaptureClient capture;

    /// <summary>L'ouvre, et commence. Lance une erreur dont le `HResult` dit pourquoi il refuse.</summary>
    /// <param name="rate">Mesures par seconde, sur une seule voie.</param>
    public Microphone(int rate)
    {
        var all = (IMMDeviceEnumerator)new MMDeviceEnumerator();
        // Celui des conversations : un casque, s'il y en a un.
        Marshal.ThrowExceptionForHR(all.GetDefaultAudioEndpoint(flow: 1, role: 2, out var device));
        var kind = typeof(IAudioClient).GUID;
        Marshal.ThrowExceptionForHR(device.Activate(ref kind, 23, 0, out var made));
        client = (IAudioClient)made;
        // Des nombres à virgule, de -1 à 1.
        var format = new Format { Tag = 3, Channels = 1, Rate = (uint)rate, Bytes = (uint)rate * 4, Block = 4, Bits = 32 };
        Marshal.ThrowExceptionForHR(client.Initialize(0, Converted, Room, 0, ref format, 0));
        kind = typeof(IAudioCaptureClient).GUID;
        Marshal.ThrowExceptionForHR(client.GetService(ref kind, out var service));
        capture = (IAudioCaptureClient)service;
        Marshal.ThrowExceptionForHR(client.Start());
    }

    /// <summary>Donne tout ce qui a été entendu depuis la dernière fois. `false` : la suite n'intéresse plus.</summary>
    public bool Read(Tape tape)
    {
        while (true)
        {
            var result = capture.GetBuffer(out var first, out var count, out var about, out _, out _);
            Marshal.ThrowExceptionForHR(result);
            // Rien de neuf.
            if (result != 0) return true;
            var more = tape.Hear((about & Silent) != 0 ? new float[count] : new ReadOnlySpan<float>(first, (int)count));
            Marshal.ThrowExceptionForHR(capture.ReleaseBuffer(count));
            if (!more) return false;
        }
    }

    /// <summary>Le voyant du micro s'éteint tout de suite.</summary>
    public void Dispose()
    {
        client.Stop();
        Marshal.FinalReleaseComObject(capture);
        Marshal.FinalReleaseComObject(client);
    }

    [StructLayout(LayoutKind.Sequential, Pack = 2)]
    private struct Format
    {
        public ushort Tag, Channels;
        public uint Rate, Bytes;
        public ushort Block, Bits, Extra;
    }

    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    private class MMDeviceEnumerator;

    // Les fonctions dont on ne se sert pas gardent la place des autres.
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDeviceEnumerator
    {
        void Unused();

        [PreserveSig]
        int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice device);
    }

    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDevice
    {
        [PreserveSig]
        int Activate(ref Guid kind, int context, nint settings, [MarshalAs(UnmanagedType.IUnknown)] out object made);
    }

    [ComImport, Guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioClient
    {
        [PreserveSig]
        int Initialize(int mode, uint flags, long room, long period, ref Format format, nint session);

        void Unused1();

        void Unused2();

        void Unused3();

        void Unused4();

        void Unused5();

        void Unused6();

        [PreserveSig]
        int Start();

        [PreserveSig]
        int Stop();

        void Unused7();

        void Unused8();

        [PreserveSig]
        int GetService(ref Guid kind, [MarshalAs(UnmanagedType.IUnknown)] out object service);
    }

    [ComImport, Guid("C8ADBD64-E71E-48A0-A4DE-185C395CD317"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioCaptureClient
    {
        [PreserveSig]
        int GetBuffer(out float* first, out uint count, out uint about, out ulong position, out ulong time);

        [PreserveSig]
        int ReleaseBuffer(uint count);
    }
}
