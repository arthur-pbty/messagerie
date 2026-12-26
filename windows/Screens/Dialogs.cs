using FlaUI.Core.AutomationElements;
using FlaUI.Core.Capturing;
using FlaUI.Core.Definitions;
using FlaUI.UIA3;
using Messagerie.Tests;

namespace Messagerie.Screens;

/// <summary>Les fenêtres de l'installateur, pilotées comme par une personne.</summary>
internal sealed class Dialogs : IDisposable
{
    private static readonly TimeSpan Longest = TimeSpan.FromSeconds(60);
    private readonly UIA3Automation automation = new();

    private AutomationElement? Window => automation.GetDesktop()
        .FindFirstChild(one => one.ByClassName("#32770").And(one.ByName(Words.AppName)));

    private AutomationElement? Find(string text) => Window?.FindFirstDescendant(one => one.ByName(text));

    public AutomationElement See(string text) => Until($"« {text} »", () => Find(text));

    public void Gone() => Until("sa fermeture", () => Window == null ? this : null);

    public void Click(string button) => Until($"le bouton {button}", () => Window
        ?.FindFirstDescendant(one => one.ByName(button).And(one.ByControlType(ControlType.Button)))).AsButton().Invoke();

    public void Check(string box) => Until($"la case {box}", () => Window
        ?.FindFirstDescendant(one => one.ByName(box).And(one.ByControlType(ControlType.CheckBox)))).AsCheckBox().Toggle();

    /// <summary>Tous ses textes, dans l'ordre.</summary>
    public string Texts() => Window is { } window ? string.Join(" | ", window.FindAllDescendants().Select(one => one.Name)) : "aucune fenêtre";

    public void Picture(string name)
    {
        Thread.Sleep(500);
        Capture.Rectangle(Until("la fenêtre", () => Window).BoundingRectangle).ToFile(Path.Combine(Environment.GetEnvironmentVariable("MESSAGERIE_PICTURES")!, $"{name}.png"));
    }

    public T Until<T>(string what, Func<T?> found) where T : class
    {
        var end = DateTime.UtcNow + Longest;
        while (true)
        {
            try
            {
                if (found() is { } one) return one;
            }
            // Elle vient de se fermer.
            catch (Exception error) when (error is System.Runtime.InteropServices.COMException or FlaUI.Core.Exceptions.PropertyNotSupportedException)
            {
            }
            if (DateTime.UtcNow > end)
            {
                Desk.Screenshot($"echec-{TestContext.Current.TestMethod?.MethodName}");
                Assert.Fail($"jamais vu : {what}. À la place : {Texts()}");
            }
            Thread.Sleep(100);
        }
    }

    public void Dispose() => automation.Dispose();
}
