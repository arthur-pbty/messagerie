using System.Collections.ObjectModel;
using System.Collections.Specialized;

namespace Messagerie.Tests;

public class ListsTest
{
    private sealed class Letter(string key, string value) : Row<string>(key, value);

    private static string Told(IEnumerable<Letter> rows) => string.Concat(rows.Select(row => row.Value));

    private static void Settle(ObservableCollection<Letter> shown, string now) =>
        Lists.Settle(shown, [.. now.Select(one => one.ToString())], one => one.ToLowerInvariant(), (key, value) => new(key, value));

    [Fact]
    public void ReachesEveryOrder()
    {
        var shown = new ObservableCollection<Letter>();
        foreach (var now in new[] { "abc", "cab", "", "abcd", "bd", "xbyd", "dyxb", "dyxbza" })
        {
            Settle(shown, now);
            Assert.Equal(now, Told(shown));
        }
    }

    [Fact]
    public void TouchesOnlyWhatChanged()
    {
        var shown = new ObservableCollection<Letter>();
        Settle(shown, "abc");
        var (b, changes) = (shown[1], new List<NotifyCollectionChangedAction>());
        shown.CollectionChanged += (_, change) => changes.Add(change.Action);
        Settle(shown, "aBc");
        Assert.Empty(changes);
        // La même ligne, avec sa nouvelle valeur : le clavier reste dessus.
        Assert.Same(b, shown[1]);
        Assert.Equal("B", b.Value);
        Settle(shown, "aBcd");
        Assert.Equal([NotifyCollectionChangedAction.Add], changes);
    }

    [Fact]
    public void AMessageAtTheTopMovesOnce()
    {
        var shown = new ObservableCollection<Letter>();
        Settle(shown, "abcde");
        var changes = new List<NotifyCollectionChangedAction>();
        shown.CollectionChanged += (_, change) => changes.Add(change.Action);
        Settle(shown, "eabcd");
        Assert.Equal([NotifyCollectionChangedAction.Move], changes);
    }
}
