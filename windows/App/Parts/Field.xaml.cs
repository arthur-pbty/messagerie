using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Messagerie.Parts;

public sealed partial class Field : UserControl
{
    public Field()
    {
        InitializeComponent();
        Eye.Content = Words.PasswordShow;
        AutomationProperties.SetName(Eye, Words.PasswordShowName);
        Loaded += (_, _) => Look();
        Written.TextChanged += (_, _) => Changed?.Invoke();
    }

    /// <summary>La touche Entrée.</summary>
    public event Action? Entered;

    /// <summary>Le texte a changé.</summary>
    public event Action? Changed;

    /// <summary>Le clavier va dans le champ.</summary>
    public void Enter() => Input.Focus(FocusState.Programmatic);

    private Control Input => Secret ? Hidden : Written;

    public string Label
    {
        get => Named.Text;
        set
        {
            Named.Text = value;
            AutomationProperties.SetName(Written, value);
            AutomationProperties.SetName(Hidden, value);
        }
    }

    public string? Hint
    {
        get => Hinted.Text;
        set
        {
            Hinted.Text = value ?? "";
            Hinted.Visibility = string.IsNullOrEmpty(value) ? Visibility.Collapsed : Visibility.Visible;
            Help();
        }
    }

    /// <summary>Ce qui n'allait pas. Le clavier revient ici.</summary>
    public string? Error
    {
        get;
        set
        {
            // `x:Bind` donne un texte vide là où il n'y a rien.
            field = string.IsNullOrEmpty(value) ? null : value;
            Trouble.Text = field;
            Help();
            Look();
            if (field != null) Input.Focus(FocusState.Programmatic);
        }
    }

    /// <summary>Un mot de passe : caché, avec un bouton pour le relire.</summary>
    public bool Secret
    {
        get;
        set
        {
            field = value;
            Hidden.Visibility = Eye.Visibility = value ? Visibility.Visible : Visibility.Collapsed;
            Written.Visibility = value ? Visibility.Collapsed : Visibility.Visible;
        }
    }

    /// <summary>Plusieurs lignes : Entrée va à la ligne.</summary>
    public bool Tall
    {
        get => Written.AcceptsReturn;
        set
        {
            Written.AcceptsReturn = value;
            Written.TextWrapping = value ? TextWrapping.Wrap : TextWrapping.NoWrap;
            Written.MaxHeight = value ? 150 : double.PositiveInfinity;
        }
    }

    public bool ReadOnly
    {
        get => Written.IsReadOnly;
        set
        {
            Written.IsReadOnly = value;
            Look();
        }
    }

    /// <summary>Un ID ou un code : en majuscules, et Windows ne propose rien.</summary>
    public bool Capitals
    {
        get => Written.CharacterCasing == CharacterCasing.Upper;
        set
        {
            Written.CharacterCasing = value ? CharacterCasing.Upper : CharacterCasing.Normal;
            Written.IsTextPredictionEnabled = !value;
        }
    }

    public string Text
    {
        get => Secret ? Hidden.Password : Written.Text;
        set
        {
            if (Secret) Hidden.Password = value;
            else Written.Text = value;
        }
    }

    /// <summary>Lue après le nom du champ.</summary>
    private void Help()
    {
        var help = Error ?? Hinted.Text;
        AutomationProperties.SetHelpText(Written, help);
        AutomationProperties.SetHelpText(Hidden, help);
    }

    private void Look()
    {
        var here = Input.FocusState != FocusState.Unfocused;
        var state = Error != null ? here ? "WrongFocused" : "Wrong" : here ? "Focused" : ReadOnly ? "Fixed" : "Resting";
        VisualStateManager.GoToState(this, state, useTransitions: false);
    }

    private void Move(object sender, RoutedEventArgs change) => Look();

    private void Press(object sender, KeyRoutedEventArgs press)
    {
        if (press.Key != VirtualKey.Enter || Tall) return;
        press.Handled = true;
        Entered?.Invoke();
    }

    private void Reveal(object sender, RoutedEventArgs click)
    {
        var shown = Hidden.PasswordRevealMode == PasswordRevealMode.Visible;
        Hidden.PasswordRevealMode = shown ? PasswordRevealMode.Hidden : PasswordRevealMode.Visible;
        Eye.Content = shown ? Words.PasswordShow : Words.PasswordHide;
        AutomationProperties.SetName(Eye, shown ? Words.PasswordShowName : Words.PasswordHideName);
    }
}
