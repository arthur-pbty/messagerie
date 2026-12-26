using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Messagerie.Parts;

/// <summary>Un message.</summary>
public sealed partial class BalloonView : UserControl
{
    private const double Widest = 544;
    private const double Share = 0.85;

    /// <summary>Le bouton des actions, à côté.</summary>
    private const double Beside = 44;
    private static readonly TimeSpan Found = TimeSpan.FromSeconds(1.5);
    private readonly DispatcherQueueTimer timer;
    private readonly DispatcherQueueTimer halo;
    private IReadOnlyList<Mark> marks = [];
    private bool friends = true;
    private FileView? held;

    /// <summary>Il attend depuis assez longtemps pour le montrer : un envoi normal ne change pas d'aspect deux fois.</summary>
    private bool late;

    public BalloonView()
    {
        InitializeComponent();
        timer = After(TimeSpan.FromSeconds(1), () =>
        {
            late = true;
            Show();
        });
        halo = After(Found, () => Halo.Visibility = Visibility.Collapsed);
        PointerEntered += (_, _) => More.Opacity = 1;
        PointerExited += (_, _) => More.Opacity = 0;
        PointerCanceled += (_, _) => More.Opacity = 0;
        More.Click += (_, _) => Asked?.Invoke(this, null);
        Cited.Click += (_, _) => Followed?.Invoke(this, Balloon!.Quote!.Id);
        Retrying.Click += (_, _) => Retried?.Invoke(this, Balloon!);
        Redialing.Click += (_, _) => Redialed?.Invoke(this, Balloon!);
        Discarding.Click += (_, _) => Discarded?.Invoke(this, Balloon!);
    }

    public event EventHandler<Balloon>? Discarded;

    public event EventHandler<Balloon>? Retried;

    /// <summary>L'appel à refaire.</summary>
    public event EventHandler<Balloon>? Redialed;

    /// <summary>Le message cité, à montrer.</summary>
    public event EventHandler<string>? Followed;

    /// <summary>Sa photo ou sa vidéo, à montrer en grand.</summary>
    public event EventHandler<Balloon>? Opened;

    /// <summary>L'emoji touché, sous le message.</summary>
    public event EventHandler<Mark>? Marked;

    /// <summary>Le menu, à cet endroit s'il y en a un.</summary>
    public event EventHandler<Point?>? Asked;

    public Balloon? Balloon
    {
        get;
        set
        {
            if (value == null || field == value) return;
            var same = field?.Shown.Key == value.Shown.Key;
            field = value;
            if (!same) Halo.Visibility = Visibility.Collapsed;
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

    /// <summary>La touche Entrée : ouvre son fichier, ou l'enregistre.</summary>
    public void Act()
    {
        if (Balloon?.Shelf != null) held?.Act();
    }

    /// <summary>Ce qui est surligné dedans.</summary>
    public string Selected => Said.SelectedText;

    /// <summary>Ce à côté de quoi le menu s'ouvre.</summary>
    public FrameworkElement Place => Paper;

    private DispatcherQueueTimer After(TimeSpan time, Action act)
    {
        var made = DispatcherQueue.CreateTimer();
        made.Interval = time;
        made.IsRepeating = false;
        made.Tick += (_, _) => act();
        return made;
    }

    private void Stop()
    {
        timer.Stop();
        late = false;
    }

    /// <summary>Entouré un instant : c'est lui qu'on cherchait.</summary>
    public void Flash()
    {
        Halo.Visibility = Visibility.Visible;
        halo.Start();
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        if (double.IsFinite(availableSize.Width))
        {
            Paper.MaxWidth = Math.Max(1, Math.Min(Widest, Math.Min(availableSize.Width * Share, availableSize.Width - Beside)));
            held?.Fit(Paper.MaxWidth - 4);
            Settle();
        }
        return base.MeasureOverride(availableSize);
    }

    private void Show()
    {
        if (Balloon is not { } balloon) return;
        var state = balloon.Stuck ? "Stuck" : late ? "Waiting" : balloon.Missed ? "Missed" : balloon.Notice ? "Notice" : balloon.Mine ? "Mine" : "Theirs";
        VisualStateManager.GoToState(this, state, useTransitions: false);
        var side = balloon.Mine ? HorizontalAlignment.Right : HorizontalAlignment.Left;
        Line.HorizontalAlignment = Marks.HorizontalAlignment = Under.HorizontalAlignment = Trouble.HorizontalAlignment =
            Choices.HorizontalAlignment = side;
        Grid.SetColumn(More, balloon.Mine ? 0 : 2);
        More.Visibility = See.If(balloon.Deeds() != Deeds.None);
        Whole.Margin = new(0, 0, 0, balloon.Last || balloon.Stuck ? 14 : 3);

        (Day.Text, Day.Visibility) = (balloon.Day ?? "", See.Any(balloon.Day));
        Cite(balloon.Quote);
        Hold(balloon);
        Write(balloon.Text);
        Said.Visibility = See.Any(balloon.Text);
        Called.Visibility = See.If(balloon.Call != null);
        Called.Kind = balloon.Call?.Video == true ? Signs.Video : Signs.Phone;
        Redialing.Visibility = See.If(balloon.Redials);
        Mark(balloon.Marks, balloon.Friends);
        var under = balloon.Waiting && !late ? null : balloon.Under;
        (Told.Text, Told.Visibility) = (under ?? "", See.Any(under));
        Read.Visibility = See.If(balloon.Read);
        Under.Visibility = See.If(under != null || balloon.Read);
        (Trouble.Text, Trouble.Visibility) = (balloon.Trouble ?? "", See.Any(balloon.Trouble));
        Choices.Visibility = See.If(balloon.Stuck);
        Retrying.Visibility = See.If(balloon.CanRetry);
    }

    private void Cite(Quote? quote)
    {
        Cited.Visibility = See.If(quote != null);
        if (quote == null) return;
        (Author.Text, Citing.Text) = (quote.Author ?? "", quote.Said);
        Author.Visibility = See.Any(quote.Author);
        // Introuvable, il ne mène nulle part.
        Cited.IsHitTestVisible = Cited.IsTabStop = quote.Author != null;
        AutomationProperties.SetName(Cited, quote.Author is { } author ? Words.InReplyTo(author, quote.Said) : quote.Said);
    }

    private void Hold(Balloon balloon)
    {
        Holder.Visibility = See.If(balloon.Shelf != null);
        if (held == null)
        {
            if (balloon.Shelf == null) return;
            held = new();
            held.Opened += () => Opened?.Invoke(this, Balloon!);
            held.Withdrawn += () => Discarded?.Invoke(this, Balloon!);
            Holder.Child = held;
        }
        held.Show(balloon, Said.Foreground);
        Settle();
    }

    /// <summary>Sous une image, le texte ne la dépasse pas.</summary>
    private void Settle() => Said.MaxWidth = held?.Wide is > 0 and var wide && Balloon?.Shelf != null ? Math.Max(220, wide) : double.PositiveInfinity;

    private void Mark(IReadOnlyList<Mark> now, bool friendly)
    {
        Marks.Visibility = See.If(now.Count > 0);
        if (friends == friendly && marks.SequenceEqual(now)) return;
        (marks, friends) = (now, friendly);
        var here = Marks.Children.Any(one => ((Control)one).FocusState != FocusState.Unfocused);
        Marks.Children.Clear();
        foreach (var one in now)
        {
            var button = new Toggled
            {
                Style = App.Of<Style>("MarkButton"),
                Content = one.Count > 1 ? $"{one.Emoji} {one.Count}" : one.Emoji,
                IsChecked = one.Mine,
                IsHitTestVisible = friends,
                IsTabStop = friends,
            };
            if (one.Mine) (button.Background, button.BorderBrush) = (App.Of<Brush>("Gum"), App.Of<Brush>("Action"));
            AutomationProperties.SetName(button, one.Told);
            button.Asked += () => Marked?.Invoke(this, one);
            Marks.Children.Add(button);
        }
        // Le clavier était sur une réaction : il reste sur ce message.
        if (here) this.Row()?.Focus(FocusState.Programmatic);
    }

    /// <summary>Le texte, avec ses liens.</summary>
    private void Write(string text)
    {
        Said.Inlines.Clear();
        var written = 0;
        foreach (var where in Links.In(text))
        {
            // Windows refuse certaines adresses, comme https://exemple.fr/100% : elles restent un simple texte.
            if (!Uri.TryCreate(text[where], UriKind.Absolute, out var leads)) continue;
            var link = new Hyperlink { Foreground = Said.Foreground };
            try
            {
                link.NavigateUri = leads;
            }
            catch (Exception)
            {
                continue;
            }
            if (where.Start.Value > written) Said.Inlines.Add(new Run { Text = text[written..where.Start] });
            link.Inlines.Add(new Run { Text = text[where] });
            Said.Inlines.Add(link);
            written = where.End.Value;
        }
        Said.Inlines.Add(new Run { Text = text[written..] });
    }
}
