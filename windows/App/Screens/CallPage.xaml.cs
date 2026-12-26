using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

/// <summary>
/// Un appel, de « Appeler » jusqu'à la fin. Reste sous les autres écrans, qui le couvrent :
/// les images y sont posées une fois pour toutes.
/// </summary>
public sealed partial class CallPage : UserControl, IEntered
{
    private const double Wide = 800;
    private readonly Calling calls = App.Session.Calls;
    private readonly CallMedia media;

    public CallPage()
    {
        InitializeComponent();
        calls.Media = media = new(Images, calls);
        SizeChanged += (_, _) => Place();
        ActualThemeChanged += (_, _) => Dress();
    }

    /// <summary>L'image de l'ami couvre l'écran : son nom se range dans un coin.</summary>
    public bool Pictured { get; private set; }

    /// <summary>Le clavier va là où une touche déjà en route ne raccroche pas.</summary>
    public void Enter() => (Closing.Visibility == Visibility.Visible ? (Control)Closing : Folding).Focus(FocusState.Programmatic);

    /// <param name="call">`null` : replié, ou aucun.</param>
    public void Show(CallNow? call)
    {
        Label.Visibility = Bottom.Visibility = See.If(call != null);
        Pictured = call is { FriendCamera: true, Stage: Stage.Talking };
        Behind.Visibility = See.If(call != null && !Pictured);
        Around.Visibility = See.If(Pictured);
        if (call == null || calls.With is not { } with) return;
        var over = call.Stage == Stage.Over;
        var name = with.ShownName();
        Behind.Id = with.Friend;
        AutomationProperties.SetName(this, Words.CallWith(name));
        Named.Text = name;
        Status.Say(Words.CallStatus(call, name));
        Muted.Say(!call.FriendMicro && call.Stage == Stage.Talking ? Words.CallMuted(name) : "");
        var needing = over && calls.Missing;
        var problem = needing ? Words.CallNeedsWebView : call.Problem is { } found ? Words.CallTrouble(found) : null;
        if (Trouble.Text != problem) Trouble.Text = problem;
        Allowing.Visibility = See.If(call.Problem == CallProblem.MicroRefused);
        Needing.Visibility = See.If(needing);
        Tick();

        Going.Visibility = See.Not(over);
        Closing.Visibility = See.If(over);
        (Micro.Off, Micro.Does) = (!call.Micro, call.Micro ? Words.CallMute : Words.CallUnmute);
        (Camera.Off, Camera.Does) = (!call.Camera, call.Camera ? Words.CallCameraOff : Words.CallCameraOn);
        var several = call.Camera && calls.Cameras > 1;
        Turning.Visibility = See.If(several);
        Other.Width = new(several ? 1 : 0, GridUnitType.Star);
        Place();
    }

    private void Dress() => media.Dress(Pictured ? null : Behind.Id, ActualWidth >= Wide);

    /// <summary>La durée avance.</summary>
    public void Tick()
    {
        var time = calls.Now is { Stage: not Stage.Over } ? calls.Lasts : "";
        Time.Text = time;
        Time.Visibility = See.Any(time);
    }

    private void Place()
    {
        Dress();
        Named.Style = App.Of<Style>(Pictured ? "Strong" : "TitleText");
        Named.Margin = new(0);
        Time.Style = App.Of<Style>(Pictured ? "Small" : "Body");
        Lines.Padding = Pictured ? new(12, 6, 12, 6) : new(28, 20, 28, 20);
        Lines.Spacing = Pictured ? 0 : 6;
        Label.HorizontalAlignment = Pictured ? HorizontalAlignment.Left : HorizontalAlignment.Center;
        Label.VerticalAlignment = Pictured ? VerticalAlignment.Top : VerticalAlignment.Center;
        // À droite, la page montre notre image.
        Label.Margin = Pictured ? new(12, 12, ActualWidth >= Wide ? 248 : 144, 12) : new(20);
        Label.MinWidth = Pictured ? 0 : 256;
        Label.MaxWidth = Pictured ? double.PositiveInfinity : 416;
        var aligned = Trouble.Aligned = Pictured ? TextAlignment.Left : TextAlignment.Center;
        foreach (var one in new[] { Named, Status, Time, Muted }) one.TextAlignment = aligned;
        Allowing.HorizontalAlignment = Needing.HorizontalAlignment = Pictured ? HorizontalAlignment.Left : HorizontalAlignment.Center;
    }

    /// <summary>L'installateur de Microsoft, toujours à cette adresse.</summary>
    private async void Get() => await Windows.System.Launcher.LaunchUriAsync(new("https://go.microsoft.com/fwlink/p/?LinkId=2124703"));

    private async void Allow() => await Windows.System.Launcher.LaunchUriAsync(new("ms-settings:privacy-microphone"));
}
