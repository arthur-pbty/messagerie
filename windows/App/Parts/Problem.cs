using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Ce qui n'a pas marché. Lu à voix haute quand il apparaît, pour qui utilise le Narrateur.</summary>
public sealed partial class Problem : UserControl
{
    private readonly TextBlock shown = new() { Style = App.Of<Style>("ErrorText") };

    public Problem()
    {
        IsTabStop = false;
        Visibility = Visibility.Collapsed;
        AutomationProperties.SetLiveSetting(shown, AutomationLiveSetting.Assertive);
        Content = shown;
    }

    public TextAlignment Aligned
    {
        set => shown.TextAlignment = value;
    }

    public string? Text
    {
        get;
        set
        {
            field = string.IsNullOrEmpty(value) ? null : value;
            shown.Text = field ?? "";
            Visibility = See.Any(field);
            // Une fois à l'écran.
            if (field != null) DispatcherQueue.TryEnqueue(() => shown.Tell(shown.Text, important: true));
        }
    }
}

internal static class Voice
{
    /// <summary>Écrit cette phrase, et la dit si elle a changé. Vide, sa place disparaît.</summary>
    public static void Say(this TextBlock where, string text, bool important = false)
    {
        if (where.Text == text && where.Visibility == See.Any(text)) return;
        where.Text = text;
        where.Visibility = See.Any(text);
        // Une fois à l'écran.
        if (text.Length > 0) where.DispatcherQueue.TryEnqueue(() => where.Tell(text, important));
    }

    /// <summary>Le Narrateur lit cette phrase.</summary>
    public static void Tell(this FrameworkElement from, string text, bool important = false) =>
        FrameworkElementAutomationPeer.CreatePeerForElement(from)?.RaiseNotificationEvent(
            important ? AutomationNotificationKind.ActionAborted : AutomationNotificationKind.Other,
            important ? AutomationNotificationProcessing.ImportantAll : AutomationNotificationProcessing.All,
            text, "messagerie");
}
