using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Messagerie.Parts;

/// <summary>Le menu d'un message. Les flèches s'y déplacent, Échap le ferme.</summary>
internal sealed class Choices
{
    private readonly StackPanel list = new() { XYFocusKeyboardNavigation = XYFocusKeyboardNavigationMode.Enabled };
    private readonly Flyout paper;

    public Choices() => paper = new() { Content = list, FlyoutPresenterStyle = App.Of<Style>("MenuPaper") };

    public Button Add(string name, Action act, bool danger = false)
    {
        var button = new Button { Content = name, Style = App.Of<Style>("ChoiceButton") };
        if (danger) button.Foreground = App.Of<Brush>("Red");
        button.Click += (_, _) => Close(act);
        list.Children.Add(button);
        return button;
    }

    /// <summary>Copie, le dit, puis se ferme.</summary>
    public void AddCopy(string text)
    {
        var button = new Button { Content = Words.Copy, Style = App.Of<Style>("ChoiceButton") };
        button.Click += async (_, _) =>
        {
            var told = await Clipped.Copy(text, secret: false) ? Words.Copied : Words.CopyFailed;
            button.Content = told;
            button.Tell(told);
            await Task.Delay(700);
            paper.Hide();
        };
        list.Children.Add(button);
    }

    /// <param name="mine">Celui qu'on a déjà mis.</param>
    public void AddEmojis(string? mine, Action<string> react, Action other)
    {
        var line = new StackPanel { Orientation = Orientation.Horizontal, Margin = new(0, 0, 0, 4) };
        foreach (var emoji in Emojis.Usual)
        {
            var button = new Toggled { Content = emoji, IsChecked = emoji == mine, Style = App.Of<Style>("EmojiButton") };
            if (emoji == mine) button.Background = App.Of<Brush>("Gum");
            AutomationProperties.SetName(button, emoji);
            button.Asked += () => Close(() => react(emoji));
            line.Children.Add(button);
        }
        var more = new Button { Content = new Sign { Kind = Signs.Plus }, Style = App.Of<Style>("IconButton") };
        AutomationProperties.SetName(more, Words.OtherEmoji);
        more.Click += (_, _) => Close(other);
        line.Children.Add(more);
        list.Children.Add(line);
    }

    /// <summary>Ferme d'abord : le clavier retourne où il était, puis où l'action l'envoie.</summary>
    private void Close(Action act)
    {
        paper.Closed += (_, _) => act();
        paper.Hide();
    }

    /// <param name="where">Sous la souris. Sinon, sous le message.</param>
    public void Open(FrameworkElement at, Point? where) => paper.ShowAt(
        at, new() { Position = where, Placement = where == null ? FlyoutPlacementMode.Bottom : FlyoutPlacementMode.BottomEdgeAlignedLeft });
}
