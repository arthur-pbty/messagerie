using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Un bouton qui copie.</summary>
public sealed partial class CopyButton : UserControl
{
    private readonly Button button = new() { Style = App.Of<Style>("SmallButton"), Content = Words.Copy };
    private readonly DispatcherQueueTimer timer;

    public CopyButton()
    {
        IsTabStop = false;
        HorizontalAlignment = HorizontalAlignment.Left;
        Content = button;
        timer = DispatcherQueue.CreateTimer();
        timer.Interval = TimeSpan.FromSeconds(2);
        timer.IsRepeating = false;
        timer.Tick += (_, _) => button.Content = Label;
        button.Click += async (_, _) => Say(await Clipped.Copy(Copied, Secret) ? Words.Copied : Words.CopyFailed);
    }

    /// <summary>Ce qui est écrit sur le bouton.</summary>
    public string Label
    {
        get;
        set
        {
            field = value;
            button.Content = value;
        }
    } = Words.Copy;

    /// <summary>Ce qu'il copie.</summary>
    public string Copied { get; set; } = "";

    /// <summary>Ni dans l'historique du presse-papiers, ni sur les autres appareils.</summary>
    public bool Secret { get; set; }

    private void Say(string told)
    {
        button.Content = told;
        button.Tell(told);
        timer.Start();
    }
}
