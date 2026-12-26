using System.Collections.ObjectModel;
using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

public sealed partial class AccountPage : UserControl, IEntered
{
    private readonly Account account = App.Session.Account!;

    private ObservableCollection<DeviceRow> Lines { get; } = [];

    public AccountPage()
    {
        InitializeComponent();
        // Relus à chaque retour sur l'écran.
        Loaded += (_, _) => Read();
    }

    public void Enter() => Sheet.Enter();

    private void Read() => Devices(_ => Task.CompletedTask);

    private async void Devices(Func<Engine, Task> first)
    {
        var error = await App.Session.Attempt(async engine =>
        {
            await first(engine);
            Lists.Settle(Lines, Rows.Of(await engine.Devices(), Dates.Now), line => line.Id, (key, line) => new(key, line));
            Sheet.Hold();
        });
        Trouble.Text = error == null ? null : Words.Error(error);
        Again.Visibility = See.If(error != null);
    }

    private void Disconnect(object sender, RoutedEventArgs click)
    {
        var id = (string)((FrameworkElement)sender).Tag;
        Devices(engine => engine.Disconnect(id));
    }

    private void Change() => App.Session.Go(new Screen.Recover());

    private void Renew() => App.Session.Go(new Screen.RenewCode());

    private void Delete() => App.Session.Go(new Screen.DeleteAccount());

    private async void Leave() => await Confirm.Ask(
        this, Words.AccountLogoutTitle, Words.AccountLogoutReminder(account.Id), Words.AccountStay,
        new Answer(Words.AccountLogout, Danger: false, () => App.Session.Attempt(engine => App.Session.Leaving(engine.Logout))));
}

public sealed partial class RenewCodePage : UserControl, IEntered
{
    private Form Form { get; } = new(App.Session, Asked.Password);

    public RenewCodePage()
    {
        InitializeComponent();
        Secret.Covers(this);
    }

    public void Enter() => Sheet.Enter();

    private async void Send()
    {
        if (await Form.Submit(engine => engine.RenewRecoveryCode(Password.Text))) App.Session.Back();
    }
}

public sealed partial class DeleteAccountPage : UserControl, IEntered
{
    private Form Form { get; } = new(App.Session, Asked.Password);

    public DeleteAccountPage()
    {
        InitializeComponent();
        Secret.Covers(this);
    }

    public void Enter() => Sheet.Enter();

    private async void Send()
    {
        if (await Form.Submit(engine => App.Session.Leaving(() => engine.DeleteAccount(Password.Text)))) App.Session.Notice = Words.DeleteDone;
    }
}
