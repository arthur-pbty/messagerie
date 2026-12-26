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
    public static partial uint GetDpiForWindow(nint window);
}
