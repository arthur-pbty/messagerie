using System.Diagnostics;
using System.Drawing;
using FlaUI.Core.AutomationElements;
using FlaUI.Core.Capturing;
using FlaUI.Core.Definitions;
using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;
using FlaUI.UIA3;
using Messagerie.Tests;

// Un seul clavier et une seule souris pour tous.
[assembly: Xunit.v3.Parallelization(Mode = Xunit.Sdk.ParallelMode.None)]

namespace Messagerie.Screens;

/// <summary>L'app ouverte à l'écran, sur un ordinateur neuf, pilotée comme par une personne.</summary>
internal sealed class Desk : IDisposable
{
    private static readonly TimeSpan Longest = TimeSpan.FromSeconds(20);
    private static readonly string Exe = Environment.GetEnvironmentVariable("MESSAGERIE_APP")!;
    private static readonly string Pictures = Environment.GetEnvironmentVariable("MESSAGERIE_PICTURES")!;
    private readonly string dir;
    private readonly UIA3Automation automation = new();
    private Process? process;

    public Window Window { get; private set; } = null!;

    /// <param name="dir">Ce qu'une app fermée a laissé. Sinon, un ordinateur neuf.</param>
    public Desk(string? dir = null)
    {
        this.dir = dir ?? Directory.CreateTempSubdirectory("messagerie-ecran-").FullName;
        Open();
    }

    public Process Launch() => Process.Start(new ProcessStartInfo(Exe)
    {
        UseShellExecute = false,
        Environment = { ["MESSAGERIE_DIR"] = dir, ["MESSAGERIE_SERVER"] = Computer.Server },
    })!;

    public void Open()
    {
        process = Launch();
        Window = Until("la fenêtre", () => Windows().FirstOrDefault());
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
        Until("la fenêtre devant les autres", () => IsFront ? this : null);
    }

    private bool IsFront => GetForegroundWindow() == Window.Properties.NativeWindowHandle.Value;

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern nint GetForegroundWindow();

    public void Close()
    {
        Window.Close();
        Assert.True(process!.WaitForExit(Longest), "l'app ne se ferme pas");
    }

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
        var at = Until($"« {text} » dans la discussion", () => Message(text) is { IsOffscreen: false } found ? found : null).BoundingRectangle;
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
            if (DateTime.UtcNow > end)
            {
                Picture($"echec-{TestContext.Current.TestMethod?.MethodName}");
                Assert.Fail($"jamais vu : {what}. À la place : {string.Join(" | ", Texts())}. Le clavier : {Focused}");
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
