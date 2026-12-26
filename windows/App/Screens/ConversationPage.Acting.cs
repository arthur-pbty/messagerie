using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using VirtualKey = Windows.System.VirtualKey;

namespace Messagerie.Screens;

/// <summary>Ce qu'on fait d'un message.</summary>
public sealed partial class ConversationPage
{
    private void Press(object sender, KeyRoutedEventArgs press)
    {
        switch (press.Key)
        {
            // Arrête d'abord de répondre ou de modifier.
            case VirtualKey.Escape when Writes.Stop():
                press.Handled = true;
                break;
            case VirtualKey.Enter when press.OriginalSource is ListViewItem { ContentTemplateRoot: BalloonView view }:
                press.Handled = true;
                view.Act();
                break;
        }
    }

    /// <summary>Clic droit, touche Menu, Maj + F10, ou appui long.</summary>
    private void Ask(UIElement sender, ContextRequestedEventArgs asked)
    {
        if (Over(asked.OriginalSource as DependencyObject) is not { } view) return;
        asked.Handled = true;
        Open(view, asked.TryGetPosition(view.Place, out var where) ? where : null);
    }

    private static BalloonView? Over(DependencyObject? inside)
    {
        for (; inside != null; inside = VisualTreeHelper.GetParent(inside))
        {
            if (inside is BalloonView view) return view;
            if (inside is ListViewItem line) return line.ContentTemplateRoot as BalloonView;
        }
        return null;
    }

    private void Asked(object? sender, Point? where) => Open((BalloonView)sender!, where);

    private void Open(BalloonView view, Point? where)
    {
        if (view.Balloon is not { } balloon) return;
        var can = balloon.Deeds();
        if (can == Deeds.None) return;
        var message = balloon.Message;
        var menu = new Choices();
        if (can.HasFlag(Deeds.Answer))
        {
            var mine = balloon.Marks.FirstOrDefault(one => one.Mine)?.Emoji;
            menu.AddEmojis(mine, emoji => React(message, emoji == mine ? null : emoji), () => OtherEmoji(message));
            menu.Add(Words.Reply, () => Writes.Reply(message));
        }
        if (can.HasFlag(Deeds.Copy)) menu.AddCopy(view.Selected is { Length: > 0 } part ? part : message.Text);
        if (can.HasFlag(Deeds.Save) && balloon.Shelf is { } shelf) menu.Add(Words.Save, () => Downloads.Save(shelf));
        if (can.HasFlag(Deeds.Edit)) menu.Add(Words.Edit, () => Writes.Edit(message));
        menu.Add(Words.Delete, () => Delete(message, can.HasFlag(Deeds.DeleteForAll)), danger: true);
        menu.Open(view.Place, where);
    }

    private async void React(Message message, string? emoji) => Writes.Tell(await composer.React(message, emoji));

    /// <summary>Toucher sa réaction la retire, toucher celle de l'ami la reprend.</summary>
    private void Marked(object? sender, Mark mark) =>
        React(((BalloonView)sender!).Balloon!.Message, mark.Mine ? null : mark.Emoji);

    private async void OtherEmoji(Message message)
    {
        var typed = new Field { Label = Words.Emoji, Hint = Words.EmojiHint };
        var question = new Question(this, Words.OtherEmoji, typed);
        question.Leaves(Words.Cancel, "PlainButton");
        string? refused = null;
        typed.Changed += () =>
        {
            // Windows prévient en retard : ce texte vient peut-être d'être refusé.
            if (typed.Text == refused) return;
            (typed.Error, refused) = (null, null);
            var emoji = typed.Text.Trim();
            if (Emojis.IsOne(emoji)) question.Close(() => React(message, emoji));
        };
        typed.Entered += () => (typed.Error, refused) = (Words.NotEmoji, typed.Text);
        await question.Show(typed.Enter);
    }

    private async void Delete(Message message, bool forAll)
    {
        if (Now is not { } now) return;
        var name = now.ShownName();
        var said = forAll ? $"{Words.ForMeUse(name)}\n\n{Words.ForAllUse(name)}" : Words.ForMeUse(name);
        var forMe = new Answer(Words.ForMe, Danger: true, () => composer.DeleteForMe(message));
        // Se voit tout de suite, et se défait si ça échoue.
        var everywhere = new Answer(Words.ForAll, Danger: true, () =>
        {
            DeleteForAll(message);
            return Task.FromResult<string?>(null);
        });
        await Confirm.Ask(this, Words.DeleteMessageTitle, said, Words.Cancel, forAll ? [everywhere, forMe] : [forMe]);
        Hold();
    }

    private async void DeleteForAll(Message message) => Writes.Tell(await composer.DeleteForAll(message));

    private async void Discard(object? sender, Balloon balloon)
    {
        Writes.Tell(await composer.Discard(balloon.Shown));
        // Son texte est revenu : on le reprend là. Sinon, Windows donne le clavier au bouton d'à côté.
        if (!gone) Enter();
    }

    private async void TryAgain(object? sender, Balloon balloon) => Writes.Tell(await composer.Retry(balloon.Shown.Outgoing!));

    /// <summary>Le message qui avait le clavier n'est plus là.</summary>
    private void Hold()
    {
        if (!gone && !See.IsHeld(this)) Enter();
    }

    /// <summary>Montre le message cité, quitte à lire les pages d'avant.</summary>
    private async void Follow(object? sender, string message)
    {
        if (!await discussion.Reach(message) || gone) return;
        Show();
        if (Balloons.FirstOrDefault(one => one.Value.Message.Id == message) is not { } row) return;
        List.ScrollIntoView(row, ScrollIntoViewAlignment.Leading);
        List.UpdateLayout();
        if (List.ContainerFromItem(row) is not ListViewItem { ContentTemplateRoot: BalloonView view } line) return;
        line.Focus(FocusState.Programmatic);
        view.Flash();
    }
}
