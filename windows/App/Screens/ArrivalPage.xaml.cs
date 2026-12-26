using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

/// <summary>Cet ordinateur n'a pas de compte : il montre un QR code à un téléphone qui en a un.</summary>
public sealed partial class ArrivalPage : UserControl, IEntered, IDisposable
{
    /// <summary>Entre deux questions au serveur, en secondes : un téléphone nous a-t-il fait entrer ?</summary>
    private const int Pause = 2;
    private readonly Session session = App.Session;
    private readonly DispatcherQueueTimer second;
    private Arrival? waiting;
    private DateTime until;
    private int passed;
    private bool asking;

    public ArrivalPage()
    {
        InitializeComponent();
        second = DispatcherQueue.CreateTimer();
        second.Interval = TimeSpan.FromSeconds(1);
        second.Tick += (_, _) => Count();
        Make();
    }

    public void Dispose()
    {
        second.Stop();
        waiting = null;
    }

    public void Enter() => Sheet.Enter();

    private async void Make()
    {
        Show(Making);
        Trouble.Text = null;
        var error = await session.Attempt(async engine =>
        {
            waiting = await engine.Arrive();
            until = DateTime.UtcNow.AddSeconds(waiting.ExpiresIn());
            Code.Squares = waiting.Code();
            Show(Ready);
            Count();
            second.Start();
        });
        if (error != null) Fail(error);
    }

    private void Show(params UIElement[] parts)
    {
        foreach (var one in (UIElement[])[Making, Expired, Again, Ready]) one.Visibility = See.If(parts.Contains(one));
    }

    private void Fail(string error)
    {
        second.Stop();
        waiting = null;
        var late = error == "expired";
        Trouble.Text = late ? null : Words.Error(error);
        Again.Content = late ? Words.ArrivalAgain : Words.Retry;
        if (late) Show(Expired, Again);
        else Show(Again);
    }

    private async void Count()
    {
        var left = (int)Math.Ceiling((until - DateTime.UtcNow).TotalSeconds);
        if (left <= 0)
        {
            Fail("expired");
            return;
        }
        Left.Text = Dates.Remaining(left);
        if (++passed < Pause || asking || waiting is not { } shown) return;
        (passed, asking) = (0, true);
        // Une fois entré, la session ouvre le compte d'elle-même.
        var error = await session.Attempt(engine => engine.Collect(shown));
        asking = false;
        // Sans réseau, le code affiché reste bon : la question suivante le dira.
        if (error is not (null or "network") && waiting == shown) Fail(error);
    }
}
