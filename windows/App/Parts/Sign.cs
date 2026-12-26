using Microsoft.UI.Xaml;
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
    Play,
    Pause,
    File,
    Down,
    Micro,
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
            Signs.Play => "M8.2,5L18.8,12L8.2,19Z",
            Signs.Pause => "M8.5,5.5V18.5M15.5,5.5V18.5",
            Signs.File => "M6,3.2H13.6L18,7.6V20.8H6ZM13.6,3.2V7.6H18",
            Signs.Micro => "M9,6.2A3,3,0,0,1,15,6.2V11.6A3,3,0,0,1,9,11.6ZM5.4,11.4A6.6,6.6,0,0,0,18.6,11.4M12,18V21.2",
            Signs.Down => "M12,3.8V15.2M6.6,10L12,15.4L17.4,10M5,20.2H19",
            // Des points : un trait sans longueur, au bout rond.
            _ => "M5,12h0.01M12,12h0.01M19,12h0.01",
        });
    }

    public static readonly DependencyProperty InkProperty = DependencyProperty.Register(
        nameof(Ink), typeof(Brush), typeof(Sign), new(null, (sign, change) => ((Sign)sign).drawn.Stroke = (Brush)change.NewValue));

    public Brush Ink
    {
        get => (Brush)GetValue(InkProperty);
        set => SetValue(InkProperty, value);
    }

    public double Thick
    {
        set => drawn.StrokeThickness = value;
    }
}
