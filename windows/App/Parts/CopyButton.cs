using System.Runtime.InteropServices;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;

namespace Messagerie.Parts;

/// <summary>Un bouton qui copie.</summary>
public sealed partial class CopyButton : UserControl
{
    private const int Tries = 10;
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
        button.Click += async (_, _) => Say(await Copy() ? Words.Copied : Words.CopyFailed);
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

    /// <summary>Le presse-papiers ne sert qu'un programme à la fois : un autre peut le tenir un instant.</summary>
    private async Task<bool> Copy()
    {
        for (var left = Tries; left > 0; left--)
        {
            if (Put()) return true;
            await Task.Delay(50);
        }
        return false;
    }

    private bool Put()
    {
        var content = new DataPackage { RequestedOperation = DataPackageOperation.Copy };
        content.SetText(Copied);
        try
        {
            if (!Clipboard.SetContentWithOptions(content, new() { IsAllowedInHistory = !Secret, IsRoamable = !Secret })) return false;
            // Il reste après la fermeture de l'app.
            Clipboard.Flush();
            return true;
        }
        catch (COMException)
        {
            return false;
        }
    }
}
