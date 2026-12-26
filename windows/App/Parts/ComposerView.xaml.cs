using System.ComponentModel;
using Messagerie.Native;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.ApplicationModel.DataTransfer;
using Windows.UI.Core;
using VirtualKey = Windows.System.VirtualKey;

namespace Messagerie.Parts;

/// <summary>Écrire à un ami, ou changer un message déjà envoyé.</summary>
public sealed partial class ComposerView : UserControl
{
    private readonly Session session = App.Session;
    private string id = "";
    private string friend = "";
    private Discussion discussion = null!;
    private Composer composer = null!;
    private Writing writing = new();

    /// <summary>Un message déjà envoyé, en train de changer. Ce qui était commencé attend.</summary>
    private Message? editing;

    /// <summary>Un message vocal, à la place du champ.</summary>
    private Recorder? recorder;

    /// <summary>Le micro s'ouvre, tant que cette demande est là.</summary>
    private object? opening;
    private bool gone;

    public ComposerView()
    {
        InitializeComponent();
        Entry.GotFocus += (_, _) => Look();
        Entry.LostFocus += (_, _) => Look();
        // Un autre écran a pris la place.
        Unloaded += (_, _) =>
        {
            if (!IsLoaded) Put();
        };
    }

    public Composer Open(string conversation, Discussion open)
    {
        (id, discussion, writing) = (conversation, open, session.Draft(conversation));
        composer = new(session, open, conversation);
        Fill(writing.Text);
        writing.PropertyChanged += Changed;
        // La fenêtre se ferme peut-être.
        App.Window.WatchedChanged += Note;
        discussion.PropertyChanged += Found;
        Show();
        discussion.Answers(writing.ReplyTo);
        return composer;
    }

    /// <summary>La page se ferme.</summary>
    public void Close()
    {
        Put();
        gone = true;
        writing.PropertyChanged -= Changed;
        App.Window.WatchedChanged -= Note;
        discussion.PropertyChanged -= Found;
        Chosen.Show([], false);
    }

    public void Enter()
    {
        if (recorder != null) Recording.Enter();
        else Entry.Focus(FocusState.Programmatic);
    }

    /// <summary>Ce qui a changé chez l'ami, ou dans les réglages de la discussion.</summary>
    public void Introduce(Conversation now)
    {
        friend = now.ShownName();
        Planned.Content = Words.ScheduledCount((int)now.Scheduled);
        Planned.Visibility = See.If(now.Scheduled > 0);
        Vanishing.Text = now.Lasts is { } lasts ? Words.Vanishing(Dates.Duration(lasts)) : "";
        Vanishing.Visibility = See.If(now.Lasts != null);
        // On ne lui parle plus.
        if (!now.AreFriends()) Put();
        Show();
    }

    /// <summary>Le micro est libre.</summary>
    public bool Listens
    {
        set => Talking.IsEnabled = value;
    }

    /// <summary>Montre pourquoi ça n'a pas marché, ou rien.</summary>
    public void Tell(string? code)
    {
        if (gone && code != null) session.Notice = Words.Error(code);
        else Object(code == null ? null : Words.Error(code));
        Allowing.Visibility = See.If(code == "microphone_refused");
    }

    public void Reply(Message message)
    {
        Quit();
        writing.ReplyTo = message.Id;
        Enter();
    }

    public void Edit(Message message) => Edit(message, message.Text);

    private void Edit(Message message, string text)
    {
        Put();
        editing = message;
        Fill(text);
        Show();
        Enter();
    }

    /// <summary>N'enregistre plus, ne répond plus, ou ne modifie plus. `false` : il n'y avait rien à arrêter.</summary>
    public bool Stop()
    {
        if (opening != null)
        {
            opening = null;
            return true;
        }
        if (recorder == null) return Quit();
        Forget();
        return true;
    }

    private bool Quit()
    {
        if (editing != null)
        {
            editing = null;
            Fill(writing.Text);
            Show();
            return true;
        }
        if (writing.ReplyTo == null) return false;
        writing.ReplyTo = null;
        return true;
    }

    private void GiveUp()
    {
        Quit();
        Enter();
    }

    private void Show()
    {
        var replyTo = editing == null ? writing.ReplyTo : null;
        var quoted = replyTo == null ? null : discussion.Quoted(replyTo);
        About.Visibility = See.If(editing != null || replyTo != null);
        Doing.Text = editing != null ? Words.Editing : Words.Replying(quoted?.FromMe == true ? null : friend);
        Citing.Text = quoted == null ? "" : Words.Summary(quoted);
        Citing.Visibility = See.If(editing == null);
        var stop = editing != null ? Words.StopEditing : Words.StopReplying;
        AutomationProperties.SetName(Stopping, stop);
        ToolTipService.SetToolTip(Stopping, stop);
        Attach.Visibility = See.If(editing == null);
        Chosen.Visibility = See.If(editing == null);
        Chosen.Show(writing.Chosen, writing.Leaving);
        Sending.Content = editing != null ? Words.FriendSave : Words.Send;
        Sending.IsEnabled = editing != null || !writing.Leaving;
        // Rien à envoyer : on peut le dire.
        var silent = editing == null && writing.IsEmpty;
        Sending.Visibility = See.Not(silent);
        Talking.Visibility = See.If(silent);
        Line.Visibility = See.If(recorder == null);
    }

    private void Changed(object? sender, PropertyChangedEventArgs change)
    {
        if (change.PropertyName == nameof(Writing.ReplyTo)) discussion.Answers(writing.ReplyTo);
        // Un message qui n'est pas parti a rendu son texte, peut-être à une page fermée depuis.
        if (editing == null && writing.Text != Written) Fill(writing.Text);
        Show();
    }

    /// <summary>Le message auquel on répond a pu être trouvé.</summary>
    private void Found(object? sender, PropertyChangedEventArgs change)
    {
        if (writing.ReplyTo != null) Show();
    }

    private void Fill(string text)
    {
        Entry.Text = text;
        Entry.SelectionStart = Entry.Text.Length;
    }

    private void Look()
    {
        var here = Entry.FocusState != FocusState.Unfocused;
        Frame.BorderBrush = App.Of<Brush>(here ? "Action" : "Line");
        Frame.BorderThickness = new(here ? 3 : 2);
        Frame.Margin = new(here ? -1 : 0);
    }

    private void Type(object sender, TextChangedEventArgs change) => Note();

    /// <summary>Garde ce qui est écrit. Windows prévient en retard : avant d'envoyer, on le demande.</summary>
    private void Note()
    {
        if (editing != null || writing.Text == Written) return;
        writing.Text = Written;
        if (Written.Length > 0) session.Wrote(id);
    }

    /// <summary>Windows sépare les lignes à sa façon.</summary>
    private string Written => Entry.Text.ReplaceLineEndings("\n");

    /// <summary>Entrée envoie, Maj + Entrée va à la ligne.</summary>
    private void Press(object sender, KeyRoutedEventArgs press)
    {
        if (press.Key == VirtualKey.V && IsDown(VirtualKey.Control) && !IsDown(VirtualKey.Menu) && Clipped.HasFiles())
        {
            press.Handled = true;
            Paste();
            return;
        }
        if (press.Key != VirtualKey.Enter) return;
        if (IsDown(VirtualKey.Shift)) return;
        press.Handled = true;
        Send();
    }

    private static bool IsDown(VirtualKey key) =>
        InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(CoreVirtualKeyStates.Down);

    private async void Paste() => await Take(Clipboard.GetContent);

    /// <summary>Joint ce qui est collé ou déposé.</summary>
    internal async Task Take(Func<DataPackageView> given)
    {
        try
        {
            var (files, folder) = await Clipped.Files(given());
            if (files.Count > 0) Take(files);
            if (folder) Object(Words.FolderRefused);
            else if (files.Count == 0) Object(Words.FileUnreadable);
        }
        // Le fichier n'est plus là, ou l'autre programme a repris ce qu'il donnait.
        catch (Exception)
        {
            Object(Words.FileUnreadable);
        }
    }

    private async void Send()
    {
        Enter();
        if (editing is { } message)
        {
            Save(message, Written.Trim());
            return;
        }
        Note();
        if (writing.IsEmpty) return;
        Object(null);
        Tell(await composer.Send());
    }

    private async void Talk()
    {
        if (opening != null || recorder != null) return;
        var mine = opening = new();
        Object(null);
        var (made, error) = await Recorder.Start();
        if (opening != mine)
        {
            made?.Close();
            return;
        }
        opening = null;
        Tell(error);
        Listen(made);
    }

    /// <param name="now">`null` : le champ revient.</param>
    private void Listen(Recorder? now)
    {
        recorder = now;
        Recording.Show(now);
        Show();
        // Au clavier, on n'est plus nulle part.
        Enter();
    }

    /// <summary>Jette ce qui a été dit.</summary>
    private void Forget()
    {
        recorder?.Close();
        Listen(null);
    }

    private async void Speak()
    {
        if (Taken() is not { } voice) return;
        Listen(null);
        Object(null);
        Tell(await composer.Speak(voice));
    }

    /// <summary>La personne fait autre chose : ce qu'elle a dit attend avec le reste.</summary>
    public void Put()
    {
        opening = null;
        if (recorder == null) return;
        var voice = Taken();
        recorder = null;
        Recording.Show(null);
        if (voice != null) writing.Chosen = [voice, .. writing.Chosen];
        Show();
    }

    /// <summary>Ce qui a été dit, prêt à partir. `null` : presque rien.</summary>
    private Chosen? Taken()
    {
        if (recorder is not { } now) return null;
        now.Close();
        return now.Seconds < Messagerie.Voice.Shortest ? null : new(Words.VoiceRecord, session, now.Keep);
    }

    private async void Allow() => await Windows.System.Launcher.LaunchUriAsync(new("ms-settings:privacy-microphone"));

    private async void Save(Message message, string text)
    {
        if (text.Length == 0) return;
        Quit();
        Object(null);
        if (text == message.Text) return;
        var error = await composer.Edit(message, text);
        // La modification revient, si la personne n'en a pas commencé une autre.
        if (error != null && !gone && editing == null) Edit(message, text);
        Tell(error);
    }

    private void PickPictures() => Pick(pictures: true);

    private void PickFiles() => Pick(pictures: false);

    private async void Pick(bool pictures)
    {
        var picked = await Given.Pick(pictures);
        if (picked.Length > 0) Take(picked, asIs: !pictures);
    }

    /// <summary>Joint ces fichiers, choisis, collés ou déposés.</summary>
    /// <param name="asIs">Sans alléger les photos.</param>
    internal void Take(IReadOnlyList<Given> all, bool asIs = false)
    {
        // L'ami a pu nous retirer pendant le choix.
        if (gone) return;
        if (editing != null) Quit();
        Object(null);
        foreach (var one in all)
        {
            if (writing.Add(() => new(one.Name, session, engine => one.Prepare(engine, asIs)))) continue;
            Tell("too_many_files");
            break;
        }
        Enter();
    }

    /// <summary>Dit pourquoi cela ne peut pas être joint. `null` : plus rien à dire.</summary>
    public void Object(string? why)
    {
        Trouble.Text = why;
        Allowing.Visibility = Visibility.Collapsed;
    }

    private void Remove(Chosen one)
    {
        writing.Remove(one);
        Enter();
    }

    private void Refuse(Chosen one)
    {
        if (gone || !writing.Chosen.Contains(one)) return;
        writing.Remove(one);
        Tell(one.Failure);
    }

    private void Plans()
    {
        Put();
        session.Go(new Screen.Scheduled(id));
    }

    private async void Plan()
    {
        Note();
        if (writing.IsEmpty)
        {
            Object(Words.ScheduleNoMessage);
            return;
        }
        Object(null);
        await Schedule.Ask(this, null, (at, _) => composer.Schedule(at));
    }
}
