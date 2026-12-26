using Messagerie.Parts;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Screens;

public sealed partial class UnavailablePage : UserControl, IEntered
{
    public UnavailablePage() => InitializeComponent();

    public void Enter() => Sheet.Enter();

    private string Advice(bool unreadable) => unreadable ? Words.UnreadableAdvice : Words.UnavailableAdvice;

    private void Again() => App.Session.Open();

    private async void StartOver() => await Confirm.Ask(
        this, Words.StartOverTitle, Words.StartOverText, Words.Cancel,
        new Answer(Words.StartOverAction, Danger: true, App.Session.StartOver));
}
