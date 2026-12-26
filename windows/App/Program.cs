using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;

namespace Messagerie;

internal static class Program
{
    /// <summary>Lancée par l'ouverture de Windows : sans fenêtre, à côté de l'heure.</summary>
    public const string Hidden = "--discret";

    public static bool IsHidden { get; } = Environment.GetCommandLineArgs().Contains(Hidden);

    [STAThread]
    private static void Main()
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        // Une seule app ouverte par dossier de données : deux se marcheraient dessus.
        var first = AppInstance.FindOrRegisterForKey(Place.Data.ToUpperInvariant());
        if (!first.IsCurrent)
        {
            // Déjà ouverte : elle n'a pas à se montrer.
            if (IsHidden) return;
            // Sans cette permission, elle clignoterait dans la barre des tâches au lieu de venir.
            User32.AllowSetForegroundWindow(first.ProcessId);
            var given = AppInstance.GetCurrent().GetActivatedEventArgs();
            Task.Run(() => first.RedirectActivationToAsync(given).AsTask()).Wait();
            return;
        }
        Application.Start(_ =>
        {
            SynchronizationContext.SetSynchronizationContext(
                new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
            new App();
        });
    }
}
