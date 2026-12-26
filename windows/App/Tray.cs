using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Messagerie;

/// <summary>L'icône à côté de l'heure : un clic ouvre l'app, un clic droit propose de la quitter.</summary>
internal static unsafe partial class Tray
{
    private const uint Called = 0x8000 + 1;
    private const uint Selected = 0x400, KeySelected = 0x401, ContextMenu = 0x7B;
    private const uint Opening = 1, Quitting = 2;

    /// <summary>À elle : la barre des tâches n'écrit qu'à une fenêtre, et celle de l'app est à WinUI.</summary>
    private static nint window;

    /// <summary>La barre des tâches vient d'être refaite.</summary>
    private static uint remade;
    private static nint icon;
    private static bool added;
    private static Action? open;
    private static Action? quit;

    /// <summary>Elles se font après, hors de ce que Windows est en train de demander.</summary>
    public static void Set(Action open, Action quit) => (Tray.open, Tray.quit) = (open, quit);

    public static bool Shown
    {
        get;
        set
        {
            if (field == value) return;
            field = value;
            if (value) Add();
            else Tell(Command.Delete);
        }
    }

    private enum Command : uint
    {
        Add,
        Modify,
        Delete,
        Focus,
        Version,
    }

    private static void Add()
    {
        if (window == 0) Make();
        if (icon != 0) DestroyIcon(icon);
        var size = GetSystemMetricsForDpi(49, GetDpiForSystem());
        icon = LoadImage(0, Path.Combine(AppContext.BaseDirectory, "Assets", "icon.ico"), 1, size, size, 0x10);
        added = Tell(Command.Add);
        Tell(Command.Version);
    }

    /// <summary>À l'ouverture de Windows, la barre des tâches est parfois trop occupée pour la prendre.</summary>
    public static void Insist()
    {
        if (Shown && !added) Add();
    }

    private static void Make()
    {
        remade = RegisterWindowMessage("TaskbarCreated");
        fixed (char* name = "Messagerie.Tray")
        {
            var kind = new Kind { Size = (uint)sizeof(Kind), Heard = &Heard, Module = GetModuleHandle(0), Name = name };
            RegisterClassEx(kind);
            window = CreateWindowEx(0, name, name, 0, 0, 0, 0, 0, 0, 0, kind.Module, 0);
        }
    }

    private static bool Tell(Command what)
    {
        var data = new Icon
        {
            Size = (uint)sizeof(Icon),
            Window = window,
            Id = 1,
            // Le message, l'image et le nom, montré même par la version 4.
            Has = 0x1 | 0x2 | 0x4 | 0x80,
            Message = Called,
            Image = icon,
            Version = 4,
        };
        Words.AppName.CopyTo(new Span<char>(data.Name, 127));
        return ShellNotifyIcon(what, data);
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
    private static nint Heard(nint window, uint message, nint first, nint second)
    {
        if (message == remade && Shown) Add();
        if (message != Called) return DefWindowProc(window, message, first, second);
        switch ((uint)second & 0xFFFF)
        {
            case Selected or KeySelected:
                open?.Invoke();
                break;
            case ContextMenu:
                Choose((short)first, (short)(first >> 16));
                break;
        }
        return 0;
    }

    private static void Choose(int x, int y)
    {
        var menu = CreatePopupMenu();
        AppendMenu(menu, 0, Opening, Words.Open);
        AppendMenu(menu, 0, Quitting, Words.Quit);
        SetMenuDefaultItem(menu, Opening, 0);
        // Sans cela, un clic à côté ne le refermerait pas.
        User32.SetForegroundWindow(window);
        // Rend le choix au lieu de l'envoyer ; clic droit accepté aussi.
        var chosen = TrackPopupMenuEx(menu, 0x100 | 0x2, x, y, window, 0);
        DestroyMenu(menu);
        if (chosen == Opening) open?.Invoke();
        else if (chosen == Quitting) quit?.Invoke();
        else Tell(Command.Focus);
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Kind
    {
        public uint Size;
        public uint Style;
        public delegate* unmanaged[Stdcall]<nint, uint, nint, nint, nint> Heard;
        public int ClassExtra;
        public int WindowExtra;
        public nint Module;
        public nint Icon;
        public nint Cursor;
        public nint Background;
        public char* Menu;
        public char* Name;
        public nint SmallIcon;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Icon
    {
        public uint Size;
        public nint Window;
        public uint Id;
        public uint Has;
        public uint Message;
        public nint Image;
        public fixed char Name[128];
        public uint State;
        public uint StateMask;
        public fixed char Info[256];
        public uint Version;
        public fixed char InfoTitle[64];
        public uint InfoFlags;
        public Guid Guid;
        public nint Balloon;
    }

    [LibraryImport("shell32.dll", EntryPoint = "Shell_NotifyIconW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool ShellNotifyIcon(Command what, in Icon data);

    [LibraryImport("user32.dll", EntryPoint = "RegisterWindowMessageW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial uint RegisterWindowMessage(string name);

    [LibraryImport("user32.dll", EntryPoint = "RegisterClassExW")]
    private static partial ushort RegisterClassEx(in Kind kind);

    [LibraryImport("user32.dll", EntryPoint = "CreateWindowExW")]
    private static partial nint CreateWindowEx(
        uint more, char* kind, char* name, uint style, int x, int y, int width, int height, nint parent, nint menu, nint module, nint data);

    [LibraryImport("user32.dll", EntryPoint = "DefWindowProcW")]
    private static partial nint DefWindowProc(nint window, uint message, nint first, nint second);

    [LibraryImport("kernel32.dll", EntryPoint = "GetModuleHandleW")]
    private static partial nint GetModuleHandle(nint name);

    [LibraryImport("user32.dll", EntryPoint = "LoadImageW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial nint LoadImage(nint module, string path, uint kind, int width, int height, uint how);

    [LibraryImport("user32.dll")]
    private static partial int DestroyIcon(nint icon);

    [LibraryImport("user32.dll")]
    private static partial int GetSystemMetricsForDpi(int which, uint dpi);

    [LibraryImport("user32.dll")]
    private static partial uint GetDpiForSystem();

    [LibraryImport("user32.dll")]
    private static partial nint CreatePopupMenu();

    [LibraryImport("user32.dll", EntryPoint = "AppendMenuW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial int AppendMenu(nint menu, uint how, nuint id, string text);

    [LibraryImport("user32.dll")]
    private static partial int SetMenuDefaultItem(nint menu, uint id, uint byPosition);

    [LibraryImport("user32.dll")]
    private static partial uint TrackPopupMenuEx(nint menu, uint how, int x, int y, nint window, nint except);

    [LibraryImport("user32.dll")]
    private static partial int DestroyMenu(nint menu);
}
