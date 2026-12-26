using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;

namespace Messagerie.Parts;

/// <summary>Les fichiers choisis, avant l'envoi.</summary>
public sealed partial class Selection : UserControl
{
    private readonly Problem warning = new() { Margin = new(0, 0, 0, 8) };
    private readonly Wrap list = new() { Gap = 14, LineGap = 8 };
    private readonly ScrollViewer room;

    public Selection()
    {
        IsTabStop = false;
        AutomationProperties.SetName(this, Words.ChosenFiles);
        // En grandes lettres ou dans une petite fenêtre, dix fichiers ne doivent pas tout prendre.
        room = new() { Content = list, MaxHeight = 136, Padding = new(0, 0, 12, 8), VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        Content = new StackPanel { Children = { warning, room } };
        Show([], false);
    }

    public event Action<Chosen>? Removed;

    /// <summary>Celui-ci ne pourra pas partir.</summary>
    public event Action<Chosen>? Refused;

    /// <param name="leaving">Ils partent : trop tard pour en retirer.</param>
    public void Show(IReadOnlyList<Chosen> chosen, bool leaving)
    {
        foreach (var gone in list.Children.Cast<Tile>().Where(one => !chosen.Contains(one.Chosen)).ToArray())
        {
            gone.Close();
            list.Children.Remove(gone);
        }
        for (var i = 0; i < chosen.Count; i++)
        {
            // Un nouveau peut venir avant les autres.
            if (i == list.Children.Count || ((Tile)list.Children[i]).Chosen != chosen[i]) list.Children.Insert(i, new Tile(chosen[i], this));
        }
        foreach (var one in list.Children.Cast<Tile>()) one.IsHitTestVisible = !leaving;
        room.Visibility = See.If(chosen.Count > 0);
        Check();
    }

    private void Check()
    {
        var all = list.Children.Cast<Tile>().Select(one => one.Chosen).ToArray();
        var warned = string.Join("\n", all.Where(one => one.Ready?.Unreadable == true).Select(one => Words.UnreadablePhoto(Names.Shown(one.Name))));
        if (warned != (warning.Text ?? "")) warning.Text = warned;
        // Une fois l'écran à jour : le retirer change cette liste.
        foreach (var one in all.Where(one => one.Failure != null)) DispatcherQueue.TryEnqueue(() => Refused?.Invoke(one));
    }

    private sealed partial class Tile : UserControl
    {
        private const double Side = 56;
        private readonly Selection owner;
        private readonly string name;
        private readonly Border seen = new() { VerticalAlignment = VerticalAlignment.Center };

        public Tile(Chosen chosen, Selection owner)
        {
            (Chosen, this.owner, name) = (chosen, owner, Names.Shown(chosen.Name));
            IsTabStop = false;
            var remove = new Button { Style = App.Of<Style>("IconButton"), Width = 36, Height = 36, Content = new Sign { Kind = Signs.Cross, Thick = 2 } };
            AutomationProperties.SetName(remove, Words.RemoveFile(name));
            ToolTipService.SetToolTip(remove, Words.RemoveFile(name));
            remove.Click += (_, _) => owner.Removed?.Invoke(chosen);
            Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 2, MinHeight = Side, Children = { seen, remove } };
            chosen.PropertyChanged += Changed;
            Show();
        }

        public Chosen Chosen { get; }

        public void Close() => Chosen.PropertyChanged -= Changed;

        private void Changed(object? sender, PropertyChangedEventArgs change)
        {
            Show();
            owner.Check();
        }

        /// <summary>Seulement ce qu'on voit : le bouton garde le clavier.</summary>
        private void Show()
        {
            if (Chosen.Ready?.Thumbnail is { } bytes)
            {
                var image = new BitmapImage { DecodePixelType = DecodePixelType.Logical };
                Draw(image, bytes);
                var shown = new Image { Source = image, Stretch = Stretch.UniformToFill, HorizontalAlignment = HorizontalAlignment.Center };
                AutomationProperties.SetName(shown, name);
                seen.Child = new Grid { Width = Side, Height = Side, CornerRadius = new(4), Background = App.Of<Brush>("Gum"), Children = { shown } };
            }
            else
            {
                seen.Child = new StackPanel
                {
                    MaxWidth = 200,
                    Children =
                    {
                        new TextBlock { Text = name, Style = App.Of<Style>("Strong"), MaxLines = 1, TextTrimming = TextTrimming.CharacterEllipsis },
                        new TextBlock
                        {
                            Text = Chosen.Ready is { } ready ? Words.Size(ready.File.Stored.Size) : Words.Preparing,
                            Style = App.Of<Style>("Small"),
                        },
                    },
                };
            }
        }

        private static async void Draw(BitmapImage image, byte[] bytes)
        {
            using var stream = new MemoryStream(bytes).AsRandomAccessStream();
            await image.SetSourceAsync(stream);
        }
    }
}
