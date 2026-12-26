using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;

namespace Messagerie;

internal static class Program
{
    /// <summary>Lancée par l'ouverture de Windows : sans fenêtre, à côté de l'heure.</summary>
    public const string Hidden = "--discret";

    /// <summary>Lancée par l'installateur : ferme celle qui est ouverte.</summary>
    public const string Leaving = "--quitter";

    /// <summary>L'app se désinstalle.</summary>
    private const string Gone = "--oublier";

    public static bool IsHidden { get; } = Has(Hidden);

    private static bool Has(string word) => Environment.GetCommandLineArgs().Contains(word);

    [STAThread]
    private static void Main()
    {
        // Windows retient le dossier courant d'un programme : le sien, l'app ne se remplacerait pas.
        Environment.CurrentDirectory = Environment.SystemDirectory;
        WinRT.ComWrappersSupport.InitializeComWrappers();
        if (Has(Gone))
        {
            Desktop.Forget();
            return;
        }
        var leaves = Has(Leaving);
        // Une seule app ouverte par dossier de données : deux se marcheraient dessus.
        var first = AppInstance.FindOrRegisterForKey(Place.Data.ToUpperInvariant());
        if (!first.IsCurrent)
        {
            // Déjà ouverte : elle n'a pas à se montrer.
            if (IsHidden) return;
            // Sans cette permission, elle clignoterait dans la barre des tâches au lieu de venir.
            if (!leaves) User32.AllowSetForegroundWindow(first.ProcessId);
            var given = AppInstance.GetCurrent().GetActivatedEventArgs();
            Task.Run(() => first.RedirectActivationToAsync(given).AsTask()).Wait();
            return;
        }
        if (leaves) return;
        Application.Start(_ =>
        {
            SynchronizationContext.SetSynchronizationContext(
                new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
            new App();
        });
    }
}
