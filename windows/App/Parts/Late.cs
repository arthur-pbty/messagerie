using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Pour ce qui ne vaut la peine d'être lu que si cela dure.</summary>
public sealed partial class Late : ContentControl
{
    private readonly DispatcherQueueTimer timer;

    public Late()
    {
        IsTabStop = false;
        Visibility = Visibility.Collapsed;
        timer = DispatcherQueue.CreateTimer();
        timer.Interval = TimeSpan.FromSeconds(1);
        timer.IsRepeating = false;
        timer.Tick += (_, _) => Visibility = Visibility.Visible;
    }

    public bool On
    {
        get;
        set
        {
            if (field == value) return;
            field = value;
            if (value)
            {
                timer.Start();
                return;
            }
            timer.Stop();
            Visibility = Visibility.Collapsed;
        }
    }
}
