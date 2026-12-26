using System.Collections.ObjectModel;

namespace Messagerie;

/// <summary>Une ligne à l'écran. Elle reste la même quand ce qu'elle montre change.</summary>
public abstract class Row<T>(string key, T value) : Observable
{
    public string Key => key;

    public T Value
    {
        get;
        set => Set(ref field, value);
    } = value;
}

public static class Lists
{
    /// <summary>
    /// Amène ces lignes à montrer `now`, en touchant le moins possible : le clavier et le
    /// défilement restent où ils sont.
    /// </summary>
    public static void Settle<TRow, T>(
        ObservableCollection<TRow> shown, IReadOnlyList<T> now, Func<T, string> keyOf, Func<string, T, TRow> make)
        where TRow : Row<T>
    {
        var keys = now.Select(keyOf).ToHashSet();
        for (var i = shown.Count - 1; i >= 0; i--)
        {
            if (!keys.Contains(shown[i].Key)) shown.RemoveAt(i);
        }
        for (var i = 0; i < now.Count; i++)
        {
            var key = keyOf(now[i]);
            var at = i;
            while (at < shown.Count && shown[at].Key != key) at++;
            if (at == shown.Count) shown.Insert(i, make(key, now[i]));
            else
            {
                if (at != i) shown.Move(at, i);
                shown[i].Value = now[i];
            }
        }
    }
}
