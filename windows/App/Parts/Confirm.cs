using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Messagerie.Parts;

/// <summary>Une fenêtre par-dessus l'écran. Une seule à la fois.</summary>
internal sealed class Question
{
    private readonly ContentDialog window;
    private readonly Problem problem = new() { Margin = new(0, 12, 0, 0) };
    private readonly StackPanel buttons = new() { Margin = new(0, 24, 0, 0), Spacing = 12 };
    private readonly TaskCompletionSource closed = new();
    private bool busy;

    /// <summary>Un appel est arrivé pendant qu'elle travaillait : elle part dès que c'est fini.</summary>
    private bool unwanted;

    /// <summary>Elle a répondu, et finit de disparaître.</summary>
    private bool leaving;
    private static Question? open;

    public Question(UIElement from, string title, UIElement content)
    {
        window = new()
        {
            XamlRoot = from.XamlRoot,
            Style = App.Of<Style>("DefaultContentDialogStyle"),
            Title = title,
            Content = new StackPanel { Children = { content, problem, buttons } },
            Background = App.Of<Brush>("Paper"),
            Foreground = App.Of<Brush>("Ink"),
            BorderBrush = App.Of<Brush>("Line"),
        };
        // Une fenêtre ne voit pas les couleurs que l'app donne aux contrôles de Windows.
        window.Resources.MergedDictionaries.Add(new() { Source = new("ms-appx:///Theme.xaml") });
        window.Closing += (_, closing) => leaving = !(closing.Cancel = busy);
    }

    public static bool IsOpen => open != null;

    /// <summary>Pourquoi ça n'a pas marché.</summary>
    public string? Trouble
    {
        set => problem.Text = value;
    }

    /// <summary>Un bouton qui la ferme sans rien faire.</summary>
    public Button Leaves(string name, string look) => Add(name, look, () => Task.FromResult<string?>(null));

    /// <param name="work">Rend la phrase à montrer si ça n'a pas marché : la question reste alors.</param>
    public Button Add(string name, string look, Func<Task<string?>> work)
    {
        var button = new Button { Content = name, Style = App.Of<Style>(look) };
        button.Click += (_, _) => Try(work);
        buttons.Children.Add(button);
        return button;
    }

    public async void Try(Func<Task<string?>> work)
    {
        if (busy) return;
        busy = true;
        Trouble = null;
        var told = await work();
        busy = false;
        Trouble = told;
        if (told == null || unwanted) window.Hide();
    }

    /// <summary>Un appel arrive : il serait caché derrière. Comme « Annuler ».</summary>
    public static void Leave()
    {
        if (open is not { leaving: false } one) return;
        one.unwanted = true;
        if (!one.busy) one.window.Hide();
    }

    /// <summary>Échap, pressé avant qu'elle ait pris le clavier : l'écran de derrière l'a reçu.</summary>
    public static void Escape()
    {
        if (open is { leaving: false, busy: false } one) one.window.Hide();
    }

    /// <summary>La ferme, puis fait ceci.</summary>
    public void Close(Action act)
    {
        window.Closed += (_, _) => act();
        window.Hide();
    }

    /// <param name="first">Ce qui prend le clavier.</param>
    public async Task Show(Action first)
    {
        // Windows arrêterait l'app à la deuxième.
        if (open is { leaving: false }) return;
        if (open is { } last) await last.closed.Task;
        if (open != null) return;
        open = this;
        window.Opened += (_, _) => first();
        try
        {
            await window.ShowAsync();
        }
        finally
        {
            open = null;
            closed.SetResult();
        }
    }
}

/// <param name="Work">Rend le code de l'erreur, s'il y en a une.</param>
internal sealed record Answer(string Name, bool Danger, Func<Task<string?>> Work);

internal static class Confirm
{
    /// <summary>Demande avant d'agir.</summary>
    public static Task Ask(UIElement from, string title, string text, string cancel, params Answer[] answers)
    {
        var question = new Question(from, title, new TextBlock { Text = text });
        // Le premier, et il a le clavier : Entrée ne supprime rien.
        var no = question.Leaves(cancel, "PrimaryButton");
        foreach (var one in answers)
        {
            question.Add(one.Name, one.Danger ? "DangerButton" : "PlainButton", async () => await one.Work() is { } error ? Words.Error(error) : null);
        }
        return question.Show(() => no.Focus(FocusState.Programmatic));
    }
}
