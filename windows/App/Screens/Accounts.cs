using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

public sealed partial class WelcomePage : UserControl, IEntered
{
    public WelcomePage() => InitializeComponent();

    public void Enter() => Sheet.Enter();
}

public sealed partial class SignUpPage : UserControl, IEntered
{
    private Form Form { get; } = new(App.Session);

    public SignUpPage()
    {
        InitializeComponent();
        Secret.Covers(this);
    }

    public void Enter() => Sheet.Enter();

    private async void Send() => await Form.Submit(engine => engine.Register(Called.Text, Password.Text));
}

public sealed partial class LoginPage : UserControl, IEntered
{
    private Form Form { get; } = new(App.Session, Asked.Login);

    public LoginPage()
    {
        InitializeComponent();
        Secret.Covers(this);
    }

    public void Enter() => Sheet.Enter();

    private async void Send() => await Form.Submit(engine => engine.Login(Id.Text, Password.Text));

    private void Arrive() => App.Session.Go(new Screen.Arrival());

    private void Forgotten() => App.Session.Go(new Screen.Recover());
}

public sealed partial class RecoverPage : UserControl, IEntered
{
    /// <summary>Depuis un appareil connecté, on ne change que son propre mot de passe.</summary>
    private readonly string? connected = App.Session.Account?.Id;

    private Form Form { get; } = new(App.Session, Asked.Recovery);

    public RecoverPage()
    {
        InitializeComponent();
        Secret.Covers(this);
        Sheet.Title = connected == null ? Words.RecoverTitleForgotten : Words.RecoverTitleChange;
        if (connected == null) return;
        Id.Text = connected;
        Id.ReadOnly = true;
    }

    public void Enter() => Sheet.Enter();

    private async void Send()
    {
        if (!await Form.Submit(engine => engine.Recover(Id.Text, Code.Text, Password.Text))) return;
        if (connected != null) App.Session.Back();
        App.Session.Notice = Words.RecoverDone;
    }
}

public sealed partial class SaveCodePage : UserControl, IEntered
{
    public SaveCodePage(Account account)
    {
        InitializeComponent();
        Secret.Covers(this);
        var code = account.UnconfirmedCode ?? "";
        Id.Text = account.Id;
        foreach (var part in code.Split('-')) Code.Children.Add(new Marked { Text = part });
        Copying.Copied = Words.SaveCodeToCopy(account.Id, code);
    }

    public void Enter() => Sheet.Enter();

    private async void Next()
    {
        var error = await App.Session.Attempt(engine => engine.ConfirmCode());
        Trouble.Text = error == null ? null : Words.Error(error);
    }
}
