using Microsoft.UI.Xaml;

namespace Messagerie.Parts;

/// <summary>Ce que les écrans montrent ou cachent.</summary>
internal static class See
{
    public static Visibility If(bool shown) => shown ? Visibility.Visible : Visibility.Collapsed;

    public static Visibility Not(bool hidden) => If(!hidden);

    public static Visibility Any(string? text) => If(!string.IsNullOrEmpty(text));

    /// <summary>En rouge si l'appareil n'est pas à nous.</summary>
    public static Style Doubt(bool verified) => App.Of<Style>(verified ? "SmallButton" : "SmallDangerButton");
}
