using System.Collections.ObjectModel;
using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

public sealed partial class AccountPage : UserControl, IEntered
{
    private readonly Account account = App.Session.Account!;
    private readonly Privacy privacy = new(App.Session);

    private ObservableCollection<DeviceRow> Lines { get; } = [];

    public AccountPage()
    {
        InitializeComponent();
        // Relus à chaque retour sur l'écran.
        Loaded += (_, _) =>
        {
            Read();
            Reread();
        };
        privacy.PropertyChanged += (_, _) => Paint();
        Kept.Chosen += () => privacy.Keep = Kept.Value;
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

    private async void Reread() => await privacy.Read();

    private void Paint()
    {
        Settings.Visibility = See.If(privacy.Known != null);
        if (privacy.Known is { } known)
        {
            Presence.IsChecked = known.Presence;
            Kept.Fill(Words.KeepForever, Privacy.Choices, privacy.Keep);
            // Avant qu'il parte, le clavier va juste à côté : la page ne bouge pas.
            if (Rereading.FocusState != FocusState.Unfocused) Presence.Focus(FocusState.Programmatic);
            if (Applying.FocusState != FocusState.Unfocused && privacy.Keep == known.Keep) Kept.Enter();
            Applying.Visibility = See.If(privacy.Keep != known.Keep);
        }
        if (Saved.Visibility == Visibility.Collapsed && privacy.Saved) Kept.Tell(Words.Done);
        Saved.Visibility = See.If(privacy.Saved);
        // La même erreur ne se lit pas deux fois à voix haute.
        var refused = privacy.Failure is { } failure ? Words.Error(failure) : null;
        if (Refused.Text != refused) Refused.Text = refused;
        Rereading.Visibility = See.If(privacy.Known == null && privacy.Failure != null);
        Room.Text = privacy.Storage is { } storage ? Words.StorageUse(Words.Size(storage.Used), Words.Size(storage.Limit)) : "";
        Room.Visibility = See.Any(Room.Text);
    }

    private async void Choose(object sender, RoutedEventArgs change) => await privacy.Show(Presence.IsChecked == true);

    private async void Apply()
    {
        // Un autre appareil a pu la changer : sans le savoir, on ne dirait pas ce qui va disparaître.
        var error = await privacy.Check();
        if (error == null && privacy is { Shortens: true, Keep: { } chosen })
        {
            // Après la question, le clavier revient d'où il venait, et ce bouton n'y sera plus.
            Kept.Enter();
            await Confirm.Ask(
                this, Words.ShortenTitle(Dates.Duration(chosen)), Words.ShortenText, Words.Cancel,
                new Answer(Words.ShortenAction, Danger: true, privacy.Apply));
            return;
        }
        error ??= await privacy.Apply();
        if (error != null) Refused.Text = Words.Error(error);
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
