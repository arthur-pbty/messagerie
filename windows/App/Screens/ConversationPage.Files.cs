using Messagerie.Native;
using Messagerie.Parts;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;

namespace Messagerie.Screens;

/// <summary>Les photos en grand, et ce qu'on dépose.</summary>
public sealed partial class ConversationPage
{
    /// <summary>Le message ouvert en grand : au retour, le clavier y revient.</summary>
    private string? viewed;

    private void View(object? sender, Balloon balloon)
    {
        Writes.Put();
        viewed = balloon.Shown.Key;
        session.Go(new Screen.Viewer(id, balloon.Message));
    }

    /// <summary>De retour de la photo. `false` : il n'y a rien à reprendre.</summary>
    private bool Resume()
    {
        var row = Balloons.FirstOrDefault(one => one.Key == viewed);
        viewed = null;
        return row != null && List.ContainerFromItem(row) is ListViewItem line && line.Focus(FocusState.Programmatic);
    }

    /// <summary>Le message ouvert en grand, ou écouté, vient de disparaître : sa photo ou sa voix aussi.</summary>
    private void Leave()
    {
        if (Listening.In(id) is { } heard && !Has(heard)) Listening.Stop(id);
        if (session.Screens[^1] is not Screen.Viewer { Message.Id: var open } viewer || viewer.Id != id) return;
        if (!Has(open)) session.Back();
    }

    private bool Has(string file) => discussion.Messages.Any(one => one.Message.Id == file && one.Message.Content is Content.File);

    /// <summary>Des fichiers tirés d'une autre fenêtre, sur toute la discussion.</summary>
    private void Accept()
    {
        AllowDrop = true;
        // Le champ du texte garderait pour lui ce qu'il ne sait pas prendre.
        AddHandler(DragOverEvent, new DragEventHandler(Hover), handledEventsToo: true);
        AddHandler(DropEvent, new DragEventHandler(Dropped), handledEventsToo: true);
        DragLeave += (_, _) => Veil.Visibility = Visibility.Collapsed;
    }

    private bool Takes(DragEventArgs drag) => Writes.Visibility == Visibility.Visible && !Question.IsOpen && Clipped.Has(drag.DataView);

    private void Hover(object sender, DragEventArgs drag)
    {
        if (!Takes(drag)) return;
        drag.Handled = true;
        drag.AcceptedOperation = DataPackageOperation.Copy;
        drag.DragUIOverride.IsCaptionVisible = drag.DragUIOverride.IsGlyphVisible = false;
        Veil.Visibility = Visibility.Visible;
    }

    private async void Dropped(object sender, DragEventArgs drag)
    {
        Veil.Visibility = Visibility.Collapsed;
        if (!Takes(drag)) return;
        drag.Handled = true;
        var wait = drag.GetDeferral();
        try
        {
            var (files, folder) = await Clipped.Files(drag.DataView);
            if (files.Count > 0) Writes.Take(files);
            if (folder) Writes.Object(Words.FolderRefused);
        }
        // L'autre app a repris ce qu'elle donnait.
        catch (Exception)
        {
            Writes.Object(Words.FileUnreadable);
        }
        finally
        {
            wait.Complete();
        }
    }
}
