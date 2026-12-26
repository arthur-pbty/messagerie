using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Windows.UI.ViewManagement;

namespace Messagerie.Parts;

/// <summary>
/// Le rabat de l'enveloppe, en haut de chaque écran, jusque sous les boutons de la fenêtre.
/// Les carreaux tournent pendant l'attente, puis se rangent dans le dessin de l'ID.
/// </summary>
public sealed partial class Envelope : UserControl
{
    /// <summary>La hauteur des boutons de la fenêtre.</summary>
    private const double Bar = 32;
    private const double Small = 80;
    private static readonly TimeSpan Step = TimeSpan.FromMilliseconds(40);
    private static readonly TimeSpan Growing = TimeSpan.FromMilliseconds(350);
    private readonly bool still = !new UISettings().AnimationsEnabled;
    private readonly DispatcherQueueTimer timer;
    private bool[] shown = Lining.Tiles(Lining.ExampleId);
    private bool[] target = Lining.Tiles(Lining.ExampleId);
    private bool mixing;
    private double body = double.NaN;
    private (int Across, int Down, double Left) copies;

    public Envelope()
    {
        InitializeComponent();
        timer = DispatcherQueue.CreateTimer();
        timer.Interval = Step;
        timer.Tick += (_, _) => Turn();
        SizeChanged += (_, _) => Fold();
    }

    /// <param name="id">La personne dont on montre l'enveloppe.</param>
    /// <param name="wanted">La hauteur du rabat, sous les boutons de la fenêtre.</param>
    /// <param name="mixed">Une attente : les carreaux tournent.</param>
    public void Show(string id, double wanted, bool mixed)
    {
        target = Lining.Tiles(id);
        mixing = mixed;
        if (still)
        {
            shown = target;
            Draw();
        }
        else timer.Start();
        Grow(wanted);
    }

    /// <param name="paper">La couleur de ce qui est dessous.</param>
    public void Above(string paper) => Below.Fill = App.Of<Brush>(paper);

    private void Grow(double wanted)
    {
        if (body == wanted) return;
        var first = double.IsNaN(body);
        body = wanted;
        if (first || still)
        {
            Height = Bar + body;
            return;
        }
        var grow = new DoubleAnimation
        {
            From = ActualHeight,
            To = Bar + body,
            Duration = Growing,
            EnableDependentAnimation = true,
            EasingFunction = new CubicEase { EasingMode = EasingMode.EaseInOut },
        };
        Storyboard.SetTarget(grow, this);
        Storyboard.SetTargetProperty(grow, nameof(Height));
        var story = new Storyboard();
        story.Children.Add(grow);
        story.Begin();
    }

    private void Turn()
    {
        int[] movable = [.. Enumerable.Range(0, shown.Length).Where(one => mixing || shown[one] != target[one])];
        if (movable.Length == 0)
        {
            timer.Stop();
            return;
        }
        var chosen = Random.Shared.GetItems(movable, 1)[0];
        shown = [.. shown.Select((turned, one) => one == chosen ? !turned : turned)];
        Draw();
    }

    private void Fold()
    {
        var (width, height) = (ActualWidth, ActualHeight);
        if (width == 0 || height <= Bar) return;
        var fold = Bar + (height - Bar) * 0.42;
        var glue = height - Bar < Small ? 5.6 : 9.6;
        All.Clip = new RectangleGeometry { Rect = new(0, 0, width, height) };
        (Lined.Width, Lined.Height) = (width, height);
        // Elle passe un peu sous le papier : sinon le bleu se devine entre les deux.
        Glue.Points = [new(0, fold - glue), new(width / 2, height - glue), new(width, fold - glue), new(width, height), new(0, height)];
        Below.Points = [new(0, fold), new(width / 2, height), new(width, fold), new(width, height), new(0, height)];

        // Un dessin entier au milieu : le rabat est le même dans toutes les fenêtres.
        var left = width / 2 % Lining.Width - Lining.Width;
        var now = ((int)Math.Ceiling((width - left) / Lining.Width), (int)Math.Ceiling(height / Lining.Height), left);
        if (now == copies) return;
        copies = now;
        Draw();
    }

    private void Draw()
    {
        if (copies.Across == 0) return;
        Lines.Data = Drawn(Lining.Draw(shown, copies.Across, copies.Down, copies.Left));
    }

    internal static Geometry Drawn(string path) => (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), path);
}
