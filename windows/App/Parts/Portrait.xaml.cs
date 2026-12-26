using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Le rabat de l'enveloppe d'un ami, en petit.</summary>
public sealed partial class Portrait : UserControl
{
    public Portrait() => InitializeComponent();

    public string? Id
    {
        get;
        set
        {
            if (field == value || value == null) return;
            field = value;
            Lines.Data = Envelope.Drawn(Lining.Draw(Lining.Tiles(value)));
        }
    }
}
