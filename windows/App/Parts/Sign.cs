using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Messagerie.Parts;

public enum Signs
{
    Plus,
    Cross,
    More,
}

/// <summary>Un dessin fait de traits, sur un carré de 24.</summary>
public sealed partial class Sign : UserControl
{
    private readonly Path drawn = new()
    {
        Width = 24,
        Height = 24,
        StrokeThickness = 2.4,
        StrokeStartLineCap = PenLineCap.Round,
        StrokeEndLineCap = PenLineCap.Round,
        StrokeLineJoin = PenLineJoin.Round,
    };

    public Sign()
    {
        IsTabStop = false;
        Ink = App.Of<Brush>("Action");
        Content = drawn;
    }

    public Signs Kind
    {
        set => drawn.Data = (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), value switch
        {
            Signs.Plus => "M12,3.8V20.2M3.8,12H20.2",
            Signs.Cross => "M5.3,5.3L18.7,18.7M18.7,5.3L5.3,18.7",
            // Des points : un trait sans longueur, au bout rond.
            _ => "M5,12h0.01M12,12h0.01M19,12h0.01",
        });
    }

    public Brush Ink
    {
        set => drawn.Stroke = value;
    }

    public double Thick
    {
        set => drawn.StrokeThickness = value;
    }
}
