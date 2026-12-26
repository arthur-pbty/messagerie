using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;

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
        button.Click += (_, _) => Copy();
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

    private void Copy()
    {
        var content = new DataPackage { RequestedOperation = DataPackageOperation.Copy };
        content.SetText(Copied);
        if (!Clipboard.SetContentWithOptions(content, new() { IsAllowedInHistory = !Secret, IsRoamable = !Secret })) return;
        // Il reste après la fermeture de l'app.
        Clipboard.Flush();
        button.Content = Words.Copied;
        button.Tell(Words.Copied);
        timer.Start();
    }
}
