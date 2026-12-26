using System.Diagnostics;
using System.Drawing;
using FlaUI.Core.AutomationElements;
using FlaUI.Core.Capturing;
using FlaUI.Core.Conditions;
using FlaUI.Core.Definitions;
using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;
using FlaUI.UIA3;
using Messagerie.Tests;
using Microsoft.Win32;

// Un seul clavier et une seule souris pour tous.
[assembly: Xunit.v3.Parallelization(Mode = Xunit.Sdk.ParallelMode.None)]
[assembly: AssemblyFixture(typeof(Messagerie.Screens.Usual))]

namespace Messagerie.Screens;

/// <summary>L'app ouverte à l'écran, sur un ordinateur neuf, pilotée comme par une personne.</summary>
internal sealed class Desk : IDisposable
{
    private static readonly TimeSpan Longest = TimeSpan.FromSeconds(20);
    private static readonly string Exe = Environment.GetEnvironmentVariable("MESSAGERIE_APP")!;
    private static readonly string Pictures = Environment.GetEnvironmentVariable("MESSAGERIE_PICTURES")!;
    private readonly string dir;
    private readonly string server;
    private readonly (string Name, string Value)[] with;
    private readonly UIA3Automation automation = new();
    private Process? process;

    public Window Window { get; private set; } = null!;

    /// <param name="dir">Ce qu'une app fermée a laissé. Sinon, un ordinateur neuf.</param>
    /// <param name="server">Par où il est joint, si ce n'est pas tout droit.</param>
    /// <param name="with">Ce que cet ordinateur a de particulier : des variables d'environnement.</param>
    public Desk(string? dir = null, string? server = null, params (string Name, string Value)[] with)
    {
        this.server = server ?? Computer.Server;
        this.with = with;
        this.dir = dir ?? Directory.CreateTempSubdirectory("messagerie-ecran-").FullName;
        Open();
    }

    /// <param name="hidden">Comme à l'ouverture de Windows.</param>
    public Process Launch(bool hidden = false) => Launch(hidden ? "--discret" : "");

    public Process Launch(string arguments)
    {
        var start = new ProcessStartInfo(Exe, arguments)
        {
            UseShellExecute = false,
            Environment = { ["MESSAGERIE_DIR"] = dir, ["MESSAGERIE_SERVER"] = server },
        };
        foreach (var (name, value) in with) start.Environment[name] = value;
        return Process.Start(start)!;
    }

    public void Open(bool hidden = false)
    {
        process = Launch(hidden);
        if (hidden) return;
        // Un ami peut avoir la sienne à côté.
        Window = Until("la fenêtre", () => Windows().FirstOrDefault(one => one.Properties.ProcessId.Value == process.Id));
        Front();
    }

    /// <summary>Les fenêtres de cette app, et d'aucune autre.</summary>
    public Window[] Windows() =>
    [
        .. automation.GetDesktop().FindAllChildren(one => one.ByName(Words.AppName).And(one.ByControlType(ControlType.Window)))
            .Select(one => one.AsWindow()),
    ];

    /// <summary>Lui donne le clavier, si Windows ne l'a pas déjà fait en l'ouvrant.</summary>
    public void Front()
    {
        for (var i = 0; i < 20 && !IsFront; i++) Thread.Sleep(50);
        if (IsFront) return;
        // Windows ne laisse passer devant que le programme dont on touche les commandes.
        Keyboard.Type(VirtualKeyShort.ALT);
        Window.SetForeground();
        for (var i = 0; i < 20 && !IsFront; i++) Thread.Sleep(50);
        // Du bureau, il ne laisse passer personne : on clique sur le haut de la fenêtre.
        if (!IsFront) Mouse.LeftClick(new Point(Window.BoundingRectangle.Left + 40, Window.BoundingRectangle.Top + 20));
        Until("la fenêtre devant les autres", () => IsFront ? this : null);
    }

    public bool IsFront => GetForegroundWindow() == Window.Properties.NativeWindowHandle.Value;

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern nint GetForegroundWindow();

    public void Close()
    {
        Window.Close();
        Over();
    }

    /// <summary>Ferme la fenêtre, mais pas l'app.</summary>
    public void Shut()
    {
        Window.Close();
        Until("la fenêtre fermée", () => IsShut ? this : null);
        Thread.Sleep(500);
        Assert.False(IsOver, "l'app s'est fermée avec sa fenêtre");
    }

    /// <summary>L'app n'a plus de fenêtre à l'écran.</summary>
    public bool IsShut => !Windows().Any(one => one.Properties.ProcessId.Value == process!.Id);

    /// <summary>La fenêtre est revenue, devant les autres.</summary>
    public void Reopened()
    {
        Window = Until("la fenêtre de retour", () => Windows().FirstOrDefault(one => one.Properties.ProcessId.Value == process!.Id));
        Until("la fenêtre devant les autres", () => IsFront ? this : null);
    }

    /// <summary>L'app se ferme d'elle-même.</summary>
    public void Over()
    {
        if (!process!.WaitForExit(Longest)) Screenshot($"echec-{TestContext.Current.TestMethod?.MethodName}");
        Assert.True(process.HasExited, "l'app ne se ferme pas");
        Assert.True(process.ExitCode == 0, $"l'app s'est arrêtée au lieu de se fermer : {process.ExitCode:X}");
    }

    /// <summary>Ce que Windows ouvre par-dessus tout : les notifications, et ce qui ne tient pas à côté de l'heure.</summary>
    private AutomationElement? Above(string text) => automation.GetDesktop()
        .FindAllChildren(one => one.ByClassName("Windows.UI.Core.CoreWindow").Or(one.ByClassName("TopLevelWindowForOverflowXamlIsland")))
        .SelectMany(one => one.FindAllDescendants(below => below.ByName(text)))
        // L'info-bulle d'une icône porte le même nom qu'elle.
        .FirstOrDefault(one => one is { IsOffscreen: false } && one.Parent?.ControlType != ControlType.ToolTip && one.ControlType != ControlType.ToolTip);

    /// <summary>Le même, une fois arrêté : ce qui s'ouvre là glisse, et un clic tomberait à côté.</summary>
    private AutomationElement? Still(string text)
    {
        if (Above(text)?.BoundingRectangle is not { } before) return null;
        Thread.Sleep(200);
        return Above(text) is { } found && found.BoundingRectangle == before ? found : null;
    }

    /// <summary>Ce texte, ou ce bouton, dans une notification affichée.</summary>
    public AutomationElement Toast(string text) => Until($"la notification « {text} »", () => Still(text));

    public bool IsToasted(string text) => Above(text) != null;

    /// <summary>Tout ce que disent les notifications affichées.</summary>
    private IEnumerable<string> Toasts() => automation.GetDesktop()
        .FindAllChildren(one => one.ByClassName("Windows.UI.Core.CoreWindow"))
        .SelectMany(one => one.FindAllDescendants(below => below.ByControlType(ControlType.Text))).Select(one => one.Name);

    public void Untoasted(string text) => Until($"la notification « {text} » partie", () => IsToasted(text) ? null : this);

    /// <summary>Clique avec la souris, au milieu.</summary>
    public static void Point(AutomationElement at, bool right = false)
    {
        var place = at.BoundingRectangle;
        var middle = new Point(place.Left + place.Width / 2, place.Top + place.Height / 2);
        if (right) Mouse.RightClick(middle);
        else Mouse.LeftClick(middle);
    }

    /// <summary>L'icône à côté de l'heure, là où Windows range les nouvelles.</summary>
    public AutomationElement Icon() => Until("l'icône à côté de l'heure", () =>
    {
        var bar = automation.GetDesktop().FindFirstChild(one => one.ByClassName("Shell_TrayWnd"))!;
        if (bar.FindFirstDescendant(one => one.ByName(Words.AppName).And(one.ByAutomationId("NotifyItemIcon"))) is { IsOffscreen: false } there) return there;
        if (Above(Words.AppName) != null) return Still(Words.AppName);
        bar.FindFirstDescendant(one => one.ByAutomationId("SystemTrayIcon"))?.AsButton().Invoke();
        Thread.Sleep(500);
        return null;
    });

    /// <summary>Choisit dans le menu de l'icône.</summary>
    public void FromIcon(string action)
    {
        Point(Icon(), right: true);
        Point(Until($"« {action} » dans le menu", () => automation.GetDesktop().FindFirstChild(one => one.ByClassName("#32768"))
            ?.FindFirstDescendant(one => one.ByName(action))));
    }

    /// <summary>Garde une image de tout l'écran.</summary>
    public static void Screenshot(string name) => Capture.Screen().ToFile(Path.Combine(Pictures, $"{name}.png"));

    /// <summary>Comme une panne de courant.</summary>
    public void Kill()
    {
        process!.Kill();
        process.WaitForExit();
    }

    /// <summary>Attend de voir ce texte, où qu'il soit.</summary>
    public AutomationElement See(string text) => Until(text, () => Find(text));

    public AutomationElement? Find(string text) => Window.FindFirstDescendant(one => one.ByName(text));

    public void Gone(string text) => Until($"la disparition de « {text} »", () => Find(text) == null ? this : null);

    public AutomationElement Button(string name) => Until(
        $"le bouton {name}", () => Window.FindFirstDescendant(one => one.ByName(name).And(one.ByControlType(ControlType.Button))));

    public TextBox Field(string name) => Until(
        $"le champ {name}", () => Window.FindFirstDescendant(one => one.ByName(name).And(one.ByControlType(ControlType.Edit)))).AsTextBox();

    public void Click(string name) => Invoke(Until($"le bouton {name} actif", () => Button(name) is { IsEnabled: true } found ? found : null));

    /// <summary>Comme un lecteur d'écran : un choix se coche, un bouton s'enfonce.</summary>
    private static void Invoke(AutomationElement button)
    {
        if (button.Patterns.Toggle.IsSupported) button.Patterns.Toggle.Pattern.Toggle();
        else button.AsButton().Invoke();
    }

    public static void Click(AutomationElement button) => Invoke(button);

    /// <summary>Tout ce qui porte ce nom.</summary>
    public AutomationElement[] All(string name) => Window.FindAllDescendants(one => one.ByName(name));

    /// <summary>La barre qui avance avec un son.</summary>
    public AutomationElement Bar(string name) => Until(
        $"la barre {name}", () => Window.FindFirstDescendant(one => one.ByName(name).And(one.ByControlType(ControlType.Slider))));

    /// <summary>Choisit ces fichiers dans la fenêtre de Windows.</summary>
    public void Attach(string action, params string[] paths)
    {
        Click(Words.Attach);
        Choose(action);
        var all = string.Join(" ", paths.Select(one => $"\"{one}\""));
        // La fenêtre vide ce champ quand elle finit de s'ouvrir.
        var name = Until("le choix des fichiers", () =>
        {
            if (automation.FocusedElement() is not { } on || on.Properties.AutomationId.ValueOrDefault != "1148") return null;
            var field = on.AsTextBox();
            if (field.Text == all) return field;
            field.Text = all;
            Thread.Sleep(300);
            return null;
        });
        name.Focus();
        Press(VirtualKeyShort.ENTER);
        Until("l'app de retour", () => IsFront ? this : null);
    }

    /// <summary>Fait ceci sur un fil comme en veut le presse-papiers.</summary>
    public static void Alone(Action work)
    {
        var thread = new Thread(() => work());
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();
    }

    /// <summary>Tire ceci d'une autre fenêtre jusqu'à la discussion.</summary>
    /// <param name="above">Juste avant de lâcher.</param>
    public void Drop(System.Windows.Forms.DataObject what, Action? above = null)
    {
        using var ready = new ManualResetEventSlim();
        System.Windows.Forms.Form? from = null;
        var thread = new Thread(() =>
        {
            from = new()
            {
                FormBorderStyle = System.Windows.Forms.FormBorderStyle.None,
                StartPosition = System.Windows.Forms.FormStartPosition.Manual,
                Bounds = new(0, 0, 60, 60),
                TopMost = true,
                ShowInTaskbar = false,
            };
            from.Shown += (_, _) => ready.Set();
            from.MouseDown += (_, _) =>
            {
                from.DoDragDrop(what, System.Windows.Forms.DragDropEffects.Copy);
                from.Close();
            };
            System.Windows.Forms.Application.Run(from);
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        ready.Wait();
        Mouse.Position = new(30, 30);
        Mouse.Down();
        try
        {
            var at = See(Words.Messages).BoundingRectangle;
            for (var i = 1; i <= 10; i++)
            {
                Mouse.Position = new(30 + (at.Left + at.Width / 2 - 30) * i / 10, 30 + (at.Top + at.Height / 2 - 30) * i / 10);
                Thread.Sleep(30);
            }
            Thread.Sleep(150);
            above?.Invoke();
        }
        finally
        {
            Mouse.Up();
        }
        thread.Join();
    }

    /// <summary>Windows montre que l'app écoute le micro.</summary>
    public static bool Hears => Registry.GetValue(
        @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\"
            + Exe.Replace('\\', '#'),
        "LastUsedTimeStop", null) is 0L;

    /// <summary>Un programme lancé par l'app, comme celui des appels, écoute le micro.</summary>
    public static bool HearsInCall
    {
        get
        {
            using var all = Registry.CurrentUser.OpenSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged")!;
            return all.GetSubKeyNames().Where(one => one.EndsWith("#msedgewebview2.exe", StringComparison.OrdinalIgnoreCase))
                .Any(one => Registry.GetValue($@"{all.Name}\{one}", "LastUsedTimeStop", null) is 0L);
        }
    }

    /// <summary>Arrête d'un coup le programme qui porte l'image des appels de cette app.</summary>
    public void StopCallPage()
    {
        var script = $$"""
            Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq {{process!.Id}} -and $_.Name -eq 'msedgewebview2.exe' } |
                ForEach-Object { Stop-Process -Force -Id $_.ProcessId; $_.ProcessId }
            """;
        using var asked = Process.Start(new ProcessStartInfo("powershell", ["-NoProfile", "-Command", script])
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
        })!;
        Assert.NotEqual("", asked.StandardOutput.ReadToEnd().Trim());
        asked.WaitForExit();
    }

    /// <summary>L'app s'est fermée, ou arrêtée.</summary>
    public bool IsOver => process!.HasExited;

    /// <summary>Windows demande à l'app si l'ordinateur peut s'éteindre, comme il le demande à toutes ses fenêtres.</summary>
    public bool LetsWindowsClose()
    {
        var all = new List<nint>();
        EnumWindows((window, _) =>
        {
            GetWindowThreadProcessId(window, out var owner);
            if (owner == process!.Id) all.Add(window);
            return true;
        }, 0);
        Assert.NotEmpty(all);
        return all.All(one => SendMessageTimeout(one, 0x11, 0, 0, 0x2, 5000, out var answer) != 0 && answer != 0);
    }

    private delegate bool Each(nint window, nint data);

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool EnumWindows(Each each, nint data);

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(nint window, out uint process);

    [System.Runtime.InteropServices.DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    private static extern nint SendMessageTimeout(nint window, uint message, nint first, nint second, uint how, uint wait, out nint answer);

    /// <summary>
    /// L'app s'arrête d'un coup, puis Windows la relance pour ce qui est fait ici. Il la lance
    /// lui-même : elle ne trouve ses dossiers d'essai que dans les variables de la personne.
    /// </summary>
    public void Relaunched(Action touch)
    {
        (string, string)[] all = [("MESSAGERIE_DIR", dir), ("MESSAGERIE_SERVER", server)];
        foreach (var (name, value) in all) Environment.SetEnvironmentVariable(name, value, EnvironmentVariableTarget.User);
        try
        {
            Kill();
            touch();
            process = Until("l'app relancée", () => Process.GetProcessesByName("Messagerie").FirstOrDefault(one => one.Id != process!.Id && !one.HasExited));
            Reopened();
        }
        finally
        {
            foreach (var (name, _) in all) Environment.SetEnvironmentVariable(name, null, EnvironmentVariableTarget.User);
        }
    }

    /// <summary>Touche l'interrupteur de l'app, dans les réglages de notifications de Windows.</summary>
    public void Silence(bool on)
    {
        Process.Start(new ProcessStartInfo("ms-settings:notifications") { UseShellExecute = true })?.Dispose();
        var after = on ? ToggleState.Off : ToggleState.On;
        Until("l'interrupteur de Windows", () =>
        {
            var one = automation.GetDesktop().FindFirstChild(top => top.ByName("Paramètres"))
                ?.FindAllDescendants(inside => new PropertyCondition(automation.PropertyLibrary.PatternAvailability.IsTogglePatternAvailable, true))
                .FirstOrDefault(each => each.Properties.Name.ValueOrDefault?.StartsWith(Words.AppName, StringComparison.Ordinal) == true);
            if (one == null) return null;
            if (one.Patterns.Toggle.Pattern.ToggleState.Value != after) one.Patterns.Toggle.Pattern.Toggle();
            return one.Patterns.Toggle.Pattern.ToggleState.Value == after ? this : null;
        });
        if (on) return;
        // Plus rien devant l'app, ni devant celle de l'essai suivant.
        Until("les Paramètres fermés", () =>
        {
            if (automation.GetDesktop().FindFirstChild(top => top.ByName("Paramètres")) is not { } still) return this;
            still.AsWindow().Close();
            Thread.Sleep(500);
            return null;
        });
    }

    /// <summary>Tous les fichiers de l'app.</summary>
    public IEnumerable<string> Files() => Directory.EnumerateFiles(dir, "*", SearchOption.AllDirectories);

    /// <summary>Le premier de ces boutons qui existe : ce qu'on propose dépend du jour.</summary>
    public void Click(params string[] names) => Click(Until(
        $"un de ces boutons : {string.Join(", ", names)}", () => names.FirstOrDefault(name => Find(name) is { IsEnabled: true })));

    /// <summary>Le bouton dont le nom commence ainsi.</summary>
    public void Start(string name) => Until(
        $"le bouton {name}…", () => Window.FindAllDescendants(one => one.ByControlType(ControlType.Button))
            .FirstOrDefault(one => one.IsEnabled && one.Name.StartsWith(name, StringComparison.Ordinal))).AsButton().Invoke();

    /// <summary>Choisit dans un menu de Windows.</summary>
    public void Choose(string name) => Until(
        $"« {name} » dans le menu", () => Window.FindFirstDescendant(one => one.ByName(name).And(one.ByControlType(ControlType.MenuItem))))
        .Patterns.Invoke.Pattern.Invoke();

    public void Pick(string name) => Until(
        $"le choix {name}", () => Window.FindFirstDescendant(one => one.ByName(name).And(one.ByControlType(ControlType.RadioButton))))
        .Patterns.SelectionItem.Pattern.Select();

    /// <summary>Ce texte est dans la discussion, pas seulement dans la liste de gauche.</summary>
    public bool Said(string text) => Message(text) != null;

    private AutomationElement? Message(string text) =>
        See(Words.Messages).FindFirstDescendant(one => one.ByName(text).And(one.ByControlType(ControlType.Text)));

    /// <summary>Ouvre le menu de ce message, d'un clic droit.</summary>
    public void Menu(string text)
    {
        // La liste glisse quand un message arrive : cliquer trop tôt ouvrirait le menu d'un autre.
        System.Drawing.Rectangle at = default;
        Until($"« {text} » posé dans la discussion", () =>
        {
            var before = at;
            at = Message(text) is { IsOffscreen: false } found ? found.BoundingRectangle : default;
            Thread.Sleep(150);
            return at != default && at == before ? this : null;
        });
        Mouse.RightClick(new(at.Left + at.Width / 2, at.Top + at.Height / 2));
        See(Words.Delete);
    }

    /// <summary>Choisit cette action dans le menu de ce message.</summary>
    public void Act(string text, string action)
    {
        Menu(text);
        Click(action);
        Gone(Words.OtherEmoji);
    }

    /// <summary>Maj + Tab, jusqu'à ce que le clavier soit là.</summary>
    public void Backwards(Func<bool> there)
    {
        for (var i = 0; i < 30 && !there(); i++)
        {
            Press(VirtualKeyShort.SHIFT, VirtualKeyShort.TAB);
            Thread.Sleep(80);
        }
        Until("le clavier au bon endroit", () => there() ? this : null);
    }

    /// <summary>Répond à une question : son bouton a parfois le même nom que celui qui l'a posée.</summary>
    public void Answer(string question, string action) => Until(
        $"« {action} » sous « {question} »",
        () => Window.FindFirstDescendant(one => one.ByName(question).And(one.ByControlType(ControlType.Window)))
            ?.FindFirstDescendant(one => one.ByName(action).And(one.ByControlType(ControlType.Button)))).AsButton().Invoke();

    /// <summary>Écrit dans un champ, avec le clavier.</summary>
    public void Write(string field, string text)
    {
        var found = Field(field);
        found.Focus();
        Until($"le clavier dans {field}", () => found.Properties.HasKeyboardFocus ? found : null);
        Keyboard.Type(text);
    }

    /// <summary>Les discussions de la liste.</summary>
    public AutomationElement[] Lines() => See(Words.Conversations) == null ? [] : Window.FindAllDescendants(one => one.ByControlType(ControlType.ListItem));

    /// <summary>Attend que ce texte soit là où on peut le lire, pas seulement dans la liste.</summary>
    public void OnScreen(string text) => Until($"« {text} » à l'écran", () => IsOnScreen(text) ? this : null);

    public bool IsOnScreen(string text) => Find(text) is { IsOffscreen: false };

    public void Resize(int width, int height) => Window.Patterns.Transform.Pattern.Resize(width, height);

    /// <summary>Aucun texte, champ ou bouton ne dépasse des côtés de la fenêtre.</summary>
    public void Inside()
    {
        var room = Window.BoundingRectangle;
        var outside = Window.FindAllDescendants().Where(one => one.Properties.IsOffscreen.ValueOrDefault == false)
            .Select(one => (Name: one.Properties.Name.ValueOrDefault, At: one.BoundingRectangle))
            .Where(one => !one.At.IsEmpty && (one.At.Left < room.Left || one.At.Right > room.Right)).Select(one => $"{one.Name} {one.At}");
        Assert.True(!outside.Any(), $"dépasse de {room} : {string.Join(" | ", outside)}");
    }

    /// <summary>Ce bouton est au milieu, sous la pointe de l'enveloppe.</summary>
    public void Centered(string button)
    {
        var (room, at) = (Window.BoundingRectangle, Button(button).BoundingRectangle);
        var off = at.Left + at.Right - room.Left - room.Right;
        Assert.True(Math.Abs(off) <= 4, $"{button} est décalé de {off / 2}");
    }

    public static void Press(params VirtualKeyShort[] keys) => Keyboard.TypeSimultaneously(keys);

    /// <summary>Le nom de ce qui a le clavier.</summary>
    public string Focused
    {
        get
        {
            try
            {
                return automation.FocusedElement()?.Properties.Name.ValueOrDefault ?? "";
            }
            // Le clavier changeait de place.
            catch (Exception change) when (change is System.Runtime.InteropServices.COMException or TimeoutException)
            {
                return "";
            }
        }
    }

    /// <summary>Crée un compte et note son code. Rend l'ID.</summary>
    public string SignUp(string name)
    {
        Click(Words.WelcomeSignUp);
        Write(Words.SignUpName, name);
        Write(Words.Password, Computer.Password);
        Click(Words.SignUpSubmit);
        See(Words.SaveCodeTitle);
        See(Words.SaveCodeConfirm).Patterns.Toggle.Pattern.Toggle();
        Click(Words.Next);
        See(Words.Conversations);
        Click(Words.Account);
        See(Words.AccountDevices);
        var id = Window.FindAllDescendants(one => one.ByControlType(ControlType.Text)).Select(one => one.Name)
            .First(one => System.Text.RegularExpressions.Regex.IsMatch(one, "^[0-9A-Z]{4}-[0-9A-Z]{4}$"));
        Click(Words.Back);
        See(Words.Conversations);
        return id;
    }

    /// <summary>Garde une image de la fenêtre, pour la relire.</summary>
    /// <param name="settle">Le temps d'un mouvement.</param>
    public void Picture(string name, int settle = 700)
    {
        Thread.Sleep(settle);
        Capture.Rectangle(Window.BoundingRectangle).ToFile(Path.Combine(Pictures, $"{name}.png"));
    }

    /// <summary>La couleur d'un coin de la fenêtre, telle que la voit une capture d'écran. Sans rien dire : l'enveloppe.</summary>
    public Color Captured(double across = 0.02, double down = 0.01)
    {
        var at = Window.BoundingRectangle;
        using var picture = Capture.Rectangle(new(at.Left + (int)(at.Width * across), at.Top + (int)(at.Height * down), 40, 20));
        return Enumerable.Range(0, 40 * 20).Select(one => picture.Bitmap.GetPixel(one % 40, one / 40))
            .GroupBy(one => one).MaxBy(one => one.Count())!.Key;
    }

    /// <summary>La couleur d'un point de cet élément.</summary>
    public Color Seen(AutomationElement at, double across, double down)
    {
        var place = at.BoundingRectangle;
        using var picture = Capture.Rectangle(new(place.Left + (int)(place.Width * across), place.Top + (int)(place.Height * down), 1, 1));
        return picture.Bitmap.GetPixel(0, 0);
    }

    /// <summary>Ce que lit un téléphone qui vise ce QR code.</summary>
    public string Scan(string name) => Until($"« {name} » lisible", () =>
    {
        if (Find(name) is not { } at) return null;
        using var picture = Capture.Rectangle(at.BoundingRectangle);
        var (width, height) = (picture.Bitmap.Width, picture.Bitmap.Height);
        var luma = new byte[width * height];
        for (var i = 0; i < luma.Length; i++) luma[i] = picture.Bitmap.GetPixel(i % width, i / width).G;
        return Native.MessagerieMethods.Scan(luma, (uint)width, (uint)height, (uint)width);
    });

    public T Until<T>(string what, Func<T?> found) where T : class
    {
        var end = DateTime.UtcNow + Longest;
        while (true)
        {
            try
            {
                if (found() is { } there) return there;
            }
            // L'écran a changé pendant qu'on le lisait.
            catch (Exception change) when (change is System.Runtime.InteropServices.COMException or FlaUI.Core.Exceptions.FlaUIException or TimeoutException)
            {
            }
            if (File.Exists(Path.Combine(dir, "arret.txt")))
            {
                Assert.Fail($"en attendant {what}, l'app s'est arrêtée : {File.ReadAllText(Path.Combine(dir, "arret.txt"))}");
            }
            if (DateTime.UtcNow > end)
            {
                // Tout l'écran : la fenêtre est peut-être fermée.
                Screenshot($"echec-{TestContext.Current.TestMethod?.MethodName}");
                Assert.Fail(process!.HasExited || IsShut ? $"jamais vu : {what}. La fenêtre est fermée. Au-dessus : {string.Join(" | ", Toasts())}"
                    : $"jamais vu : {what}. Le clavier : {Focused}. À la place : {string.Join(" | ", Texts())}");
            }
            Thread.Sleep(50);
        }
    }

    /// <summary>Tout ce qui est écrit à l'écran.</summary>
    public string[] Texts() =>
        [.. Window.FindAllDescendants().Select(one => one.Properties.Name.ValueOrDefault ?? "").Where(one => one.Length > 0).Distinct()];

    public void Dispose()
    {
        if (!process!.HasExited) Kill();
        process.Dispose();
        automation.Dispose();
        try
        {
            Directory.Delete(dir, recursive: true);
        }
        catch (IOException)
        {
            // Windows finit de fermer ses fichiers.
        }
    }
}
