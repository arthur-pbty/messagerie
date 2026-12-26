using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Messagerie.Parts;

/// <summary>Toute une surface couverte de la doublure d'une enveloppe.</summary>
public sealed partial class Lined : UserControl
{
    private readonly Path lines = new() { Stroke = App.Of<Brush>("LiningLines"), StrokeThickness = 1.7 };
    private readonly Canvas all = new() { Background = App.Of<Brush>("Lining") };

    public Lined()
    {
        IsTabStop = false;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        all.Children.Add(lines);
        Content = all;
        SizeChanged += (_, _) => Draw();
    }

    /// <summary>La personne à qui est cette enveloppe.</summary>
    public string? Id
    {
        get;
        set
        {
            if (field == value) return;
            field = value;
            Draw();
        }
    }

    private void Draw()
    {
        if (Id == null || ActualWidth <= 0 || ActualHeight <= 0) return;
        all.Clip = new RectangleGeometry { Rect = new(0, 0, ActualWidth, ActualHeight) };
        // Un dessin entier au milieu, comme sur le rabat.
        var left = ActualWidth / 2 % Lining.Width - Lining.Width;
        var (across, down) = ((int)Math.Ceiling((ActualWidth - left) / Lining.Width), (int)Math.Ceiling(ActualHeight / Lining.Height));
        lines.Data = Envelope.Drawn(Lining.Draw(Lining.Tiles(Id), across, down, left));
    }
}
