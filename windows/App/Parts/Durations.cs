using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Messagerie.Parts;

/// <summary>Choisir une durée, ou aucune.</summary>
public sealed partial class Durations : UserControl
{
    private readonly RadioButtons list = new();
    private uint?[] all = [];

    /// <summary>L'app coche elle-même : ce n'est pas un choix.</summary>
    private bool filling;

    public Durations()
    {
        IsTabStop = false;
        Content = list;
        list.SelectionChanged += (_, _) =>
        {
            if (!filling && list.SelectedIndex >= 0) Chosen?.Invoke();
        };
    }

    public event Action? Chosen;

    public uint? Value => list.SelectedIndex < 0 ? null : all[list.SelectedIndex];

    /// <summary>Le clavier va sur la durée cochée.</summary>
    public void Enter() => (list.ContainerFromIndex(list.SelectedIndex) as Control)?.Focus(FocusState.Programmatic);

    /// <param name="none">Ce qui est écrit pour « aucune ».</param>
    /// <param name="value">Celle qui est cochée. Une autre app a pu en choisir une qu'on ne propose pas.</param>
    public void Fill(string none, uint[] choices, uint? value)
    {
        filling = true;
        uint?[] now = [null, .. value is { } other && !choices.Contains(other) ? [other] : Array.Empty<uint>(), .. choices];
        if (!now.SequenceEqual(all))
        {
            all = now;
            list.ItemsSource = all.Select(one => one is { } seconds ? Dates.Duration(seconds) : none).ToArray();
        }
        list.SelectedIndex = Array.IndexOf(all, value);
        filling = false;
    }
}
