using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace Messagerie.Parts;

/// <summary>Un écran qui prend le clavier quand il s'ouvre.</summary>
internal interface IEntered
{
    void Enter();
}

/// <summary>Un écran fait d'une page : son titre, et ce qu'il y a dessous. Son dessin est dans Theme.xaml.</summary>
public sealed partial class Sheet : ContentControl
{
    public static readonly DependencyProperty TitleProperty =
        DependencyProperty.Register(nameof(Title), typeof(string), typeof(Sheet), new(""));

    public string Title
    {
        get => (string)GetValue(TitleProperty);
        set => SetValue(TitleProperty, value);
    }

    /// <summary>Avec une flèche pour revenir.</summary>
    public bool Returns { get; set; }

    /// <summary>Une page à lire, pas à remplir : le clavier part de la flèche, et la page du haut.</summary>
    public bool Reads { get; set; }

    private ContentPresenter? inside;
    private Button? back;

    protected override void OnApplyTemplate()
    {
        base.OnApplyTemplate();
        inside = (ContentPresenter)GetTemplateChild("Inside");
        if (!Returns) return;
        back = (Button)GetTemplateChild("Back");
        back.Visibility = Visibility.Visible;
        // Son contenu n'est qu'un dessin.
        back.Content = Words.Back;
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(back, Words.Back);
        back.Click += (_, _) => App.Session.Back();
    }

    /// <summary>Ce qui avait le clavier n'est peut-être plus là : il revient au début de la page.</summary>
    public void Hold() => DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
    {
        if (!See.IsHeld(this)) back?.Focus(FocusState.Programmatic);
    });

    /// <summary>Le clavier va au premier champ ou bouton de la page, après la flèche.</summary>
    public void Enter()
    {
        var first = Reads ? back : inside == null ? null : FocusManager.FindFirstFocusableElement(inside) as Control;
        first?.Focus(FocusState.Programmatic);
    }
}
