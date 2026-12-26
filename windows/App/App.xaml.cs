using System.Diagnostics;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.System.Power;
using ILaunchActivatedEventArgs = Windows.ApplicationModel.Activation.ILaunchActivatedEventArgs;
using Windows.Networking.Connectivity;

namespace Messagerie;

public sealed partial class App : Application
{
    public static Session Session { get; private set; } = null!;

    public static Alerts Alerts { get; private set; } = null!;

    public static Updates Updates { get; private set; } = null!;

    public static MainWindow Window { get; private set; } = null!;

    private DispatcherQueueTimer? minute;

    public App()
    {
        InitializeComponent();
        // Theme.xaml suit déjà les couleurs du contraste élevé : rien à ajouter derrière les textes.
        HighContrastAdjustment = ApplicationHighContrastAdjustment.None;
#if DEBUG
        // Le journal de Windows ne dit pas pourquoi l'app s'est arrêtée : les essais lisent ce fichier.
        UnhandledException += (_, broken) => File.WriteAllText(Path.Combine(Place.Data, "arret.txt"), $"{broken.Message}\n{broken.Exception}");
#endif
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var screen = DispatcherQueue.GetForCurrentThread();
        Session = new(Place.Data, Place.Server, Environment.MachineName, new(Place.Data), work => screen.TryEnqueue(() => work()));
        // Avant de demander pourquoi l'app s'ouvre : Windows le veut dans cet ordre.
        var desktop = new Desktop(what => screen.TryEnqueue(() => Touched(what)));
        Alerts = new(Place.Data, Session, desktop);
        Updates = new(Session, Place.Version, Place.Key, Path.Combine(Place.Data, "mise-a-jour"), Install);
        Session.PropertyChanged += (_, change) =>
        {
            if (change.PropertyName == nameof(Session.Stage)) Look();
        };
        Window = new(desktop);
        if (AppInstance.GetCurrent().GetActivatedEventArgs() is { Kind: ExtendedActivationKind.AppNotification, Data: AppNotificationActivatedEventArgs one })
        {
            Touched(one.Arguments);
        }
        else if (!Program.IsHidden) Window.ComeForward();
        _ = CallMedia.Tidy();
        // Même réduite : ce qui attend doit partir, et ce qui arrive arriver.
        Session.SetActive(true);
        Session.Open();
        AppInstance.GetCurrent().Activated += (_, given) =>
        {
            var leaves = given.Data is ILaunchActivatedEventArgs { Arguments: var said } && said.Contains(Program.Leaving, StringComparison.Ordinal);
            screen.TryEnqueue(leaves ? Leave : Window.ComeForward);
        };
        // Le PC a pu changer de pays : les heures suivent.
        minute = screen.CreateTimer();
        minute.Interval = TimeSpan.FromMinutes(1);
        minute.Tick += (_, _) =>
        {
            TimeZoneInfo.ClearCachedData();
            Tray.Insist();
            Look();
        };
        minute.Start();
        // Le PC change de réseau, ou se réveille : la connexion d'avant ne vaut plus rien.
        NetworkInformation.NetworkStatusChanged += _ => screen.TryEnqueue(Session.NetworkChanged);
        PowerManager.SystemSuspendStatusChanged += (_, _) =>
        {
            if (PowerManager.SystemSuspendStatus != SystemSuspendStatus.Entering) screen.TryEnqueue(Session.NetworkChanged);
        };
    }

    private static async void Look() => await Updates.Look();

    /// <summary>L'installateur a besoin de la place. On ne coupe pas une conversation pour lui : il dira d'attendre.</summary>
    private static void Leave()
    {
        if (!Session.Calls.Active) Window.Quit();
    }

    /// <summary>Lance la nouvelle version, qui remplace celle-ci puis la rouvre.</summary>
    private static async Task Install(string file)
    {
        using var installer = Process.Start(new ProcessStartInfo(file, "--maj") { UseShellExecute = false })!;
        User32.AllowSetForegroundWindow((uint)installer.Id);
        await installer.WaitForExitAsync();
    }

    /// <summary>Une notification de l'app, ou un de ses boutons.</summary>
    private static void Touched(IDictionary<string, string> what)
    {
        if (Alerts.Clicked(what)) Window.ComeForward();
    }

    /// <summary>Une couleur ou un style du thème.</summary>
    internal static T Of<T>(string key) => (T)Current.Resources[key];
}
