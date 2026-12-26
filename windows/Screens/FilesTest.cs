using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.CompilerServices;
using System.Text;
using System.Windows.Forms;
using FlaUI.Core.Input;
using FlaUI.Core.WindowsAPI;
using Messagerie.Native;
using Messagerie.Tests;
using File = System.IO.File;
using ImageFormat = System.Drawing.Imaging.ImageFormat;
using Message = Messagerie.Native.Message;

namespace Messagerie.Screens;

/// <summary>Photos, vidéos et fichiers.</summary>
public sealed class FilesTest : IDisposable
{
    private readonly string dir = Directory.CreateTempSubdirectory("messagerie-fichiers-").FullName;

    public void Dispose() => Directory.Delete(dir, recursive: true);

    private string Made(string name, byte[] bytes)
    {
        var path = Path.Combine(dir, name);
        File.WriteAllBytes(path, bytes);
        return path;
    }

    internal static byte[] Asset(string name) => File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "Assets", name));

    /// <summary>Rouge à gauche, bleue à droite.</summary>
    private static Bitmap Halves(int width, int height, Color left, Color right)
    {
        var image = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        using var on = Graphics.FromImage(image);
        on.Clear(right);
        on.CompositingMode = System.Drawing.Drawing2D.CompositingMode.SourceCopy;
        using var brush = new SolidBrush(left);
        on.FillRectangle(brush, 0, 0, width / 2, height);
        return image;
    }

    private static byte[] Bytes(Image image, ImageFormat format)
    {
        using var stream = new MemoryStream();
        image.Save(stream, format);
        return stream.ToArray();
    }

    /// <summary>Une image animée : `side` points de côté pour l'écran, puis pour chaque image. Un seul est dessiné.</summary>
    private static byte[] Moving(params ushort[] sides)
    {
        using var made = new MemoryStream();
        using var write = new BinaryWriter(made);
        write.Write("GIF89a"u8);
        write.Write(sides[0]);
        write.Write(sides[0]);
        write.Write([0x80, 0, 0, 255, 0, 0, 0, 0, 255]);
        foreach (var side in sides[1..])
        {
            // Un dixième de seconde.
            write.Write([0x21, 0xF9, 4, 0, 10, 0, 0, 0, 0x2C, 0, 0, 0, 0]);
            write.Write(side);
            write.Write(side);
            write.Write([0, 2, 2, 0x44, 1, 0]);
        }
        write.Write((byte)0x3B);
        return made.ToArray();
    }

    private static byte[] Photo(int width = 400, int height = 300)
    {
        using var image = Halves(width, height, Color.Red, Color.Blue);
        return Bytes(image, ImageFormat.Jpeg);
    }

    /// <summary>Prise de côté, avec son lieu, comme par un téléphone.</summary>
    private static byte[] Turned()
    {
        using var image = Halves(3_000, 2_000, Color.Red, Color.Blue);
        void Note(int id, short type, byte[] value)
        {
            var one = (PropertyItem)RuntimeHelpers.GetUninitializedObject(typeof(PropertyItem));
            (one.Id, one.Type, one.Len, one.Value) = (id, type, value.Length, value);
            image.SetPropertyItem(one);
        }
        Note(0x0112, 3, [6, 0]);
        Note(0x0001, 2, "N\0"u8.ToArray());
        Note(0x0002, 5, [.. new[] { 48, 1, 51, 1, 0, 1 }.SelectMany(BitConverter.GetBytes)]);
        Note(0x010F, 2, "TelephoneDeLea\0"u8.ToArray());
        var bytes = Bytes(image, ImageFormat.Jpeg);
        Assert.Contains("TelephoneDeLea", Encoding.Latin1.GetString(bytes));
        return bytes;
    }

    private static bool Near(Color seen, Color wanted) =>
        Math.Abs(seen.R - wanted.R) < 60 && Math.Abs(seen.G - wanted.G) < 60 && Math.Abs(seen.B - wanted.B) < 60;

    /// <summary>Le fichier de ce rang dans la discussion de Paul, et son contenu.</summary>
    private static async Task<(Message Message, Native.File File, byte[] Bytes)> Received(Computer friend, Discussion his, int place)
    {
        var id = friend.Id();
        Message[] All() => [.. his.Messages.Select(one => one.Message).Where(one => one.Seq != null && one.Content is Content.File)];
        friend.Until($"le fichier {place}", _ => All().Length > place);
        var message = friend.Get(_ => All()[place]);
        var shelved = friend.Get(session => new Shelved(session, id, message));
        Assert.True(await friend.Do(_ => shelved.Load()), friend.Get(_ => shelved.Failure));
        using var contents = friend.Get(_ => shelved.Open())!;
        var all = new MemoryStream();
        await new SealedStream(contents).CopyToAsync(all, TestContext.Current.CancellationToken);
        return (message, shelved.File, all.ToArray());
    }

    /// <summary>Paul envoie ce fichier, avec ce qu'il veut en dire.</summary>
    internal static async Task Sends(Computer friend, Composer answers, string name, FileKind kind, byte[] bytes, string text = "")
    {
        var id = friend.Id();
        friend.Do(session =>
        {
            var draft = session.Draft(id);
            draft.Add(() => new Chosen(name, session, async engine => new(await Chosen.Keep(engine, name, kind, new MemoryStream(bytes)))));
            draft.Text = text;
        });
        Assert.Null(await friend.Do(_ => answers.Send()));
    }

    internal static FileKind.Image Picture(uint width, uint height, Native.ImageFormat format = Native.ImageFormat.Jpeg, string preview = "") =>
        new(format, width, height, preview);

    [Fact]
    public async Task APhotoLeavesUprightAndWithoutItsPlace()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, _) = friend.Talk(friend.Id());
        desk.Attach(Words.AttachPictures, Made("tournée.jpg", Turned()));
        desk.See(Words.RemoveFile("tournée.jpg"));
        // Prête : elle se voit déjà.
        desk.Until("la vignette", () => Near(desk.Seen(desk.See("tournée.jpg"), 0.5, 0.2), Color.Red) ? desk : null);
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);
        Keyboard.Type("Regarde");
        desk.Picture("photo-choisie");
        Desk.Press(VirtualKeyShort.ENTER);

        var (message, file, bytes) = await Received(friend, his, 0);
        Assert.Equal(("Regarde", "photo.jpg"), (message.Text, file.Name));
        var kind = Assert.IsType<FileKind.Image>(file.Kind);
        Assert.Equal((Native.ImageFormat.Jpeg, 1_707u, 2_560u), (kind.Format, kind.Width, kind.Height));
        using var seen = new Bitmap(new MemoryStream(bytes));
        Assert.Equal((1_707, 2_560), (seen.Width, seen.Height));
        // Tournée d'un quart de tour : la gauche est en haut.
        Assert.True(Near(seen.GetPixel(800, 200), Color.Red) && Near(seen.GetPixel(800, 2_300), Color.Blue));
        Assert.DoesNotContain("TelephoneDeLea", Encoding.Latin1.GetString(bytes));
        Assert.DoesNotContain(seen.PropertyIdList, one => one is 0x0112 or 0x8825 or (> 0 and < 0x20));
        // L'aperçu : quelques couleurs, en JPEG.
        using var preview = new Bitmap(new MemoryStream(Convert.FromBase64String(
            kind.Preview.Replace('-', '+').Replace('_', '/').PadRight((kind.Preview.Length + 3) / 4 * 4, '='))));
        Assert.Equal((16, 24), (preview.Width, preview.Height));

        var photo = desk.Button(Words.FileOpen);
        desk.Until("la photo", () => Near(desk.Seen(photo, 0.5, 0.2), Color.Red) && Near(desk.Seen(photo, 0.5, 0.8), Color.Blue) ? desk : null);
        desk.Picture("photo-envoyee");
        desk.Click(Words.FileOpen);
        desk.See(Words.Save);
        desk.Picture("photo-ouverte");
        // Sombre jusque sous la pointe de l'enveloppe.
        Assert.Equal(desk.Seen(desk.Window, 0.02, 0.5), desk.Seen(desk.Window, 0.02, 0.095));
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.Gone(Words.Save);
        desk.See(Words.Card);
    }

    [Fact]
    public async Task EachFileStaysWhatItIs()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, _) = friend.Talk(friend.Id());
        using var clear = Halves(300, 200, Color.Transparent, Color.Blue);
        byte[] turned = Turned(), garbage = new byte[500];
        Array.Fill(garbage, (byte)1);
        desk.Attach(
            Words.AttachPictures, Made("dessin.png", Bytes(clear, ImageFormat.Png)), Made("drôle.gif", Asset("anime.gif")),
            Made("vacances.mp4", Asset("film.mp4")), Made("vieille.heic", garbage));
        desk.See(Words.UnreadablePhoto("vieille.heic"));
        desk.Picture("fichiers-choisis");
        desk.Click(Words.RemoveFile("vieille.heic"));
        desk.Gone(Words.UnreadablePhoto("vieille.heic"));
        // « Fichier » : tel quel, même une photo.
        desk.Attach(Words.AttachFiles, Made("originale.jpg", turned), Made("vide.bin", []));
        desk.See(Words.RemoveFile("vide.bin"));
        desk.Write(Words.Write, "Voilà");
        desk.Click(Words.Send);

        var (_, drawing, bytes) = await Received(friend, his, 0);
        using (var seen = new Bitmap(new MemoryStream(bytes)))
        {
            Assert.Equal(("photo.jpg", 300, 200), (drawing.Name, seen.Width, seen.Height));
            Assert.True(Near(seen.GetPixel(50, 100), Color.White) && Near(seen.GetPixel(250, 100), Color.Blue));
        }
        var (_, gif, moving) = await Received(friend, his, 1);
        Assert.Equal(("drôle.gif", Native.ImageFormat.Gif), (gif.Name, Assert.IsType<FileKind.Image>(gif.Kind).Format));
        Assert.Equal(Asset("anime.gif"), moving);
        var (_, film, frames) = await Received(friend, his, 2);
        var video = Assert.IsType<FileKind.Video>(film.Kind);
        Assert.Equal(("vacances.mp4", 160u, 120u), (film.Name, video.Width, video.Height));
        Assert.NotEmpty(video.Preview);
        Assert.Equal(Asset("film.mp4"), frames);
        var (_, original, same) = await Received(friend, his, 3);
        Assert.Equal(("originale.jpg", typeof(FileKind.Other)), (original.Name, original.Kind.GetType()));
        Assert.Equal(turned, same);
        Assert.Equal(0, (await Received(friend, his, 4)).File.Size);
        friend.Until("le texte, après", _ => his.Messages.Select(one => one.Message.Text).SequenceEqual(["", "", "", "", "", "Voilà"]));
        desk.Until("tout est parti", () => desk.Find(Words.Cancel) == null ? desk : null);
        desk.Picture("fichiers-envoyes");
    }

    [Fact]
    public async Task ReceivedFilesAreShownOrSaved()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (_, answers) = friend.Talk(friend.Id());
        await Sends(friend, answers, "photo.jpg", Picture(400, 300), Photo(), "La mer");
        var photo = desk.Button(Words.FileOpen);
        desk.Until("la photo", () => Near(desk.Seen(photo, 0.2, 0.5), Color.Red) && Near(desk.Seen(photo, 0.8, 0.5), Color.Blue) ? desk : null);
        desk.Picture("photo-recue");
        var saved = new List<string>();
        var downloads = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");
        string Kept(string name)
        {
            var path = Path.Combine(downloads, name);
            saved.Add(path);
            Assert.Contains("ZoneId=3", File.ReadAllText($"{path}:Zone.Identifier"));
            return path;
        }
        try
        {
            // Par son menu, ou ouverte.
            desk.Act("La mer", Words.Save);
            var told = desk.Until("où elle est", () => desk.Texts().FirstOrDefault(one => one.StartsWith("Enregistré dans", StringComparison.Ordinal)));
            Assert.Equal(Photo(), File.ReadAllBytes(Kept("photo.jpg")));
            desk.Click(Words.FileOpen);
            desk.Click(Words.Save);
            desk.Until("où elle est", () => File.Exists(Path.Combine(downloads, "photo (1).jpg")) ? desk : null);
            desk.Picture("photo-enregistree");
            Kept("photo (1).jpg");
            desk.Click(Words.Close);

            // Un nom qui ment sur sa fin.
            await Sends(friend, answers, "facture\u202Efdp.exe", new FileKind.Other(), "important"u8.ToArray());
            var card = Words.SaveNamed("facturefdp.exe", Words.Size(9));
            desk.See(card);
            desk.Picture("fichier-recu");
            desk.Click(card);
            // Celle de la photo reste écrite : il en faut une de plus.
            desk.Until("où il est", () => desk.All(told).Length == 2 ? desk : null);
            Assert.Equal("important", File.ReadAllText(Kept("facturefdp.exe")));
        }
        finally
        {
            saved.ForEach(File.Delete);
        }
    }

    [Fact]
    public async Task ATrappedPictureIsNeverDrawn()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, answers) = friend.Talk(friend.Id());
        // 36 millions de points, tous blancs : quelques octets, et de quoi remplir la mémoire.
        using var huge = new Bitmap(6_000, 6_000, PixelFormat.Format1bppIndexed);
        await Sends(friend, answers, "piège.png", Picture(100, 100, Native.ImageFormat.Png, "AAAA"), Bytes(huge, ImageFormat.Png));
        desk.See(Words.BrokenImage);
        desk.Start("Enregistrer piège.png");
        // Un autre genre d'image que ce qu'il en dit.
        using var small = Halves(100, 100, Color.Red, Color.Blue);
        await Sends(friend, answers, "autre.jpg", Picture(100, 100), Bytes(small, ImageFormat.Bmp));
        desk.Until("deux refus", () => desk.All(Words.BrokenImage).Length == 2 ? desk : null);
        // Deux images d'un point sur un écran de 900 millions, puis une petite et une immense.
        await Sends(friend, answers, "écran.gif", Picture(100, 100, Native.ImageFormat.Gif), Moving(30_000, 1, 1));
        desk.Until("trois refus", () => desk.All(Words.BrokenImage).Length == 3 ? desk : null);
        await Sends(friend, answers, "suite.gif", Picture(100, 100, Native.ImageFormat.Gif), Moving(100, 100, 12_000));
        desk.Until("quatre refus", () => desk.All(Words.BrokenImage).Length == 4 ? desk : null);
        desk.Picture("images-refusees");

        // Lourde : la personne décide.
        var heavy = new byte[11 * 1024 * 1024];
        Photo().CopyTo(heavy, 0);
        await Sends(friend, answers, "lourde.jpg", Picture(400, 300), heavy);
        desk.See(Words.Size(heavy.Length));
        desk.Click(Words.FileOpen);
        desk.See(Words.Save);
        desk.Until("la photo en grand", () => Near(desk.Captured(0.35, 0.5), Color.Red) ? desk : null);
        // Paul la supprime pendant qu'on la regarde.
        var last = friend.Get(_ => his.Messages[^1].Message);
        Assert.Null(await friend.Do(_ => answers.DeleteForAll(last)));
        desk.Gone(Words.Save);
        desk.Until("« Message supprimé »", () => desk.Said("Message supprimé") ? desk : null);
    }

    [Fact]
    public async Task TooManyTooHeavyOrGone()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        desk.Attach(Words.AttachFiles, [.. Enumerable.Range(0, 11).Select(one => Made($"{one}.txt", [1]))]);
        desk.See(Words.TooManyFiles);
        desk.See(Words.RemoveFile("9.txt"));
        Assert.Null(desk.Find(Words.RemoveFile("10.txt")));
        desk.Picture("trop-de-fichiers");
        for (var i = 0; i < 10; i++) desk.Click(Words.RemoveFile($"{i}.txt"));
        desk.Until("le clavier dans le message", () => desk.Focused == Words.Write ? desk : null);

        var heavy = Made("lourd.bin", []);
        using (var stream = File.OpenWrite(heavy)) stream.SetLength(101L * 1024 * 1024);
        desk.Attach(Words.AttachFiles, heavy);
        desk.See(Words.Error("file_too_large"));
        desk.Gone(Words.RemoveFile("lourd.bin"));

        // Prêt, son bouton est toujours le même : le clavier y reste.
        desk.Attach(Words.AttachFiles, Made("long.bin", new byte[60 * 1024 * 1024]));
        desk.Button(Words.RemoveFile("long.bin")).Focus();
        desk.See(Words.Size(60 * 1024 * 1024));
        Assert.Equal(Words.RemoveFile("long.bin"), desk.Focused);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Gone(Words.RemoveFile("long.bin"));

        // Ouvert par un programme qui ne le prête pas.
        var held = Made("tenu.txt", [1, 2, 3]);
        using (new FileStream(held, FileMode.Open, FileAccess.Read, FileShare.None))
        {
            desk.Drop(new DataObject(DataFormats.FileDrop, new[] { held }));
            desk.See(Words.FileUnreadable);
        }
        desk.Gone(Words.RemoveFile("tenu.txt"));
    }

    [Fact]
    public async Task PastingAndDropping()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, _) = friend.Talk(friend.Id());
        using var image = Halves(320, 200, Color.Red, Color.Blue);
        void Paste(params (string Format, object What)[] all)
        {
            Desk.Alone(() =>
            {
                var data = new DataObject();
                foreach (var (format, what) in all) data.SetData(format, what);
                Clipboard.SetDataObject(data, copy: true);
            });
            desk.Write(Words.Write, "");
            Desk.Press(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_V);
        }
        // Copié d'un traitement de texte : le texte, pas son image.
        Paste((DataFormats.UnicodeText, "Du texte"), (DataFormats.Bitmap, image));
        desk.Until("le texte collé", () => desk.Field(Words.Write).Text == "Du texte" ? desk : null);
        Assert.Null(desk.Find(Words.RemoveFile("image.png")));
        Paste((DataFormats.Bitmap, image));
        desk.See(Words.RemoveFile("image.png"));
        Paste((DataFormats.FileDrop, new[] { Made("copié.txt", [7]) }));
        desk.See(Words.RemoveFile("copié.txt"));
        // Supprimé depuis.
        var lost = Made("perdu.txt", [9]);
        Paste((DataFormats.FileDrop, new[] { lost }));
        desk.See(Words.RemoveFile("perdu.txt"));
        desk.Click(Words.RemoveFile("perdu.txt"));
        File.Delete(lost);
        Desk.Press(VirtualKeyShort.CONTROL, VirtualKeyShort.KEY_V);
        desk.See(Words.FileUnreadable);

        desk.Drop(new DataObject(DataFormats.FileDrop, new[] { Made("déposé.txt", [8]) }), () =>
        {
            desk.See(Words.Drop);
            desk.Picture("deposer");
        });
        desk.See(Words.RemoveFile("déposé.txt"));
        desk.Gone(Words.Drop);
        desk.Drop(new DataObject(DataFormats.FileDrop, new[] { Directory.CreateDirectory(Path.Combine(dir, "dossier")).FullName }));
        desk.See(Words.FolderRefused);
        desk.Click(Words.Send);

        var (_, pasted, bytes) = await Received(friend, his, 0);
        using var seen = new Bitmap(new MemoryStream(bytes));
        Assert.Equal(("photo.jpg", 320, 200), (pasted.Name, seen.Width, seen.Height));
        Assert.True(Near(seen.GetPixel(60, 100), Color.Red) && Near(seen.GetPixel(260, 100), Color.Blue));
        Assert.Equal(["copié.txt", "déposé.txt"], [(await Received(friend, his, 1)).File.Name, (await Received(friend, his, 2)).File.Name]);
    }

    [Fact]
    public async Task AVideoIsWatchedWithoutLeavingATrace()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, answers) = friend.Talk(friend.Id());
        var film = Asset("film.mp4");
        await Sends(friend, answers, "film.mp4", new FileKind.Video(160, 120, ""), film, "Le mien");
        desk.See(Words.Size(film.Length));
        desk.Picture("video-recue");
        desk.Click(Words.FilePlay);
        desk.Until("la vidéo avance", () => desk.Bar(Words.SoundSeek).Patterns.RangeValue.Pattern.Value.Value > 0.5 ? desk : null);
        desk.Click(Words.SoundPause);
        desk.Picture("video-ouverte");
        // Nulle part en clair : ni dans les données de l'app, ni dans les fichiers provisoires de Windows.
        var some = film[20_000..20_064];
        NothingIn(open: true);
        var bar = desk.Bar(Words.SoundSeek);
        bar.Patterns.RangeValue.Pattern.SetValue(1);
        desk.Until("la place choisie", () => bar.Patterns.RangeValue.Pattern.Value.Value is > 0.9 and < 1.1 ? desk : null);
        desk.Click(Words.SoundPlay);
        // Finie, elle peut recommencer.
        desk.Button(Words.SoundPlay);
        desk.Click(Words.Close);
        desk.See(Words.Card);

        // Ce Windows ne sait pas la lire : elle s'enregistre.
        await Sends(friend, answers, "cassée.mp4", new FileKind.Video(160, 120, ""), new byte[5_000], "Cassée");
        desk.Until("les deux", () => desk.All(Words.FilePlay).Length == 2 ? desk : null);
        Desk.Click(desk.All(Words.FilePlay)[1]);
        desk.See(Words.BrokenVideo);
        desk.Picture("video-illisible");
        Assert.True(desk.Button(Words.Save).IsEnabled);

        // Fermée, plus rien ne tient ses fichiers.
        desk.Close();
        NothingIn(open: false);

        void NothingIn(bool open)
        {
            var temporary = Directory.EnumerateFiles(Path.GetTempPath(), "*", new EnumerationOptions { RecurseSubdirectories = true });
            foreach (var path in desk.Files().Concat(temporary)) Assert.False(Holds(path, some), path);
        }

        static bool Holds(string path, byte[] some)
        {
            try
            {
                using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
                if (stream.Length > 50_000_000) return false;
                var all = new byte[stream.Length];
                stream.ReadExactly(all);
                return all.AsSpan().IndexOf(some) >= 0;
            }
            catch (Exception held) when (held is IOException or UnauthorizedAccessException)
            {
                return false;
            }
        }
    }

    [Fact]
    public async Task WhatIsCancelledComesBack()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (his, answers) = friend.Talk(friend.Id());
        var heavy = new byte[90 * 1024 * 1024];
        new Random(1).NextBytes(heavy);
        desk.Attach(Words.AttachFiles, Made("lourd.bin", heavy));
        desk.Write(Words.Write, "Avec ça");
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Click(Words.Cancel);
        desk.Until("le texte rendu", () => desk.Field(Words.Write).Text == "Avec ça" ? desk : null);
        desk.Until("le clavier dans le texte", () => desk.Focused == Words.Write ? desk : null);
        desk.Until("plus de fichier", () => desk.Texts().Any(one => one.Contains("lourd.bin")) ? null : desk);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.Picture("envoi-annule");
        friend.Until("le texte seul", _ => his.Messages.Select(one => one.Message.Text).SequenceEqual(["Avec ça"]));

        // Un fichier reçu s'arrête, et reprend.
        await Sends(friend, answers, "archive.bin", new FileKind.Other(), heavy);
        var card = Words.SaveNamed("archive.bin", Words.Size(heavy.Length));
        desk.Click(card);
        desk.Click(Words.Cancel);
        desk.See(card);
        desk.Click(card);
        var path = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads", "archive.bin");
        try
        {
            desk.Until("où il est", () => desk.Texts().Any(one => one.StartsWith("Enregistré dans", StringComparison.Ordinal)) ? desk : null);
            Assert.True(heavy.AsSpan().SequenceEqual(File.ReadAllBytes(path)));
        }
        finally
        {
            File.Delete(path);
        }
    }

    /// <summary>Plus de place : la photo reste ici, et se regarde encore.</summary>
    [Fact]
    public async Task APhotoThatDidNotLeaveStaysOpen()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        // De la neige : une photo lourde, même allégée.
        using var snow = new Bitmap(2_000, 1_500, PixelFormat.Format24bppRgb);
        var held = snow.LockBits(new(0, 0, snow.Width, snow.Height), ImageLockMode.WriteOnly, snow.PixelFormat);
        var points = new byte[held.Stride * held.Height];
        new Random(3).NextBytes(points);
        System.Runtime.InteropServices.Marshal.Copy(points, 0, held.Scan0, points.Length);
        snow.UnlockBits(held);
        desk.Attach(Words.AttachFiles, Made("lourd.bin", new byte[99 * 1024 * 1024]));
        desk.Attach(Words.AttachPictures, Made("neige.jpg", Bytes(snow, ImageFormat.Jpeg)));
        desk.Click(Words.Send);
        desk.See(Words.Error("storage_full"));
        desk.Picture("plus-de-place");
        desk.Click(Words.FileOpen);
        desk.See(Words.Save);
        // Du nouveau, derrière.
        await friend.Says("Coucou");
        Thread.Sleep(2_000);
        desk.Click(Words.Close);
        Assert.True(desk.Said("Coucou"));
    }

    /// <summary>Sans souris : du message à sa photo, et retour au même message.</summary>
    [Fact]
    public async Task APhotoIsOpenedWithTheKeyboardAlone()
    {
        using var friend = new Computer();
        using var desk = await Talk.With(friend);
        var (_, answers) = friend.Talk(friend.Id());
        await Sends(friend, answers, "photo.jpg", Picture(400, 300), Photo(), "La mer");
        // Un texte part plus vite qu'une photo : elle d'abord.
        desk.OnScreen("La mer");
        foreach (var one in Enumerable.Range(1, 12)) await friend.Says($"Message {one}");
        desk.OnScreen("Message 12");
        var row = Words.Said("Paul", "Photo");
        desk.Backwards(() => desk.Focused.StartsWith("Paul", StringComparison.Ordinal));
        for (var i = 0; i < 12; i++) Desk.Press(VirtualKeyShort.UP);
        desk.Until("le clavier sur la photo", () => desk.Focused.StartsWith(row, StringComparison.Ordinal) ? desk : null);
        Desk.Press(VirtualKeyShort.ENTER);
        desk.See(Words.Save);
        desk.Until("le clavier dans la photo", () => desk.Focused is var on && (on == Words.Close || on == Words.Save) ? desk : null);
        Desk.Press(VirtualKeyShort.ESCAPE);
        desk.Until("le clavier de retour", () => desk.Focused.StartsWith(row, StringComparison.Ordinal) ? desk : null);
        Assert.True(desk.IsOnScreen("La mer"));
    }
}
