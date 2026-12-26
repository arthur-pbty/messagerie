using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Le bouton d'un formulaire, et l'erreur qui ne vient d'aucun champ.</summary>
public sealed partial class Submit : UserControl
{
    public Submit() => InitializeComponent();

    public Form? Form { get; set; }

    public string Text { get; set; } = "";

    /// <summary>Ce qui est écrit pendant l'attente.</summary>
    public string? Waiting { get; set; }

    public Style Look { get; set; } = App.Of<Style>("PrimaryButton");

    public event Action? Sent;

    private string Told(bool busy) => busy ? Waiting ?? Text : Text;

    private void Send() => Sent?.Invoke();
}
