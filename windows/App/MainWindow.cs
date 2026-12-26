using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Windows.UI;
using Windows.UI.ViewManagement;
using WinRT.Interop;

namespace Messagerie;

public sealed partial class MainWindow : Window
{
    private const int StartWidth = 1000;
    private const int StartHeight = 740;
    private const int LeastWidth = 380;
    private const int LeastHeight = 420;
    private readonly nint handle;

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
        Paint(AppWindow.TitleBar);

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

    private async void Leave(AppWindow window, AppWindowClosingEventArgs closing)
    {
        closing.Cancel = true;
        if (leaving) return;
        leaving = true;
        window.Hide();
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

    private static void Paint(AppWindowTitleBar bar)
    {
        // Avec un contraste élevé, Windows choisit.
        if (new AccessibilitySettings().HighContrast) return;
        bar.ButtonBackgroundColor = bar.ButtonInactiveBackgroundColor = Colors.Transparent;
        bar.ButtonForegroundColor = bar.ButtonHoverForegroundColor = bar.ButtonPressedForegroundColor = Colors.White;
        bar.ButtonInactiveForegroundColor = Color.FromArgb(0xC0, 0xFF, 0xFF, 0xFF);
        bar.ButtonHoverBackgroundColor = Color.FromArgb(0x33, 0xFF, 0xFF, 0xFF);
        bar.ButtonPressedBackgroundColor = Color.FromArgb(0x55, 0xFF, 0xFF, 0xFF);
    }
}
