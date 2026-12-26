using System.ComponentModel;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.UI.Text;

namespace Messagerie.Parts;

/// <summary>Une discussion, dans la liste.</summary>
public sealed partial class LineView : UserControl, INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    public LineView()
    {
        InitializeComponent();
        PointerEntered += (_, _) => Named.TextDecorations = TextDecorations.Underline;
        PointerExited += (_, _) => Named.TextDecorations = TextDecorations.None;
        PointerCanceled += (_, _) => Named.TextDecorations = TextDecorations.None;
    }

    public Line? Line
    {
        get;
        set
        {
            if (field == value) return;
            field = value;
            PropertyChanged?.Invoke(this, new(nameof(Line)));
            // `x:Bind` n'appelle pas une fonction à qui il manque quelque chose.
            (Same.Text, Same.Visibility) = (value?.Same ?? "", See.Any(value?.Same));
            (Said.Text, Said.Visibility) = (value?.Preview ?? "", See.Any(value?.Preview));
            var unread = value?.IsUnread == true;
            Said.FontWeight = unread ? FontWeights.SemiBold : FontWeights.Normal;
            Said.Foreground = App.Of<Brush>(unread ? "Ink" : "InkSoft");
        }
    }
}
