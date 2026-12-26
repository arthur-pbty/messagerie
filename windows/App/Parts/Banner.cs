using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Un bandeau en haut de l'écran, avec un lien ou non.</summary>
public sealed partial class Banner : UserControl
{
    private readonly TextBlock said = new() { Style = App.Of<Style>("Strong") };
    private readonly StackPanel all = new();
    private readonly Button link = new() { Style = App.Of<Style>("LinkButton"), Visibility = Visibility.Collapsed };

    private ProgressBar? bar;

    public Banner()
    {
        IsTabStop = false;
        Visibility = Visibility.Collapsed;
        link.Click += (_, _) => Followed?.Invoke();
        Content = new Border { Style = App.Of<Style>("BannerPaper"), Child = all };
        all.Children.Add(said);
        all.Children.Add(link);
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

    /// <summary>Où en est ce que dit le texte, de 0 à 1. `null` : rien n'avance.</summary>
    public double? Done
    {
        set
        {
            if (value is not { } done)
            {
                if (bar != null) bar.Visibility = Visibility.Collapsed;
                return;
            }
            if (bar == null) all.Children.Add(bar = new() { Style = App.Of<Style>("BannerBar") });
            bar.Visibility = Visibility.Visible;
            bar.Value = done;
            AutomationProperties.SetName(bar, said.Text);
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
