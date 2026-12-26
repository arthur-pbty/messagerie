using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Un bandeau en haut de l'écran, avec un lien ou non.</summary>
public sealed partial class Banner : UserControl
{
    private readonly TextBlock said = new() { Style = App.Of<Style>("Strong") };
    private readonly Button link = new() { Style = App.Of<Style>("LinkButton"), Visibility = Visibility.Collapsed };

    public Banner()
    {
        IsTabStop = false;
        Visibility = Visibility.Collapsed;
        link.Click += (_, _) => Followed?.Invoke();
        Content = new Border
        {
            Style = App.Of<Style>("BannerPaper"),
            Child = new StackPanel { Children = { said, link } },
        };
    }

    public event Action? Followed;

    public string? Link
    {
        get => link.Content as string;
        set
        {
            link.Content = value;
            link.Visibility = value == null ? Visibility.Collapsed : Visibility.Visible;
        }
    }

    /// <summary>`null` : rien à dire.</summary>
    public string? Text
    {
        get;
        set
        {
            if (field == value) return;
            field = value;
            said.Text = value ?? "";
            Visibility = See.Any(value);
            if (!string.IsNullOrEmpty(value)) DispatcherQueue.TryEnqueue(() => said.Tell(value));
        }
    }
}
