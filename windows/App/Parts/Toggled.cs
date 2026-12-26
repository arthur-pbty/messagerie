using Microsoft.UI.Xaml.Controls.Primitives;

namespace Messagerie.Parts;

/// <summary>
/// Un choix coché ou non. Il ne se coche pas lui-même : c'est ce qu'il montre qui décide.
/// La souris, le clavier et un lecteur d'écran passent tous par ici.
/// </summary>
internal sealed partial class Toggled : ToggleButton
{
    public event Action? Asked;

    protected override void OnToggle() => Asked?.Invoke();
}
