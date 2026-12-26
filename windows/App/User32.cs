using System.Runtime.InteropServices;

namespace Messagerie;

/// <summary>Ce que seul l'ancien Windows sait faire.</summary>
internal static partial class User32
{
    /// <summary>Dans une capture ou un partage d'écran, la fenêtre n'y est pas (depuis Windows 10 2004).</summary>
    public const uint Excluded = 0x11;

    /// <summary>La même chose avant : elle y est toute noire.</summary>
    public const uint Monitor = 0x01;

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetWindowDisplayAffinity(nint window, uint affinity);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetForegroundWindow(nint window);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool AllowSetForegroundWindow(uint process);

    [LibraryImport("user32.dll")]
    public static partial int EnableWindow(nint window, int on);

    [LibraryImport("user32.dll")]
    public static partial uint GetDpiForWindow(nint window);

    /// <summary>Le bouton de l'app clignote dans la barre des tâches, jusqu'à ce qu'on y vienne.</summary>
    public static void Flash(nint window, bool on)
    {
        // Tout, tant que la fenêtre n'est pas devant.
        var how = new Flashing { Size = (uint)Marshal.SizeOf<Flashing>(), Window = window, How = on ? 0xFu : 0, Times = on ? uint.MaxValue : 0 };
        FlashWindowEx(ref how);
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Flashing
    {
        public uint Size;
        public nint Window;
        public uint How;
        public uint Times;
        public uint Every;
    }

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool FlashWindowEx(ref Flashing how);

    /// <param name="process">-1 : l'app elle-même. S'arrête là, sans rien faire de plus.</param>
    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool TerminateProcess(nint process, uint code);

    /// <summary>Ni l'écran ni le PC ne s'éteignent. À dire toujours du même fil.</summary>
    public static void StayAwake(bool on) => SetThreadExecutionState(on ? 0x8000_0003 : 0x8000_0000);

    [LibraryImport("kernel32.dll")]
    private static partial uint SetThreadExecutionState(uint state);
}
