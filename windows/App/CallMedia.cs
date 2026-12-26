using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.Web.WebView2.Core;
using Windows.UI.ViewManagement;

namespace Messagerie;

/// <summary>
/// Le son et l'image d'un appel, portés par WebView2, le moteur d'Edge. Il n'ouvre que la page
/// venue avec l'app, dans `Call`, et n'en garde rien.
/// </summary>
/// <param name="place">Où la montrer. Ne doit ni bouger, ni se cacher : couverte, elle continue.</param>
internal sealed class CallMedia(Panel place, Calling calls) : ICallMedia
{
    /// <summary>Un nom que personne ne peut avoir sur Internet.</summary>
    private const string Host = "appel.invalid";
    private const string Address = $"https://{Host}/index.html";

    /// <summary>Le temps qu'elle a pour s'ouvrir.</summary>
    private static readonly TimeSpan Longest = TimeSpan.FromSeconds(20);
    private static readonly string Data = Path.Combine(Place.Data, "appel");
    private static Task? swept;
    private readonly DispatcherQueue screen = DispatcherQueue.GetForCurrentThread();
    private WebView2? view;

    /// <summary>Les ordres donnés avant qu'elle soit prête. `null` : elle l'est.</summary>
    private List<string>? waiting;

    /// <summary>Le micro et la caméra ne s'ouvrent que pendant un appel.</summary>
    private bool allowed;

    /// <summary>Le dernier ordre de `Dress`.</summary>
    private string? dress;

    public void Tell(string order)
    {
        using (var read = JsonDocument.Parse(order))
        {
            allowed = read.RootElement.GetProperty("do").GetString() switch
            {
                "open" => true,
                "release" => false,
                _ => allowed,
            };
        }
        if (view == null) Open();
        if (waiting != null) waiting.Add(order);
        else Post(view!, order);
    }

    private void Post(WebView2 to, string order)
    {
        try
        {
            to.CoreWebView2.PostWebMessageAsJson(order);
        }
        // Son programme vient de s'arrêter, et Windows ne l'a pas encore dit.
        catch (Exception)
        {
            Break(to);
        }
    }

    /// <summary>Ce qui se voit autour des images. Elle ne sait pas être transparente : elle le dessine donc elle-même.</summary>
    /// <param name="friend">La personne dont montrer la doublure. `null` : une couleur unie.</param>
    /// <param name="wide">La place d'une plus grande image de soi.</param>
    public void Dress(string? friend, bool wide)
    {
        var order = new JsonObject
        {
            ["do"] = "dress",
            ["around"] = Color(friend == null ? "Around" : "Lining"),
            ["lines"] = friend == null ? null : Color("LiningLines"),
            ["tile"] = friend == null ? "" : Lining.Draw(Lining.Tiles(friend)),
            ["width"] = Lining.Width,
            ["height"] = Lining.Height,
            // Avec les lettres, Windows agrandit toute la page.
            ["zoom"] = 1 / new UISettings().TextScaleFactor,
            ["wide"] = wide,
        }.ToJsonString();
        if (order == dress) return;
        dress = order;
        if (view != null && waiting == null) Post(view, order);
    }

    private static string Color(string brush)
    {
        var color = App.Of<SolidColorBrush>(brush).Color;
        return $"#{color.R:x2}{color.G:x2}{color.B:x2}";
    }

    public void Close()
    {
        if (view is not { } gone) return;
        view = null;
        waiting = null;
        allowed = false;
        place.Children.Remove(gone);
        gone.Close();
    }

    private async void Open()
    {
        var lining = App.Of<SolidColorBrush>("Lining");
        var mine = view = new() { DefaultBackgroundColor = lining.Color, IsTabStop = false, IsHitTestVisible = false };
        // Le temps qu'elle s'ouvre, WinUI peint sa place en gris, d'une couleur qu'il cherche ici.
        // S'il change ces noms un jour, le gris clignotera, rien de plus.
        foreach (var name in new[] { "BrushForThemeBackgroundColor", "BrushForThemeBackgroundColor_HC" }) mine.Resources[name] = lining;
        waiting = [];
        place.Children.Add(mine);
        var late = screen.CreateTimer();
        late.Interval = Longest;
        late.IsRepeating = false;
        late.Tick += (_, _) =>
        {
            if (waiting != null) Break(mine);
        };
        late.Start();
        try
        {
            await Tidy();
            var environment = await CoreWebView2Environment.CreateWithOptionsAsync("", Data, new()
            {
                // Le son de l'ami doit jouer sans qu'on ait touché la page.
                AdditionalBrowserArguments = "--autoplay-policy=no-user-gesture-required",
                // Une panne ne raconte rien à Microsoft.
                IsCustomCrashReportingEnabled = true,
            });
            var options = environment.CreateCoreWebView2ControllerOptions();
            options.IsInPrivateModeEnabled = true;
            if (view != mine) return;
            await mine.EnsureCoreWebView2Async(environment, options);
            if (view != mine)
            {
                // Fermée pendant qu'il se créait : WinUI l'a créé quand même.
                mine.Close();
                return;
            }
            Lock(mine, mine.CoreWebView2);
            mine.CoreWebView2.Navigate(Address);
        }
        // Il manque, ou il est abîmé : cela peut échouer de mille façons.
        catch (Exception)
        {
            Break(mine, missing: !IsHere());
        }
    }

    /// <summary>Windows 11 l'a toujours. Un Windows 10 ancien, pas forcément.</summary>
    private static bool IsHere()
    {
        try
        {
            return !string.IsNullOrEmpty(CoreWebView2Environment.GetAvailableBrowserVersionString());
        }
        catch (Exception)
        {
            return false;
        }
    }

    /// <summary>Cette page, et rien d'autre.</summary>
    private void Lock(WebView2 mine, CoreWebView2 core)
    {
        var settings = core.Settings;
        settings.AreBrowserAcceleratorKeysEnabled = false;
        settings.AreDefaultContextMenusEnabled = false;
        settings.AreDefaultScriptDialogsEnabled = false;
        settings.AreDevToolsEnabled = false;
        settings.AreHostObjectsAllowed = false;
        settings.IsBuiltInErrorPageEnabled = false;
        settings.IsGeneralAutofillEnabled = false;
        settings.IsPasswordAutosaveEnabled = false;
        settings.IsPinchZoomEnabled = false;
        settings.IsStatusBarEnabled = false;
        settings.IsSwipeNavigationEnabled = false;
        settings.IsZoomControlEnabled = false;
        // Il enverrait à Microsoft l'adresse des pages ouvertes.
        settings.IsReputationCheckingRequired = false;
        core.SetVirtualHostNameToFolderMapping(
            Host, Path.Combine(AppContext.BaseDirectory, "Call"), CoreWebView2HostResourceAccessKind.DenyCors);
        core.NavigationStarting += (_, going) => going.Cancel = going.Uri != Address;
        core.NewWindowRequested += (_, asked) => asked.Handled = true;
        core.DownloadStarting += (_, asked) => asked.Cancel = true;
        core.PermissionRequested += (_, asked) =>
        {
            asked.Handled = true;
            asked.SavesInProfile = false;
            var needed = asked.PermissionKind is CoreWebView2PermissionKind.Microphone or CoreWebView2PermissionKind.Camera;
            asked.State = allowed && needed ? CoreWebView2PermissionState.Allow : CoreWebView2PermissionState.Deny;
        };
        core.NavigationCompleted += (_, done) =>
        {
            if (!done.IsSuccess) Break(mine);
        };
        core.ProcessFailed += (_, failed) =>
        {
            // Les autres, comme celui de la carte graphique, repartent d'eux-mêmes.
            if (failed.ProcessFailedKind is CoreWebView2ProcessFailedKind.BrowserProcessExited
                or CoreWebView2ProcessFailedKind.RenderProcessExited) Break(mine);
        };
        core.WebMessageReceived += (_, said) =>
        {
            if (view != mine) return;
            if (waiting is not { } orders) calls.Heard(said.WebMessageAsJson);
            else
            {
                // Le premier mot : elle est prête.
                waiting = null;
                if (dress != null) Post(mine, dress);
                foreach (var order in orders) Post(mine, order);
            }
        };
    }

    /// <summary>Elle ne marche plus. Dit plus tard : un ordre est peut-être en train de partir.</summary>
    private void Break(WebView2 mine, bool missing = false) => screen.TryEnqueue(() =>
    {
        if (view != mine) return;
        Close();
        calls.Broken(missing);
    });

    /// <summary>Efface ce qu'une fois précédente a laissé. Après une panne, il peut y avoir un bout d'appel.</summary>
    public static Task Tidy() => swept ??= Task.Run(Sweep);

    private static void Sweep()
    {
        try
        {
            Directory.Delete(Data, recursive: true);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Rien à effacer, ou encore ouvert.
        }
    }
}
