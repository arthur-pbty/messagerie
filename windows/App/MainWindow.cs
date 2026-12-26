using Microsoft.UI;
using Microsoft.UI.System;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Windows.UI;
using WinRT.Interop;

namespace Messagerie;

public sealed partial class MainWindow : Window
{
    private const int StartWidth = 1000;
    private const int StartHeight = 740;
    private const int LeastWidth = 380;
    private const int LeastHeight = 420;
    private readonly nint handle;

    /// <summary>Gardé : sans lui, Windows ne prévient plus.</summary>
    private readonly ThemeSettings contrast;

    /// <summary>Fermée par la personne, elle finit ce qu'elle faisait, cachée.</summary>
    private bool leaving;

    /// <summary>La personne regarde l'app : ce qui arrive est lu.</summary>
    public bool Watched { get; private set; }

    public event Action? WatchedChanged;

    public MainWindow()
    {
        handle = WindowNative.GetWindowHandle(this);
        Title = Words.AppName;
        var shell = new Shell();
        Content = shell;
        // L'enveloppe monte jusqu'en haut, sous les boutons de la fenêtre. On la déplace par elle.
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(shell.Handle);
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "icon.ico"));
        contrast = ThemeSettings.CreateForWindowId(AppWindow.Id);
        contrast.Changed += (_, _) => DispatcherQueue.TryEnqueue(Paint);
        Paint();

        var scale = User32.GetDpiForWindow(handle) / 96.0;
        var room = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        var (width, height) = (Math.Min((int)(StartWidth * scale), room.Width), Math.Min((int)(StartHeight * scale), room.Height));
        AppWindow.MoveAndResize(new(room.X + (room.Width - width) / 2, room.Y + (room.Height - height) / 2, width, height));
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.PreferredMinimumWidth = (int)(LeastWidth * scale);
            presenter.PreferredMinimumHeight = (int)(LeastHeight * scale);
        }

        Activated += (_, change) => Watch(change.WindowActivationState != WindowActivationState.Deactivated);
        AppWindow.Closing += Leave;
        Closed += (_, _) => App.Session.Close();
    }

    /// <summary>La fenêtre est fermée, l'app finit un envoi.</summary>
    public bool Leaving => leaving;

    private async void Leave(AppWindow window, AppWindowClosingEventArgs closing)
    {
        closing.Cancel = true;
        if (leaving) return;
        leaving = true;
        window.Hide();
        // Elle finit ce qu'elle faisait, sans plus rien écouter ni jouer.
        Recorder.Hush();
        Sound.Hush();
        App.Session.Calls.Hush();
        await App.Session.Finish();
        // Relancée entre-temps, elle reste.
        if (leaving) Close();
    }

    private void Watch(bool watched)
    {
        if (Watched == watched) return;
        Watched = watched;
        WatchedChanged?.Invoke();
    }

    /// <summary>Quelqu'un appelle : attire l'œil, sans prendre la place de ce qu'on fait.</summary>
    public void Beckon(bool on)
    {
        if (!on || !Watched) User32.Flash(handle, on);
    }

    /// <summary>L'app est relancée alors qu'elle est ouverte.</summary>
    public void ComeForward()
    {
        leaving = false;
        AppWindow.Show();
        if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } presenter) presenter.Restore();
        Activate();
        User32.SetForegroundWindow(handle);
    }

    /// <summary>Un écran montre un mot de passe ou un code : ni capture, ni partage d'écran.</summary>
    public void Cover(bool covered)
    {
        if (!covered) User32.SetWindowDisplayAffinity(handle, 0);
        else if (!User32.SetWindowDisplayAffinity(handle, User32.Excluded)) User32.SetWindowDisplayAffinity(handle, User32.Monitor);
    }

    /// <summary>Les boutons de la fenêtre, sur l'enveloppe. Avec un contraste élevé, Windows choisit.</summary>
    private void Paint()
    {
        var bar = AppWindow.TitleBar;
        var ours = !contrast.HighContrast;
        Color? Shade(byte alpha) => ours ? Color.FromArgb(alpha, 0xFF, 0xFF, 0xFF) : null;
        bar.ButtonBackgroundColor = bar.ButtonInactiveBackgroundColor = ours ? Colors.Transparent : null;
        bar.ButtonForegroundColor = bar.ButtonHoverForegroundColor = bar.ButtonPressedForegroundColor = Shade(0xFF);
        bar.ButtonInactiveForegroundColor = Shade(0xC0);
        bar.ButtonHoverBackgroundColor = Shade(0x33);
        bar.ButtonPressedBackgroundColor = Shade(0x55);
    }
}
