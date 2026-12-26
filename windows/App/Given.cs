using Messagerie.Native;
using Microsoft.Windows.Storage.Pickers;
using Windows.Graphics.Imaging;
using Windows.Media.Editing;
using Windows.Storage;

namespace Messagerie;

/// <summary>Un fichier à joindre, pas encore lu.</summary>
/// <param name="Open">De quoi le lire, autant de fois qu'il faut.</param>
/// <param name="Place">Le même pour Windows, qui sait tirer une image d'une vidéo.</param>
internal sealed record Given(string Name, Func<Task<Stream>> Open, Func<Task<StorageFile>>? Place = null)
{
    private const uint ThumbnailSide = 256;

    /// <summary>Même ouvert dans un autre programme, tant qu'il le prête.</summary>
    public static Given At(string path) => new(
        Path.GetFileName(path),
        () => Task.FromResult<Stream>(new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)),
        () => StorageFile.GetFileFromPathAsync(path).AsTask());

    /// <summary>Tiré d'une autre app, il n'est peut-être nulle part sur le disque.</summary>
    public static Given Of(StorageFile file) =>
        file.Path.Length > 0 ? At(file.Path) : new(file.Name, file.OpenStreamForReadAsync, () => Task.FromResult(file));

    public static Given Of(byte[] bytes, string name) => new(name, () => Task.FromResult<Stream>(new MemoryStream(bytes)));

    /// <summary>La fenêtre de Windows. Vide si la personne renonce.</summary>
    public static async Task<Given[]> Pick(bool pictures)
    {
        var picker = new FileOpenPicker(App.Window.AppWindow.Id)
        {
            // Chacune se rouvre là où on l'a laissée.
            SettingsIdentifier = pictures ? "images" : "fichiers",
            SuggestedStartLocation = pictures ? PickerLocationId.PicturesLibrary : PickerLocationId.DocumentsLibrary,
        };
        foreach (var ending in pictures ? Files.Pictures.Concat(Files.Films) : ["*"]) picker.FileTypeFilter.Add(ending);
        return [.. (await picker.PickMultipleFilesAsync()).Select(one => At(one.Path))];
    }

    /// <summary>L'allège s'il le faut, et le confie au moteur.</summary>
    /// <param name="asIs">Sans l'alléger, ni en retirer le lieu.</param>
    public Task<Ready> Prepare(Engine engine, bool asIs) => Task.Run(async () =>
    {
        var picture = !asIs && Files.IsPicture(Name);
        try
        {
            var ready = picture ? await Photo(engine) : !asIs && Files.IsFilm(Name) ? await Film(engine) : null;
            if (ready != null) return ready;
            using var stream = await Open();
            return new(await Chosen.Keep(engine, Name, new FileKind.Other(), stream), Unreadable: picture);
        }
        catch (Exception error) when (!IsKnown(error))
        {
            // L'app qui l'avait prêté peut le reprendre, ou se tromper de mille façons.
            throw new IOException(error.Message, error);
        }
    });

    private static bool IsKnown(Exception error) => error is Failure or IOException or UnauthorizedAccessException;

    /// <summary>
    /// Une photo redessinée, allégée et à l'endroit. Un GIF reste tel quel, pour rester animé.
    /// `null` si cet ordinateur ne sait pas la lire.
    /// </summary>
    private async Task<Ready?> Photo(Engine engine)
    {
        using var stream = await Open();
        FileKind.Image kind;
        byte[]? jpeg = null;
        byte[] thumbnail;
        try
        {
            var decoder = await BitmapDecoder.CreateAsync(stream.AsRandomAccessStream());
            var preview = await Images.Preview(decoder);
            thumbnail = await Images.Jpeg(await Images.Read(decoder, ThumbnailSide));
            // Son nom peut mentir.
            if (decoder.DecoderInformation.CodecId == BitmapDecoder.GifDecoderId)
            {
                kind = new(ImageFormat.Gif, decoder.PixelWidth, decoder.PixelHeight, preview);
            }
            else
            {
                var image = await Images.Read(decoder, Images.LargestSide);
                kind = new(ImageFormat.Jpeg, image.Width, image.Height, preview);
                jpeg = await Images.Jpeg(image);
            }
        }
        catch (Exception error) when (!IsKnown(error))
        {
            return null;
        }
        if (jpeg != null) return new(await Chosen.Keep(engine, "photo.jpg", kind, new MemoryStream(jpeg)), thumbnail);
        stream.Seek(0, SeekOrigin.Begin);
        return new(await Chosen.Keep(engine, Name, kind, stream), thumbnail);
    }

    /// <summary>Une vidéo telle quelle, avec sa première image pour aperçu. `null` si cet ordinateur ne sait pas la lire.</summary>
    private async Task<Ready?> Film(Engine engine)
    {
        if (Place == null) return null;
        FileKind.Video kind;
        byte[] thumbnail;
        try
        {
            var all = new MediaComposition();
            all.Clips.Add(await MediaClip.CreateFromFileAsync(await Place()));
            // À sa taille, et à l'endroit.
            using var first = await all.GetThumbnailAsync(TimeSpan.Zero, 0, 0, VideoFramePrecision.NearestFrame);
            var decoder = await BitmapDecoder.CreateAsync(first);
            kind = new(decoder.PixelWidth, decoder.PixelHeight, await Images.Preview(decoder));
            thumbnail = await Images.Jpeg(await Images.Read(decoder, ThumbnailSide));
        }
        catch (Exception error) when (!IsKnown(error))
        {
            return null;
        }
        using var stream = await Open();
        return new(await Chosen.Keep(engine, Name, kind, stream), thumbnail);
    }
}

/// <summary>Le dossier des téléchargements.</summary>
internal static class Downloads
{
    /// <summary>Y copie un fichier reçu.</summary>
    public static async void Save(Shelved shelf)
    {
        var folder = UserDataPaths.GetDefault().Downloads;
        var named = Path.GetFileName(folder);
        try
        {
            // « Téléchargements », et pas « Downloads ».
            named = (await StorageFolder.GetFolderFromPathAsync(folder)).DisplayName;
        }
        catch (Exception missing) when (missing is IOException or UnauthorizedAccessException)
        {
        }
        await App.Session.Unbroken(Saved());

        async Task<bool> Saved()
        {
            await shelf.Save(folder, named);
            return true;
        }
    }
}
