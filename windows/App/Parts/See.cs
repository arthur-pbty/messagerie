using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace Messagerie.Parts;

/// <summary>Ce que les écrans montrent ou cachent.</summary>
internal static class See
{
    public static Visibility If(bool shown) => shown ? Visibility.Visible : Visibility.Collapsed;

    public static Visibility Not(bool hidden) => If(!hidden);

    public static Visibility Any(string? text) => If(!string.IsNullOrEmpty(text));

    /// <summary>La ligne de la liste qui contient cet élément.</summary>
    public static ListViewItem? Row(this DependencyObject? inside)
    {
        while (inside is not (null or ListViewItem)) inside = VisualTreeHelper.GetParent(inside);
        return (ListViewItem?)inside;
    }

    /// <summary>Le clavier est quelque part dans cet écran, ou dans une fenêtre par-dessus.</summary>
    public static bool IsHeld(FrameworkElement screen)
    {
        if (!screen.IsLoaded || Question.IsOpen) return true;
        var there = FocusManager.GetFocusedElement(screen.XamlRoot) as DependencyObject;
        while (there != null && there != screen) there = VisualTreeHelper.GetParent(there);
        return there != null;
    }

    /// <summary>En rouge si l'appareil n'est pas à nous.</summary>
    public static Style Doubt(bool verified) => App.Of<Style>(verified ? "SmallButton" : "SmallDangerButton");
}
