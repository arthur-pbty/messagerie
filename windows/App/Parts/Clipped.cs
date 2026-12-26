using System.Runtime.InteropServices;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;

namespace Messagerie.Parts;

/// <summary>Le presse-papiers.</summary>
internal static class Clipped
{
    private const int Tries = 10;

    /// <summary>Il ne sert qu'un programme à la fois : un autre peut le tenir un instant.</summary>
    /// <param name="secret">Ni dans l'historique, ni sur les autres appareils.</param>
    public static async Task<bool> Copy(string text, bool secret)
    {
        for (var left = Tries; left > 0; left--)
        {
            if (Put(text, secret)) return true;
            await Task.Delay(50);
        }
        return false;
    }

    /// <summary>Des fichiers ou une image. Copiée avec du texte, l'image n'en est que le dessin.</summary>
    public static bool HasFiles()
    {
        try
        {
            return Has(Clipboard.GetContent()) && !Clipboard.GetContent().Contains(StandardDataFormats.Text);
        }
        catch (COMException)
        {
            return false;
        }
    }

    public static async Task<(IReadOnlyList<Given> Files, bool Folder)> Files()
    {
        try
        {
            return await Files(Clipboard.GetContent());
        }
        catch (COMException)
        {
            return ([], false);
        }
    }

    public static bool Has(DataPackageView given) => given.Contains(StandardDataFormats.StorageItems) || given.Contains(StandardDataFormats.Bitmap);

    /// <summary>Ce qui est collé ou déposé. `Folder` : il y avait un dossier, qui ne s'envoie pas.</summary>
    public static async Task<(IReadOnlyList<Given> Files, bool Folder)> Files(DataPackageView given)
    {
        if (given.Contains(StandardDataFormats.StorageItems))
        {
            var all = await given.GetStorageItemsAsync();
            return ([.. all.OfType<StorageFile>().Select(Given.Of)], all.Any(one => one is StorageFolder));
        }
        using var image = await (await given.GetBitmapAsync()).OpenReadAsync();
        var bytes = new byte[image.Size];
        await image.AsStreamForRead().ReadExactlyAsync(bytes);
        return ([Given.Of(bytes, "image.png")], false);
    }

    private static bool Put(string text, bool secret)
    {
        var content = new DataPackage { RequestedOperation = DataPackageOperation.Copy };
        content.SetText(text);
        try
        {
            if (!Clipboard.SetContentWithOptions(content, new() { IsAllowedInHistory = !secret, IsRoamable = !secret })) return false;
            // Il reste après la fermeture de l'app.
            Clipboard.Flush();
            return true;
        }
        catch (COMException)
        {
            return false;
        }
    }
}
