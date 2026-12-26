using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Messagerie.Parts;

internal static class Confirm
{
    /// <summary>Une question est à l'écran : Échap est pour elle.</summary>
    public static bool IsOpen { get; private set; }

    /// <summary>
    /// Demande avant d'agir. `work` rend le code de l'erreur, s'il y en a une : elle s'affiche,
    /// et la question reste.
    /// </summary>
    public static async Task Ask(
        UIElement from, string title, string text, string cancel, string action, bool danger, Func<Task<string?>> work)
    {
        var problem = new Problem { Margin = new(0, 12, 0, 0) };
        var no = new Button { Content = cancel, Style = App.Of<Style>("PrimaryButton") };
        var yes = new Button { Content = action, Style = App.Of<Style>(danger ? "DangerButton" : "PlainButton") };
        var question = new ContentDialog
        {
            XamlRoot = from.XamlRoot,
            Title = title,
            Content = new StackPanel
            {
                Children =
                {
                    new TextBlock { Text = text },
                    problem,
                    new StackPanel { Margin = new(0, 24, 0, 0), Spacing = 12, Children = { no, yes } },
                },
            },
            Background = App.Of<Brush>("Paper"),
            Foreground = App.Of<Brush>("Ink"),
            BorderBrush = App.Of<Brush>("Line"),
        };
        var busy = false;
        // Entrée ne supprime rien.
        question.Opened += (_, _) => no.Focus(FocusState.Programmatic);
        question.Closing += (_, closing) => closing.Cancel = busy;
        no.Click += (_, _) => question.Hide();
        yes.Click += async (_, _) =>
        {
            if (busy) return;
            busy = true;
            problem.Text = null;
            var error = await work();
            busy = false;
            if (error == null) question.Hide();
            else problem.Text = Words.Error(error);
        };
        IsOpen = true;
        try
        {
            await question.ShowAsync();
        }
        finally
        {
            IsOpen = false;
        }
    }
}
