using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Messagerie.Parts;

/// <summary>L'un après l'autre, et à la ligne quand il n'y a plus de place.</summary>
public sealed partial class Wrap : Panel
{
    public double Gap { get; set; } = 12;

    public double LineGap { get; set; } = 6;

    /// <summary>Le dernier d'une ligne va au bout.</summary>
    public bool Apart { get; set; }

    /// <summary>Le plus grand nombre par ligne.</summary>
    public int Most { get; set; } = int.MaxValue;

    protected override Size MeasureOverride(Size availableSize)
    {
        foreach (var child in Children) child.Measure(new(availableSize.Width, double.PositiveInfinity));
        return Place(availableSize.Width, (_, _) => { });
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        Place(finalSize.Width, (child, where) => child.Arrange(where));
        return finalSize;
    }

    private Size Place(double width, Action<UIElement, Rect> put)
    {
        double y = 0, widest = 0;
        var line = new List<UIElement>();
        double Used() => line.Sum(one => one.DesiredSize.Width) + Gap * Math.Max(0, line.Count - 1);
        void EndLine()
        {
            if (line.Count == 0) return;
            var tallest = line.Max(one => one.DesiredSize.Height);
            var x = 0.0;
            foreach (var one in line)
            {
                var size = one.DesiredSize;
                if (Apart && line.Count > 1 && one == line[^1] && double.IsFinite(width)) x = width - size.Width;
                put(one, new(x, y + (tallest - size.Height) / 2, size.Width, size.Height));
                x += size.Width + Gap;
            }
            widest = Math.Max(widest, Used());
            y += tallest + LineGap;
            line.Clear();
        }
        foreach (var child in Children.Where(one => one.Visibility == Visibility.Visible))
        {
            // Une demi-unité près : les tailles sont arrondies aux points de l'écran.
            if (line.Count == Most || (line.Count > 0 && Used() + Gap + child.DesiredSize.Width > width + 0.5)) EndLine();
            line.Add(child);
        }
        EndLine();
        return new(widest, Math.Max(0, y - LineGap));
    }
}
