using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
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
    Phone,
    HangUp,
    Video,
    Turn,
    Chat,
}

/// <summary>Un dessin fait de traits, sur un carré de 24.</summary>
public sealed partial class Sign : UserControl
{
    private readonly Path drawn = Pen();
    private readonly Path across = Pen();

    public Sign()
    {
        IsTabStop = false;
        across.Data = Envelope.Drawn("M3,3L21,21");
        across.Visibility = Visibility.Collapsed;
        Ink = App.Of<Brush>("Action");
        Content = new Grid { Width = 24, Height = 24, Children = { drawn, across } };
    }

    private static Path Pen() => new()
    {
        Width = 24,
        Height = 24,
        StrokeThickness = 2.4,
        StrokeStartLineCap = PenLineCap.Round,
        StrokeEndLineCap = PenLineCap.Round,
        StrokeLineJoin = PenLineJoin.Round,
    };

    public Signs Kind
    {
        set
        {
            drawn.Data = Envelope.Drawn(Line(value));
            // Le combiné est reposé.
            drawn.RenderTransform = value == Signs.HangUp ? new RotateTransform { Angle = 135, CenterX = 12, CenterY = 12 } : null;
        }
    }

    /// <summary>Barré : c'est éteint.</summary>
    public bool Crossed
    {
        set => across.Visibility = See.If(value);
    }

    private static string Line(Signs sign) => sign switch
    {
        Signs.Plus => "M12,3.8V20.2M3.8,12H20.2",
        Signs.Cross => "M5.3,5.3L18.7,18.7M18.7,5.3L5.3,18.7",
        Signs.Play => "M8.2,5L18.8,12L8.2,19Z",
        Signs.Pause => "M8.5,5.5V18.5M15.5,5.5V18.5",
        Signs.File => "M6,3.2H13.6L18,7.6V20.8H6ZM13.6,3.2V7.6H18",
        Signs.Micro => "M9,6.2A3,3,0,0,1,15,6.2V11.6A3,3,0,0,1,9,11.6ZM5.4,11.4A6.6,6.6,0,0,0,18.6,11.4M12,18V21.2",
        Signs.Down => "M12,3.8V15.2M6.6,10L12,15.4L17.4,10M5,20.2H19",
        Signs.Phone or Signs.HangUp => "M5.1,3h3.3l1.95,4.5l-2.4,1.8a12.3,12.3,0,0,0,6.75,6.75L16.5,13.65l4.5,1.95v3.3A2.1,2.1,0,0,1,18.9,21A15.9,15.9,0,0,1,3,5.1A2.1,2.1,0,0,1,5.1,3Z",
        Signs.Video => "M2.25,6.45h12.6v11.1H2.25ZM14.85,10.8l6.9,-3.75v9.9L14.85,13.2",
        Signs.Turn => "M4.5,9.9a7.8,7.8,0,0,1,14.55,-1.5M19.5,14.1a7.8,7.8,0,0,1,-14.55,1.5M19.35,3.6v4.8H14.55M4.65,20.4v-4.8h4.8",
        Signs.Chat => "M3,4.5h18v12H11.25L6.75,20.4V16.5H3Z",
        // Des points : un trait sans longueur, au bout rond.
        _ => "M5,12h0.01M12,12h0.01M19,12h0.01",
    };

    public static readonly DependencyProperty InkProperty = DependencyProperty.Register(
        nameof(Ink), typeof(Brush), typeof(Sign), new(null, (sign, change) => ((Sign)sign).Dip((Brush)change.NewValue)));

    public Brush Ink
    {
        get => (Brush)GetValue(InkProperty);
        set => SetValue(InkProperty, value);
    }

    private void Dip(Brush ink) => drawn.Stroke = across.Stroke = ink;

    public double Thick
    {
        set => drawn.StrokeThickness = value;
    }
}
