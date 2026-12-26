using System.Diagnostics;
using FlaUI.Core.AutomationElements;
using FlaUI.UIA3;
using Microsoft.Win32;

namespace Messagerie.Screens;

/// <summary>
/// L'installateur, avec la version finale de l'app : `run.sh release` le dépose. Elle ne connaît
/// que le vrai serveur, que cette machine ne peut pas joindre.
/// </summary>
public sealed class SetupTest : IDisposable
{
    private const string Entry = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\Messagerie";
    private const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Erase = "Effacer aussi mes messages gardés sur cet ordinateur";
    private static readonly string? Given = Environment.GetEnvironmentVariable("MESSAGERIE_INSTALLER");
    private static readonly string Local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    private static readonly string Programs = Path.Combine(Local, "Programs");
    private static readonly string Place = Path.Combine(Programs, "Messagerie");
    private static readonly string App = Path.Combine(Place, "Messagerie.exe");
    private static readonly string Data = Path.Combine(Local, "Messagerie");
    private static readonly string Shortcut = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Messagerie.lnk");
    private readonly string dir = Directory.CreateTempSubdirectory("messagerie-installateur-").FullName;
    private readonly UIA3Automation automation = new();
    private readonly Dialogs dialogs = new();

    public SetupTest()
    {
        Assert.SkipWhen(Given == null, "seulement avec la version finale : run.sh release");
        Clear();
    }

    public void Dispose()
    {
        dialogs.Dispose();
        automation.Dispose();
        Clear();
    }

    /// <summary>Un ordinateur qui ne l'a jamais eue.</summary>
    private void Clear()
    {
        foreach (var one in Running()) one.Kill();
        foreach (var one in Directory.Exists(Programs) ? Directory.GetDirectories(Programs, "Messagerie*") : []) Erased(one);
        Erased(Data);
        File.Delete(Shortcut);
        Registry.CurrentUser.DeleteSubKeyTree(Entry, throwOnMissingSubKey: false);
    }

    private static void Erased(string gone)
    {
        for (var i = 0; Directory.Exists(gone); i++)
        {
            try
            {
                Directory.Delete(gone, true);
            }
            catch (Exception error) when (i < 50 && error is IOException or UnauthorizedAccessException)
            {
                Thread.Sleep(100);
            }
        }
    }

    private static Process[] Running() =>
    [
        .. Process.GetProcesses().Where(one =>
        {
            try
            {
                return one.MainModule?.FileName is { } path && (path.StartsWith(Programs, StringComparison.OrdinalIgnoreCase) || path.Contains("messagerie-installateur-")
                    || Path.GetFileName(path) == "messagerie-desinstaller.exe");
            }
            // Un programme de Windows, ou il vient de se fermer.
            catch (Exception)
            {
                return false;
            }
        }),
    ];

    /// <summary>L'installateur, comme si l'app portait ce numéro.</summary>
    private string Numbered(int version)
    {
        var path = Path.Combine(dir, $"Messagerie-installer-{version}.exe");
        File.Copy(Given!, path, true);
        using var file = File.OpenWrite(path);
        file.Seek(-60, SeekOrigin.End);
        file.Write(BitConverter.GetBytes(version));
        return path;
    }

    private static int? Installed()
    {
        using var entry = Registry.CurrentUser.OpenSubKey(Entry);
        return entry?.GetValue("Version") as int?;
    }

    /// <summary>L'app est ouverte devant, sur son premier écran.</summary>
    private int Opened(int before = 0) => dialogs.Until("l'app ouverte", () =>
    {
        var window = automation.GetDesktop()
            .FindAllChildren(one => one.ByName(Words.AppName).And(one.ByClassName("WinUIDesktopWin32WindowClass")))
            .FirstOrDefault(one => one.Properties.ProcessId.Value != before);
        return window?.FindFirstDescendant(one => one.ByName(Words.WelcomeSignUp)) == null ? null : window;
    }).Properties.ProcessId.Value;

    /// <param name="from">Le dossier courant : le menu Démarrer et l'Explorateur donnent celui de l'app.</param>
    private static void Start(string program, string arguments = "", string from = "") =>
        Process.Start(new ProcessStartInfo(program, arguments) { UseShellExecute = false, WorkingDirectory = from })!.Dispose();

    /// <summary>Rien à moitié fait.</summary>
    private static void Clean() => Assert.Equal([Place], Directory.GetDirectories(Programs, "Messagerie*"));

    [Fact]
    public void InstalledThenUpdatedThenRemoved()
    {
        Start(Numbered(1001));
        dialogs.See("Installer Messagerie sur cet ordinateur ?");
        dialogs.Picture("installateur");
        dialogs.Click("Installer");
        dialogs.See("Installation de Messagerie…");
        dialogs.Picture("installateur-avance");
        var first = Opened();
        dialogs.Gone();
        Assert.Equal(1001, Installed());
        Assert.True(File.Exists(Shortcut));
        Clean();

        // La même, à la main.
        Start(Numbered(1001));
        dialogs.See("Réinstaller Messagerie ?");
        dialogs.Click("Annuler");
        dialogs.Gone();

        // Une plus récente, demandée depuis l'app : elle se ferme et revient, sans question.
        File.Delete(Shortcut);
        Start(Numbered(1002), "--maj", from: Place);
        var second = Opened(before: first);
        dialogs.Gone();
        Assert.Equal(1002, Installed());
        Assert.False(File.Exists(Shortcut));
        Clean();

        // Une plus ancienne.
        Start(Numbered(1001));
        dialogs.See("Une version plus récente est déjà installée");
        dialogs.Click("Fermer");
        dialogs.Gone();
        Assert.Equal(1002, Installed());

        // Une plus récente, à la main.
        Start(Numbered(1003));
        dialogs.See("Mettre à jour Messagerie ?");
        dialogs.Picture("installateur-mise-a-jour");
        dialogs.Click("Mettre à jour");
        Opened(before: second);
        dialogs.Gone();
        Assert.Equal(1003, Installed());
        Assert.True(File.Exists(Shortcut));

        // Comme le font les réglages de Windows, l'app encore ouverte.
        using (var run = Registry.CurrentUser.OpenSubKey(Run, writable: true)!) run.SetValue("Messagerie", $"\"{App}\" --discret");
        string remove;
        using (var entry = Registry.CurrentUser.OpenSubKey(Entry)!) remove = (string)entry.GetValue("UninstallString")!;
        Assert.Equal($"\"{Path.Combine(Place, "desinstaller.exe")}\" --desinstaller", remove);
        Start(Path.Combine(Place, "desinstaller.exe"), "--desinstaller");
        dialogs.See("Désinstaller Messagerie de cet ordinateur ?");
        dialogs.Picture("desinstallateur");
        dialogs.Click("Désinstaller");
        dialogs.See("Messagerie est désinstallée");
        dialogs.Click("Fermer");
        dialogs.Gone();
        Assert.Empty(Directory.GetDirectories(Programs, "Messagerie*"));
        Assert.Null(Installed());
        Assert.False(File.Exists(Shortcut));
        using (var run = Registry.CurrentUser.OpenSubKey(Run)!) Assert.Null(run.GetValue("Messagerie"));
        // Sans qu'on l'ait demandé, les messages restent.
        Assert.True(File.Exists(Path.Combine(Data, "messagerie.db")));

        // Réinstallée, puis désinstallée avec les messages.
        Start(Numbered(1003));
        dialogs.Click("Installer");
        Opened();
        dialogs.Gone();
        // Un autre programme tient les messages : rien n'est perdu, et on peut recommencer.
        using (File.Open(Path.Combine(Data, "autre.txt"), FileMode.Create, FileAccess.Write, FileShare.None))
        {
            Remove();
            dialogs.See("Messagerie n'a pas pu être désinstallée");
            dialogs.Click("Fermer");
            dialogs.Gone();
        }
        Assert.Equal(1003, Installed());
        Remove();
        dialogs.See("Messagerie est désinstallée");
        dialogs.Click("Fermer");
        Assert.False(Directory.Exists(Data));
        Assert.Empty(Directory.GetDirectories(Programs, "Messagerie*"));

        void Remove()
        {
            Start(Path.Combine(Place, "desinstaller.exe"), from: Place);
            dialogs.Check(Erase);
            dialogs.Click("Désinstaller");
        }
    }

    [Fact]
    public void AnAppThatDoesNotCloseIsNeverBroken()
    {
        // À sa place, un programme qui n'écoute rien.
        Directory.CreateDirectory(Place);
        File.Copy(Path.Combine(Environment.SystemDirectory, "PING.EXE"), App);
        using var stubborn = Process.Start(new ProcessStartInfo(App, "-t 127.0.0.1") { UseShellExecute = false, CreateNoWindow = true })!;
        var before = File.ReadAllBytes(App);
        Start(Numbered(1001));
        dialogs.Click("Installer");
        dialogs.See("Messagerie est encore ouverte. Finis ton appel s'il y en a un, quitte-la, puis réessaie.");
        dialogs.Picture("installateur-ouverte");
        Assert.Equal(before, File.ReadAllBytes(App));
        Clean();
        stubborn.Kill();
        stubborn.WaitForExit();
        dialogs.Click("Réessayer");
        Opened();
        Assert.Equal(1001, Installed());
        Clean();
    }

    /// <summary>Tant que rien n'est effacé, on peut changer d'avis.</summary>
    [Fact]
    public void RemovingCanBeCancelled()
    {
        Start(Numbered(1001));
        dialogs.Click("Installer");
        Opened();
        dialogs.Gone();
        foreach (var one in Running()) one.Kill();
        // Elle ne se ferme pas tout de suite : ici, un programme qui n'écoute rien.
        dialogs.Until("l'app fermée", () => Running().Length == 0 ? this : null);
        File.Copy(Path.Combine(Environment.SystemDirectory, "PING.EXE"), App, true);
        using var stubborn = Process.Start(new ProcessStartInfo(App, "-t 127.0.0.1") { UseShellExecute = false, CreateNoWindow = true })!;
        Start(Path.Combine(Place, "desinstaller.exe"), "--desinstaller");
        dialogs.Check(Erase);
        dialogs.Click("Désinstaller");
        dialogs.See("Désinstallation de Messagerie…");
        dialogs.Click("Annuler");
        dialogs.Gone();
        stubborn.Kill();
        Thread.Sleep(1000);
        Assert.True(File.Exists(Path.Combine(Data, "messagerie.db")));
        Assert.Equal(1001, Installed());
        Clean();
    }

    /// <summary>Un site a pu déposer un faux morceau de Windows dans Téléchargements : il ne sert pas.</summary>
    [Fact]
    public void NothingBesideItIsLoaded()
    {
        var installer = Numbered(1001);
        foreach (var used in Loaded().Where(one => one != installer)) File.Copy(used, Path.Combine(dir, Path.GetFileName(used)), true);
        Assert.Equal([installer], Loaded().Where(one => one.StartsWith(dir, StringComparison.OrdinalIgnoreCase)));

        string[] Loaded()
        {
            Start(installer);
            dialogs.See("Installer Messagerie sur cet ordinateur ?");
            var all = Running().SelectMany(one => one.Modules.Cast<ProcessModule>()).Select(one => one.FileName).ToArray();
            dialogs.Click("Annuler");
            dialogs.Gone();
            dialogs.Until("sa fin", () => Running().Length == 0 ? this : null);
            return all;
        }
    }

    [Fact]
    public void ACutInstallerSaysSo()
    {
        var path = Numbered(1001);
        using (var file = File.OpenWrite(path)) file.SetLength(file.Length / 2);
        Start(path);
        dialogs.See("Le fichier téléchargé est incomplet. Télécharge-le à nouveau.");
        dialogs.Click("Fermer");
        dialogs.Gone();
        Assert.False(Directory.Exists(Place));
    }

    [Fact]
    public void AfterAPowerCutTheOldAppComesBack()
    {
        // Coupé entre les deux déplacements.
        var old = Directory.CreateDirectory(Path.Combine(Programs, "Messagerie.ancien")).FullName;
        File.WriteAllText(Path.Combine(old, "avant.txt"), "");
        using (var again = Process.Start(new ProcessStartInfo(Numbered(1001), "--reprendre") { UseShellExecute = false })!)
        {
            Assert.True(again.WaitForExit(10_000));
        }
        Clean();
        Assert.True(File.Exists(Path.Combine(Place, "avant.txt")));
    }
}
