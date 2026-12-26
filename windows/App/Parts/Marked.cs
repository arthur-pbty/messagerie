using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Des mots passés au surligneur.</summary>
public sealed partial class Marked : UserControl
{
    private readonly TextBlock said = new() { Style = App.Of<Style>("CodeText") };

    public Marked()
    {
        IsTabStop = false;
        HorizontalAlignment = HorizontalAlignment.Left;
        Content = new Border { Style = App.Of<Style>("MarkerPaper"), Child = said };
    }

    public string Text
    {
        get => said.Text;
        set => said.Text = value;
    }
}
