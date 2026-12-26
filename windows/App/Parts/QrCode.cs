using System.Text;
using Messagerie.Native;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Messagerie.Parts;

/// <summary>Un lien à scanner. Toujours sombre sur blanc : certains téléphones ne lisent pas l'inverse.</summary>
public sealed partial class QrCode : UserControl
{
    private const int Side = 4;

    /// <summary>Le bord vide qu'attendent les lecteurs, en carrés.</summary>
    private const int Quiet = 4;

    public QrCode()
    {
        IsTabStop = false;
        HorizontalAlignment = HorizontalAlignment.Center;
        AutomationProperties.SetName(this, Words.AddQr);
        AutomationProperties.SetAutomationControlType(this, AutomationControlType.Image);
    }

    public string? Link
    {
        get;
        set
        {
            if (field == value) return;
            field = value;
            Content = value == null ? null : Drawn(MessagerieMethods.Qr(value));
        }
    }

    private static Border Drawn(bool[][] squares)
    {
        var path = new StringBuilder();
        for (var y = 0; y < squares.Length; y++)
        {
            for (var x = 0; x < squares[y].Length; x++)
            {
                if (squares[y][x]) path.Append($"M{x * Side},{y * Side}h{Side}v{Side}h-{Side}z");
            }
        }
        return new()
        {
            Background = new SolidColorBrush(Colors.White),
            Padding = new(Quiet * Side),
            Child = new Path
            {
                Data = Envelope.Drawn(path.ToString()),
                Fill = new SolidColorBrush(Colors.Black),
                Width = squares.Length * Side,
                Height = squares.Length * Side,
            },
        };
    }
}
