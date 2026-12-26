using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.UI.ViewManagement;

namespace Messagerie.Parts;

/// <summary>Un bouton de l'écran d'appel : un dessin, et un mot dessous.</summary>
public sealed partial class CallButton : Button
{
    /// <summary>En plus grandes lettres, les mots se couperaient : le dessin suffit.</summary>
    private const double Largest = 1.3;
    private readonly Sign sign = new() { HorizontalAlignment = HorizontalAlignment.Center };
    private readonly TextBlock under = new()
    {
        Style = App.Of<Style>("Small"),
        FontSize = 12.5,
        FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
        LineHeight = 16,
        TextWrapping = TextWrapping.NoWrap,
        HorizontalAlignment = HorizontalAlignment.Center,
        Visibility = Visibility.Collapsed,
    };

    public CallButton()
    {
        Style = App.Of<Style>("CallLook");
        Content = new StackPanel { Spacing = 3, Children = { sign, under } };
        Off = false;
    }

    public Signs Kind
    {
        get;
        set
        {
            sign.Kind = field = value;
            Paint();
        }
    }

    /// <summary>Sans lui, il n'y a que le dessin.</summary>
    public string Under
    {
        set
        {
            under.Text = value;
            under.Visibility = See.If(new UISettings().TextScaleFactor <= Largest);
        }
    }

    /// <summary>Ce qu'il fait, en entier.</summary>
    public string Does
    {
        set
        {
            AutomationProperties.SetName(this, value);
            ToolTipService.SetToolTip(this, value);
        }
    }

    /// <summary>Éteint : barré, sur un fond qui se voit.</summary>
    public bool Off
    {
        get;
        set
        {
            sign.Crossed = field = value;
            Paint();
        }
    }

    private void Paint()
    {
        var ends = Kind == Signs.HangUp;
        Background = App.Of<Brush>(ends ? "Red" : Off ? "Gum" : "Clear");
        Foreground = under.Foreground = sign.Ink = App.Of<Brush>(ends ? "Paper" : "Action");
    }
}
