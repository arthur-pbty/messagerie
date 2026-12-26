using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;

namespace Messagerie;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        // Une seule app ouverte par dossier de données : deux se marcheraient dessus.
        var first = AppInstance.FindOrRegisterForKey(Place.Data.ToUpperInvariant());
        if (!first.IsCurrent)
        {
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
