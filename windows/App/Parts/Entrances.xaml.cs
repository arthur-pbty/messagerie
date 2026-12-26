using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Créer un compte, ou ouvrir le sien.</summary>
public sealed partial class Entrances : UserControl
{
    public Entrances() => InitializeComponent();

    private void SignUp() => App.Session.Go(new Screen.SignUp());

    private void Login() => App.Session.Go(new Screen.Login());
}
