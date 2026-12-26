using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;
using Microsoft.Windows.System.Power;
using Windows.Networking.Connectivity;

namespace Messagerie;

public sealed partial class App : Application
{
    public static Session Session { get; private set; } = null!;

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
        Window = new();
        Window.Activate();
        _ = CallMedia.Tidy();
        // Même réduite : ce qui attend doit partir, et ce qui arrive arriver.
        Session.SetActive(true);
        Session.Open();
        AppInstance.GetCurrent().Activated += (_, _) => screen.TryEnqueue(Window.ComeForward);
        // Le PC a pu changer de pays : les heures suivent.
        minute = screen.CreateTimer();
        minute.Interval = TimeSpan.FromMinutes(1);
        minute.Tick += (_, _) => TimeZoneInfo.ClearCachedData();
        minute.Start();
        // Le PC change de réseau, ou se réveille : la connexion d'avant ne vaut plus rien.
        NetworkInformation.NetworkStatusChanged += _ => screen.TryEnqueue(Session.NetworkChanged);
        PowerManager.SystemSuspendStatusChanged += (_, _) =>
        {
            if (PowerManager.SystemSuspendStatus != SystemSuspendStatus.Entering) screen.TryEnqueue(Session.NetworkChanged);
        };
    }

    /// <summary>Une couleur ou un style du thème.</summary>
    internal static T Of<T>(string key) => (T)Current.Resources[key];
}
