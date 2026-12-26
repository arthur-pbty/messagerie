using Messagerie.Native;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>L'appel, réduit à une ligne pendant qu'on fait autre chose.</summary>
public sealed partial class CallBar : UserControl
{
    private readonly Calling calls = App.Session.Calls;

    public CallBar() => InitializeComponent();

    /// <param name="call">`null` : pas replié, ou aucun.</param>
    public void Show(CallNow? call)
    {
        Visibility = See.If(call != null);
        if (call == null || calls.With is not { } with) return;
        var name = with.ShownName();
        AutomationProperties.SetName(this, Words.CallWith(name));
        Named.Text = name;
        Tick();
        var over = call.Stage == Stage.Over;
        Opening.Content = over ? Words.Close : Words.CallOpen;
        Ending.Visibility = See.Not(over);
    }

    /// <summary>La phrase la plus utile, ou la durée.</summary>
    public void Tick()
    {
        if (calls.Now is not { } call) return;
        var status = Words.CallStatus(call, Named.Text);
        if (call is { Stage: Stage.Over, Since: null, Problem: { } problem }) Told.Say(Words.CallTrouble(problem));
        else if (status.Length > 0) Told.Say(status);
        else Told.Text = calls.Lasts;
    }

    private void Act()
    {
        if (calls.Active) calls.Folded = false;
        else calls.Dismiss();
    }
}
