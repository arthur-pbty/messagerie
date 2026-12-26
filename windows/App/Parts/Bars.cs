using System.Globalization;
using System.Text;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Messagerie.Parts;

/// <summary>Le dessin d'un son : une barre par moment.</summary>
public sealed partial class Bars : UserControl
{
    private const int Count = Messagerie.Voice.Bars;
    private readonly Path all = new() { Opacity = 0.45 };
    private readonly Path heard = new();
    private IReadOnlyList<int> levels = [];

    public Bars()
    {
        IsTabStop = false;
        IsHitTestVisible = false;
        Content = new Canvas { Children = { all, heard } };
        SizeChanged += (_, _) => Draw();
    }

    /// <summary>Ce qui a déjà été écouté, de 0 à 1.</summary>
    public double Done
    {
        get;
        set
        {
            field = value;
            Cut();
        }
    } = 1;

    public Brush Ink
    {
        set => all.Fill = heard.Fill = value;
    }

    /// <param name="bars">De 0 à 255. L'ami peut en avoir donné trop, ou trop peu.</param>
    public void Show(IReadOnlyList<int> bars)
    {
        levels = bars;
        Draw();
    }

    private void Draw()
    {
        if (ActualWidth <= 0 || ActualHeight <= 0) return;
        var step = ActualWidth / Count;
        var path = new StringBuilder();
        for (var one = 0; one < Count; one++)
        {
            // Un silence reste un point.
            var tall = Math.Max(2, Math.Clamp(levels.ElementAtOrDefault(one), 0, 255) / 255.0 * ActualHeight);
            var (left, top) = (one * step, (ActualHeight - tall) / 2);
            path.Append(CultureInfo.InvariantCulture, $"M{left:0.##},{top:0.##}h{step * 0.62:0.##}v{tall:0.##}h{-step * 0.62:0.##}z");
        }
        // Un dessin ne se partage pas entre deux tracés.
        (all.Data, heard.Data) = (Envelope.Drawn(path.ToString()), Envelope.Drawn(path.ToString()));
        Cut();
    }

    private void Cut() => heard.Clip = new RectangleGeometry { Rect = new(0, 0, Math.Clamp(Done, 0, 1) * ActualWidth, Math.Max(0, ActualHeight)) };
}
