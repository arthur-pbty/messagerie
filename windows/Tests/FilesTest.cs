using System.Text;
using Messagerie.Native;
using File = System.IO.File;

namespace Messagerie.Tests;

/// <summary>Les fichiers : ce qu'ils sont, leur place à l'écran, leur lecture et leur copie hors de l'app.</summary>
public class FilesTest(Friends friends) : IClassFixture<Friends>
{
    [Theory]
    [InlineData("IMG_1.JPG", true, false)]
    [InlineData("photo.jpeg", true, false)]
    [InlineData("vieille.heic", true, false)]
    [InlineData("anime.gif", true, false)]
    // Un dessin fait de traits n'a pas de lieu, et peut contenir du code.
    [InlineData("logo.svg", false, false)]
    [InlineData("vacances.mp4", false, true)]
    [InlineData("film.WebM", false, true)]
    [InlineData("jpg", false, false)]
    [InlineData("facture.jpg.exe", false, false)]
    public void PicturesAndFilmsAreKnownByTheirEnding(string name, bool picture, bool film) =>
        Assert.Equal((picture, film), (Files.IsPicture(name), Files.IsFilm(name)));

    [Theory]
    // Aussi large que la place, puis aussi haute.
    [InlineData(4_000, 3_000, 500, 300, 225)]
    [InlineData(3_000, 4_000, 500, 255, 340)]
    [InlineData(4_000, 3_000, 200, 200, 150)]
    // Jamais agrandie, mais assez grande pour être touchée.
    [InlineData(200, 200, 500, 200, 200)]
    [InlineData(10, 10, 500, 112, 112)]
    // Un trait reste assez haut, ou assez large.
    [InlineData(2_000, 20, 500, 300, 120)]
    [InlineData(20, 2_000, 500, 112, 224)]
    // L'ami peut dire n'importe quoi.
    [InlineData(0, 0, 500, 112, 112)]
    [InlineData(uint.MaxValue, 1, 500, 300, 120)]
    public void APictureHasItsPlaceBeforeItArrives(uint wide, uint high, double room, double width, double height)
    {
        var place = Files.Place(wide, high, room);
        Assert.Equal((width, height), (Math.Round(place.Width), Math.Round(place.Height)));
    }

    /// <summary>De quoi lire un fichier que le moteur vient de garder, chiffré.</summary>
    private static async Task<Contents> Kept(Computer pc, byte[] bytes)
    {
        Prepared? made = null;
        Assert.Null(await pc.Do(session => session.Attempt(async engine =>
            made = await Chosen.Keep(engine, "x", new FileKind.Other(), new MemoryStream(bytes)))));
        return pc.Get(session => session.Contents(new(made!.Stored.Id, "", made.Stored.Size, "x", new FileKind.Other())))!;
    }

    [Fact]
    public async Task AKeptFileIsReadFromAnywhere()
    {
        using var pc = new Computer();
        pc.Until("prête", session => session.Stage == Session.Stages.Ready);
        var bytes = new byte[700_003];
        new Random(4).NextBytes(bytes);
        using var stream = new SealedStream(await Kept(pc, bytes));
        Assert.Equal((bytes.Length, true, true, false), (stream.Length, stream.CanRead, stream.CanSeek, stream.CanWrite));
        var all = new MemoryStream();
        await stream.CopyToAsync(all, TestContext.Current.CancellationToken);
        Assert.Equal(bytes, all.ToArray());
        Assert.Equal(0, stream.Read(new byte[10], 0, 10));
        foreach (var (at, count) in new[] { (0, 10), (699_990, 13), (300_000, 300_000), (5, 1) })
        {
            stream.Seek(at, SeekOrigin.Begin);
            var piece = new byte[count];
            stream.ReadExactly(piece);
            Assert.Equal(bytes[at..(at + count)], piece);
            Assert.Equal(at + count, stream.Position);
        }
        stream.Seek(-3, SeekOrigin.End);
        Assert.Equal(3, stream.Read(new byte[10], 0, 10));
        Assert.Throws<IOException>(() => { stream.Seek(-1, SeekOrigin.Begin); });
    }

    [Fact]
    public async Task AFileIsSavedBesideTheOthers()
    {
        using var pc = new Computer();
        pc.Until("prête", session => session.Stage == Session.Stages.Ready);
        var folder = Directory.CreateTempSubdirectory("messagerie-enregistrer-").FullName;
        try
        {
            var bytes = Encoding.UTF8.GetBytes(new string('é', 300_000));
            var contents = await Kept(pc, bytes);
            string Save(string name) => Path.GetFileName(Files.Save(contents, folder, name));
            Assert.Equal("a.txt", Save("a.txt"));
            // Rien n'est remplacé.
            Assert.Equal("a (1).txt", Save("a.txt"));
            Assert.Equal("a (2).txt", Save("a.txt"));
            Assert.Equal("x.exe", Save(@"..\..\x.exe"));
            Assert.Equal("fichier", Save(""));
            foreach (var one in new[] { "a.txt", "a (2).txt", "x.exe" })
            {
                Assert.Equal(bytes, await File.ReadAllBytesAsync(Path.Combine(folder, one), TestContext.Current.CancellationToken));
            }
            // Windows prévient avant de lancer ce qui vient d'Internet.
            if (OperatingSystem.IsWindows())
            {
                Assert.Contains("ZoneId=3", await File.ReadAllTextAsync(Path.Combine(folder, "x.exe:Zone.Identifier"), TestContext.Current.CancellationToken));
            }
            contents.Dispose();
            // Illisible à mi-chemin : il n'en reste pas un morceau.
            var before = Directory.GetFiles(folder);
            Assert.ThrowsAny<Exception>(() => { Files.Save(contents, folder, "b.txt"); });
            Assert.Equal(before.Order(), Directory.GetFiles(folder).Order());
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }
    }

    [Fact]
    public async Task AReceivedFileIsFetchedThenSaved()
    {
        var (lea, tom) = (friends.Lea, friends.Tom);
        var (_, composer) = lea.Talk(friends.Id);
        var (his, _) = tom.Talk(friends.Id);
        lea.Do(session => session.Draft(friends.Id).Add(() => new("a.txt", session, async engine =>
            new(await Chosen.Keep(engine, "a.txt", new FileKind.Other(), new MemoryStream("bonjour"u8.ToArray()))))));
        Assert.Null(await lea.Do(_ => composer.Send()));
        var message = tom.Until("le fichier", _ => his.Messages.Select(one => one.Message).FirstOrDefault(one => one is { Seq: not null, Content: Content.File { FileValue.Name: "a.txt" } }));
        var shelved = tom.Get(session => new Shelved(session, friends.Id, message));
        var folder = Directory.CreateTempSubdirectory("messagerie-enregistrer-").FullName;
        try
        {
            var told = new List<string?>();
            tom.Do(_ => shelved.PropertyChanged += (_, change) =>
            {
                if (change.PropertyName == nameof(Shelved.Told)) told.Add(shelved.Told);
            });
            // Deux clics de suite : une seule copie.
            await tom.Do(_ => Task.WhenAll(shelved.Save(folder, "Téléchargements"), shelved.Save(folder, "Téléchargements")));
            Assert.Equal([Words.SavedIn("Téléchargements")], told);
            Assert.Equal(["a.txt"], Directory.GetFiles(folder).Select(Path.GetFileName));
            await tom.Do(_ => shelved.Save(Path.Combine(folder, "absent"), "Absent"));
            Assert.Equal([Words.SavedIn("Téléchargements"), null, Words.SaveFailed], told);
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }

        // Supprimé avant qu'on le demande.
        lea.Do(session => session.Draft(friends.Id).Add(() => new("b.txt", session, async engine =>
            new(await Chosen.Keep(engine, "b.txt", new FileKind.Other(), new MemoryStream([1]))))));
        Assert.Null(await lea.Do(_ => composer.Send()));
        var gone = tom.Until("le second", _ => his.Messages.Select(one => one.Message).FirstOrDefault(one => one is { Seq: not null, Content: Content.File { FileValue.Name: "b.txt" } }));
        lea.Until("le sien", session => session.Sending.Count == 0);
        Assert.Null(await lea.Do(_ => composer.DeleteForAll(gone)));
        var lost = tom.Get(session => new Shelved(session, friends.Id, gone));
        await tom.Do(_ => lost.Save(folder, "Téléchargements"));
        Assert.NotNull(tom.Get(_ => lost.Told));
        Assert.NotEqual(Words.SavedIn("Téléchargements"), tom.Get(_ => lost.Told));
    }

    /// <summary>Dans la discussion et en grand, c'est le même : ce que fait l'un se voit dans l'autre.</summary>
    [Fact]
    public async Task AllScreensShareOneFile()
    {
        var (lea, tom) = (friends.Lea, friends.Tom);
        var (_, composer) = lea.Talk(friends.Id);
        var (his, _) = tom.Talk(friends.Id);
        var heavy = new byte[2 * 1024 * 1024];
        lea.Do(session => session.Draft(friends.Id).Add(() => new("lourd.bin", session, async engine =>
            new(await Chosen.Keep(engine, "lourd.bin", new FileKind.Other(), new MemoryStream(heavy))))));
        Assert.Null(await lea.Do(_ => composer.Send()));
        var message = tom.Until("le fichier", _ => his.Messages.Select(one => one.Message).FirstOrDefault(one => one is { Seq: not null, Content: Content.File { FileValue.Name: "lourd.bin" } }));
        var shelf = tom.Get(session => session.Shelf(friends.Id, message));
        Assert.Same(shelf, tom.Get(session => session.Shelf(friends.Id, message with { Edited = true })));
        Assert.False(tom.Get(_ => shelf.IsHere));
        bool Light(long size) => tom.Get(session => new Shelved(session, friends.Id, message with { Content = new Content.File(shelf.File with { Size = size }) }).Light);
        Assert.True(Light(Shelved.LargestUnasked) && !Light(Shelved.LargestUnasked + 1));
        var steps = new List<float>();
        tom.Do(_ => shelf.PropertyChanged += (_, change) =>
        {
            if (change.PropertyName == nameof(Shelved.Done)) steps.Add(shelf.Done);
        });
        Assert.True(await tom.Do(_ => shelf.Load()));
        // Fini, il le reste.
        tom.Until("la fin", _ => steps is [.., 1f] ? steps : null);
        Assert.Equal(1f, tom.Get(_ => shelf.Done));
        Assert.Contains(steps, one => one is > 0 and < 1);
        Assert.True(tom.Get(_ => shelf.IsHere));
        tom.Do(session => session.Unshelve(friends.Id));
        Assert.NotSame(shelf, tom.Get(session => session.Shelf(friends.Id, message)));
    }
}
