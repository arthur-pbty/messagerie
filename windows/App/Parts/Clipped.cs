using System.Runtime.InteropServices;
using Windows.ApplicationModel.DataTransfer;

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
