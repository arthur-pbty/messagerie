using Microsoft.Win32;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;

namespace Messagerie;

/// <summary>
/// Les notifications de Windows. Elles y restent en clair sur le disque : on n'y met jamais
/// ce qui est écrit dans un message.
/// </summary>
internal sealed class Desktop : IDesktop
{
    private const string Messages = "messages", Calls = "appels";
    private const string AtLaunch = @"Software\Microsoft\Windows\CurrentVersion\Run";

    /// <summary>Plus longtemps qu'une sonnerie : après une panne de l'app, elle ne reste pas.</summary>
    private static readonly TimeSpan Longest = TimeSpan.FromMinutes(1);
    private readonly AppNotificationManager? manager;

    /// <summary>Une chose à la fois : la suppression d'avant ne doit pas emporter la suivante.</summary>
    private Task last = Task.CompletedTask;
    private string? ringing;

    /// <param name="touched">Ce que porte la notification touchée. Pas sur le fil de l'écran.</param>
    public Desktop(Action<IDictionary<string, string>> touched)
    {
        if (!AppNotificationManager.IsSupported()) return;
        var all = AppNotificationManager.Default;
        all.NotificationInvoked += (_, one) => touched(one.Arguments);
        try
        {
            all.Register();
        }
        // Son service peut être arrêté, ou interdit. L'app marche sans.
        catch (Exception)
        {
            return;
        }
        manager = all;
        // Celles d'avant : ce qui n'est toujours pas lu sera redit.
        Then(async found => await found.RemoveAllAsync());
    }

    /// <summary>L'app se désinstalle : Windows ne doit rien en garder.</summary>
    public static void Forget()
    {
        using (var programs = Registry.CurrentUser.OpenSubKey(AtLaunch, writable: true)) programs?.DeleteValue(Place.Name, throwOnMissingValue: false);
        try
        {
            var all = AppNotificationManager.Default;
            Task.Run(() => all.RemoveAllAsync().AsTask()).Wait(TimeSpan.FromSeconds(3));
            all.UnregisterAll();
        }
        // Son service peut être arrêté : il n'a alors rien à oublier.
        catch (Exception)
        {
        }
    }

    public Allowed Allows
    {
        get
        {
            try
            {
                return manager?.Setting switch
                {
                    null or AppNotificationSetting.Unsupported => Allowed.Never,
                    AppNotificationSetting.Enabled => Allowed.Yes,
                    _ => Allowed.No,
                };
            }
            catch (Exception)
            {
                return Allowed.Never;
            }
        }
    }

    /// <summary>À attendre avant de quitter : un appel affiché sonnerait encore.</summary>
    public Task Settled => last;

    private void Then(Func<AppNotificationManager, Task> work)
    {
        if (manager is not { } found) return;
        last = Next(last);

        async Task Next(Task before)
        {
            await before;
            try
            {
                await work(found);
            }
            // Ce que Windows n'a pas pu afficher se lit dans l'app.
            catch (Exception)
            {
            }
        }
    }

    public void Show(Notice notice) => Then(async found =>
    {
        // Déjà retirée par la personne : elle ne revient pas pour si peu.
        if (notice.How == Notice.Manner.Silent
            && !(await found.GetAllAsync()).Any(one => one.Group == Messages && one.Tag == notice.Id)) return;
        var made = new AppNotificationBuilder().AddArgument(Alerts.Opening, notice.Id).AddText(notice.Name).AddText(notice.Text);
        if (notice.How != Notice.Manner.Loud) made.MuteAudio();
        var shown = made.BuildNotification();
        (shown.Tag, shown.Group, shown.SuppressDisplay) = (notice.Id, Messages, notice.How == Notice.Manner.Silent);
        found.Show(shown);
    });

    public void Remove(string id) => Then(async found => await found.RemoveByTagAndGroupAsync(id, Messages));

    public void Ring(Caller caller)
    {
        ringing = caller.Id;
        Then(found =>
        {
            // Déjà fini, le temps d'arriver ici.
            if (ringing != caller.Id) return Task.CompletedTask;
            var shown = new AppNotificationBuilder()
                .SetScenario(AppNotificationScenario.IncomingCall)
                // Sonne par Windows, qui sait si la personne ne veut pas être dérangée.
                .SetAudioEvent(AppNotificationSoundEvent.Call, AppNotificationAudioLooping.Loop)
                .AddArgument(Alerts.Calling, caller.Id)
                .AddText(caller.Text)
                .AddButton(Button(Words.CallAnswer, Alerts.Answering, AppNotificationButtonStyle.Success))
                .AddButton(Button(Words.CallDecline, Alerts.Declining, AppNotificationButtonStyle.Critical))
                .BuildNotification();
            (shown.Tag, shown.Group, shown.Expiration) = (caller.Id, Calls, DateTimeOffset.Now + Longest);
            found.Show(shown);
            return Task.CompletedTask;
        });

        AppNotificationButton Button(string text, string action, AppNotificationButtonStyle style)
        {
            var made = new AppNotificationButton(text).AddArgument(action, caller.Id);
            return AppNotificationButton.IsButtonStyleSupported() ? made.SetButtonStyle(style) : made;
        }
    }

    public void StopRinging()
    {
        ringing = null;
        Then(async found => await found.RemoveByGroupAsync(Calls));
    }

    public void OpenWithWindows(bool on)
    {
        using var all = Registry.CurrentUser.CreateSubKey(AtLaunch);
        if (on) all.SetValue(Place.Name, $"\"{Environment.ProcessPath}\" {Program.Hidden}");
        else all.DeleteValue(Place.Name, throwOnMissingValue: false);
    }
}
