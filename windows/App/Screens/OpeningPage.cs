using Messagerie.Parts;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

public sealed partial class OpeningPage : UserControl
{
    public OpeningPage()
    {
        IsTabStop = false;
        Content = new Late
        {
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            Content = new TextBlock { Text = Words.Opening },
            On = true,
        };
    }
}
