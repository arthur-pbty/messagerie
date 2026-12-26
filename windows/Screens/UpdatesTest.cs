using Messagerie.Tests;

namespace Messagerie.Screens;

/// <summary>Une nouvelle version de l'app, et ce qui peut manquer à Windows.</summary>
public sealed class UpdatesTest
{
    /// <summary>Le programme qui installe, sans l'app derrière lui : il le dit et s'arrête.</summary>
    private static readonly byte[] Installer = File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "Assets", "messagerie-setup.exe"));

    [Fact]
    public void ANewVersionIsProposedAndLaunched()
    {
        using var site = new Site();
        site.Publish(131, Installer);
        using var desk = new Desk(server: site.Server, with: ("MESSAGERIE_KEY", Convert.ToBase64String(site.Key)));
        desk.See(Words.UpdateOffer);
        desk.Picture("mise-a-jour");
        desk.Inside();

        // Abîmée en route.
        site.App = [.. Installer.Reverse()];
        desk.Click(Words.UpdateTake);
        desk.See(Words.UpdateFailed("invalid_file"));
        desk.Picture("mise-a-jour-abimee");

        var rest = new TaskCompletionSource();
        site.Ready = rest.Task;
        site.App = Installer;
        desk.Click(Words.Retry);
        desk.See(Words.UpdateFetching);
        desk.Picture("mise-a-jour-telechargement");
        // Elle se voit partout : l'app va se fermer.
        desk.Click(Words.WelcomeLogin);
        desk.See(Words.LoginSubmit);
        desk.See(Words.UpdateFetching);
        rest.SetResult();
        desk.See(Words.UpdateInstalling);

        using var dialogs = new Dialogs();
        dialogs.See("Messagerie n'a pas pu s'installer");
        dialogs.See("Le fichier téléchargé est incomplet. Télécharge-le à nouveau.");
        dialogs.Picture("installateur-incomplet");
        dialogs.Click("Fermer");
        // Il a renoncé : l'app est toujours là.
        desk.Gone(Words.UpdateInstalling);
        desk.Click(Words.Back);
        desk.See(Words.UpdateOffer);
    }

    [Fact]
    public void TheOfferIsReadableInEveryLook()
    {
        using var site = new Site();
        site.Publish(131, Installer);
        // Abîmée en route.
        site.App = [.. Installer.Reverse()];
        using (new Setting(Setting.Colors, "AppsUseLightTheme", 0)) Look("sombre");
        using (new Contrast()) Look("contraste");
        using (new Setting(Setting.Letters, "TextScaleFactor", 225)) Look("grand");

        void Look(string name)
        {
            site.Ready = Task.CompletedTask;
            using var desk = new Desk(server: site.Server, with: ("MESSAGERIE_KEY", Convert.ToBase64String(site.Key)));
            desk.Click(Words.UpdateTake);
            desk.See(Words.UpdateFailed("invalid_file"));
            desk.Picture($"{name}-mise-a-jour-abimee");
            desk.Inside();
            var rest = new TaskCompletionSource();
            site.Ready = rest.Task;
            desk.Click(Words.Retry);
            desk.See(Words.UpdateFetching);
            desk.Picture($"{name}-mise-a-jour");
            desk.Inside();
            rest.SetResult();
        }
    }

    [Fact]
    public async Task WithoutWebViewTheCallSaysWhatIsMissing()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend, with: ("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", @"C:\rien"));
        desk.Click(Words.CallAudio);
        desk.See(Words.CallNeedsWebView);
        Assert.True(desk.IsOnScreen(Words.CallGetWebView));
        desk.Picture("appel-sans-webview");
        desk.Inside();
    }
}
