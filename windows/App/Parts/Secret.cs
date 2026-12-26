using Microsoft.UI.Xaml;

namespace Messagerie.Parts;

/// <summary>Les écrans qui montrent un mot de passe ou un code.</summary>
internal static class Secret
{
    /// <summary>Pendant un passage, il peut y en avoir deux.</summary>
    private static int shown;

    /// <summary>Tant que cet écran est là, la fenêtre n'apparaît dans aucune capture.</summary>
    public static void Covers(FrameworkElement screen)
    {
        screen.Loaded += (_, _) => App.Window.Cover(++shown > 0);
        screen.Unloaded += (_, _) => App.Window.Cover(--shown > 0);
    }
}
