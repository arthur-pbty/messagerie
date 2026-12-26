using Messagerie.Native;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>
/// Quelqu'un appelle. Le clavier reste où il est : la personne était peut-être en train
/// d'écrire, et une touche déjà en route répondrait.
/// </summary>
public sealed partial class Ringing : UserControl
{
    private readonly Calling calls = App.Session.Calls;

    public Ringing() => InitializeComponent();

    /// <param name="call">`null` : personne n'appelle.</param>
    public void Show(CallNow? call)
    {
        Visibility = See.If(call != null);
        if (call == null || calls.With is not { } with)
        {
            Who.Text = "";
            return;
        }
        var said = Words.CallIncoming(with.ShownName(), call.Video);
        AutomationProperties.SetName(this, said);
        Who.Say(said, important: true);
        Face.Id = with.Friend;
        // Sans caméra, l'appel sonne encore, et marchera.
        var problem = call.Problem is { } found and not CallProblem.Camera ? Words.CallTrouble(found) : null;
        if (Trouble.Text != problem) Trouble.Text = problem;
        Allowing.Visibility = See.If(call.Problem == CallProblem.MicroRefused);
        How.Kind = call.Video ? Signs.Video : Signs.Phone;
        Unseen.Visibility = See.If(call.Video);
    }

    private void Answer() => calls.Answer(calls.Now?.Video == true);

    private void AnswerUnseen() => calls.Answer(false);

    private async void Allow() => await Windows.System.Launcher.LaunchUriAsync(new("ms-settings:privacy-microphone"));
}
