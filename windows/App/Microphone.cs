using System.Runtime.InteropServices;
using System.Runtime.InteropServices.Marshalling;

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
    private const string Devices = "A95664D2-9614-4F35-A746-DE8DB63617E6";
    private const string Client = "1CB9AD4C-DBFA-4C32-B178-C2F568A703B2";
    private const string Capture = "C8ADBD64-E71E-48A0-A4DE-185C395CD317";
    private readonly IAudioClient client;
    private readonly IAudioCaptureClient capture;

    /// <summary>L'ouvre, et commence. Lance une erreur dont le `HResult` dit pourquoi il refuse.</summary>
    /// <param name="rate">Mesures par seconde, sur une seule voie.</param>
    public Microphone(int rate)
    {
        Marshal.ThrowExceptionForHR(CoCreateInstance(new("BCDE0395-E52F-467C-8E3D-C4579291692E"), 0, 23, new(Devices), out var all));
        // Celui des conversations : un casque, s'il y en a un.
        Marshal.ThrowExceptionForHR(all.GetDefaultAudioEndpoint(flow: 1, role: 2, out var device));
        Marshal.ThrowExceptionForHR(device.Activate(new(Client), 23, 0, out client));
        // Des nombres à virgule, de -1 à 1.
        var format = new Format { Tag = 3, Channels = 1, Rate = (uint)rate, Bytes = (uint)rate * 4, Block = 4, Bits = 32 };
        Marshal.ThrowExceptionForHR(client.Initialize(0, Converted, Room, 0, format, 0));
        Marshal.ThrowExceptionForHR(client.GetService(new(Capture), out capture));
        Marshal.ThrowExceptionForHR(client.Start());
    }

    /// <summary>Donne tout ce qui a été entendu depuis la dernière fois. `false` : la suite n'intéresse plus.</summary>
    public bool Read(Tape tape)
    {
        while (true)
        {
            float* first;
            var result = capture.GetBuffer(&first, out var count, out var about, out _, out _);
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
        ((ComObject)(object)capture).FinalRelease();
        ((ComObject)(object)client).FinalRelease();
    }

    [StructLayout(LayoutKind.Sequential, Pack = 2)]
    internal struct Format
    {
        public ushort Tag, Channels;
        public uint Rate, Bytes;
        public ushort Block, Bits, Extra;
    }

    [LibraryImport("ole32.dll")]
    private static partial int CoCreateInstance(in Guid made, nint outer, int context, in Guid kind, out IMMDeviceEnumerator all);

    // Les fonctions dont on ne se sert pas gardent la place des autres.
    [GeneratedComInterface, Guid(Devices)]
    internal partial interface IMMDeviceEnumerator
    {
        void Unused();

        [PreserveSig]
        int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice device);
    }

    [GeneratedComInterface, Guid("D666063F-1587-4E43-81F1-B948E807363F")]
    internal partial interface IMMDevice
    {
        [PreserveSig]
        int Activate(in Guid kind, int context, nint settings, [MarshalUsing(typeof(UniqueComInterfaceMarshaller<IAudioClient>))] out IAudioClient made);
    }

    [GeneratedComInterface, Guid(Client)]
    internal partial interface IAudioClient
    {
        [PreserveSig]
        int Initialize(int mode, uint flags, long room, long period, in Format format, nint session);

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
        int GetService(in Guid kind, [MarshalUsing(typeof(UniqueComInterfaceMarshaller<IAudioCaptureClient>))] out IAudioCaptureClient service);
    }

    [GeneratedComInterface, Guid(Capture)]
    internal partial interface IAudioCaptureClient
    {
        [PreserveSig]
        int GetBuffer(float** first, out uint count, out uint about, out ulong position, out ulong time);

        [PreserveSig]
        int ReleaseBuffer(uint count);
    }
}
