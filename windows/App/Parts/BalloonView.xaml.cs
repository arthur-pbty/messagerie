using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;

namespace Messagerie.Parts;

/// <summary>Un message.</summary>
public sealed partial class BalloonView : UserControl
{
    private const double Widest = 544;
    private const double Share = 0.85;
    private readonly DispatcherQueueTimer timer;

    /// <summary>Il attend depuis assez longtemps pour le montrer : un envoi normal ne change pas d'aspect deux fois.</summary>
    private bool late;

    public BalloonView()
    {
        InitializeComponent();
        timer = DispatcherQueue.CreateTimer();
        timer.Interval = TimeSpan.FromSeconds(1);
        timer.IsRepeating = false;
        timer.Tick += (_, _) =>
        {
            late = true;
            Show();
        };
        SizeChanged += (_, change) => Paper.MaxWidth = Math.Min(Widest, change.NewSize.Width * Share);
        Discarding.Click += (_, _) => Discarded?.Invoke(this, Balloon!);
    }

    public event EventHandler<Balloon>? Discarded;

    public Balloon? Balloon
    {
        get;
        set
        {
            if (value == null || field == value) return;
            var same = field?.Shown.Key == value.Shown.Key;
            field = value;
            if (!value.Waiting) Stop();
            else if (!same)
            {
                Stop();
                timer.Start();
            }
            else if (!late) timer.Start();
            Show();
        }
    }

    private void Stop()
    {
        timer.Stop();
        late = false;
    }

    private void Show()
    {
        if (Balloon is not { } balloon) return;
        var state = balloon.Stuck ? "Stuck" : late ? "Waiting" : balloon.Notice ? "Notice" : balloon.Mine ? "Mine" : "Theirs";
        VisualStateManager.GoToState(this, state, useTransitions: false);
        var side = balloon.Mine ? HorizontalAlignment.Right : HorizontalAlignment.Left;
        Paper.HorizontalAlignment = Under.HorizontalAlignment = Trouble.HorizontalAlignment = Discarding.HorizontalAlignment = side;
        Whole.Margin = new(0, 0, 0, balloon.Last || balloon.Stuck ? 14 : 3);

        (Day.Text, Day.Visibility) = (balloon.Day ?? "", See.Any(balloon.Day));
        Write(Words.Summary(balloon.Message));
        var under = balloon.Waiting && !late ? null : balloon.Under;
        (Told.Text, Told.Visibility) = (under ?? "", See.Any(under));
        Read.Visibility = See.If(balloon.Read);
        Under.Visibility = See.If(under != null || balloon.Read);
        (Trouble.Text, Trouble.Visibility) = (balloon.Trouble ?? "", See.Any(balloon.Trouble));
        Discarding.Visibility = See.If(balloon.Stuck);
    }

    /// <summary>Le texte, avec ses liens.</summary>
    private void Write(string text)
    {
        Said.Inlines.Clear();
        var written = 0;
        foreach (var where in Links.In(text))
        {
            if (where.Start.Value > written) Said.Inlines.Add(new Run { Text = text[written..where.Start] });
            var link = new Hyperlink { NavigateUri = new(text[where]), Foreground = Said.Foreground };
            link.Inlines.Add(new Run { Text = text[where] });
            Said.Inlines.Add(link);
            written = where.End.Value;
        }
        Said.Inlines.Add(new Run { Text = text[written..] });
    }
}
