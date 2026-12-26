using Messagerie.Native;
using File = System.IO.File;

namespace Messagerie;

/// <summary>Ce que sont les fichiers, leur place à l'écran, et leur copie hors de l'app.</summary>
public static class Files
{
    private const double Widest = 300;
    private const double Tallest = 340;
    private const double Narrowest = 112;

    /// <summary>« Vient d'Internet » : Windows prévient avant de le lancer.</summary>
    private const string Mark = "[ZoneTransfer]\r\nZoneId=3\r\n";

    /// <summary>À alléger avant l'envoi. Un dessin SVG n'a pas de lieu, et peut contenir du code.</summary>
    public static IReadOnlyList<string> Pictures { get; } =
    [
        ".jpg", ".jpeg", ".png", ".gif", ".webp", ".heic", ".heif", ".avif", ".bmp", ".tif", ".tiff", ".dng", ".jxl",
    ];

    public static IReadOnlyList<string> Films { get; } =
    [
        ".mp4", ".m4v", ".mov", ".webm", ".mkv", ".avi", ".wmv", ".3gp", ".mpg", ".mpeg",
    ];

    public static bool IsPicture(string name) => Pictures.Contains(Path.GetExtension(name), StringComparer.OrdinalIgnoreCase);

    public static bool IsFilm(string name) => Films.Contains(Path.GetExtension(name), StringComparer.OrdinalIgnoreCase);

    /// <summary>La taille d'une image dans la discussion, avant même qu'elle soit là.</summary>
    /// <param name="wide">Ce qu'en dit l'ami.</param>
    /// <param name="room">La largeur de la bulle.</param>
    public static (double Width, double Height) Place(uint wide, uint high, double room)
    {
        // Un trait de 2 000 sur 20 reste assez haut pour être touché.
        var ratio = Math.Clamp((double)Math.Max(1, wide) / Math.Max(1, high), 0.5, 2.5);
        var width = Math.Max(Narrowest, Math.Min(Math.Min(room, Widest), Math.Min(Tallest * ratio, wide)));
        return (width, width / ratio);
    }

    /// <summary>Copie ce fichier dans ce dossier, à côté des autres. Rend son chemin.</summary>
    /// <param name="name">Le nom donné par l'ami.</param>
    public static string Save(Contents contents, string folder, string name)
    {
        var (path, made) = Create(folder, Names.Safe(name));
        try
        {
            using (made)
            {
                // Avant son contenu : même coupé là, il est marqué.
                if (OperatingSystem.IsWindows()) Distrust(path);
                for (long at = 0; contents.Read(at, 256 * 1024) is { Length: > 0 } piece; at += piece.Length) made.Write(piece);
            }
            return path;
        }
        catch
        {
            File.Delete(path);
            throw;
        }
    }

    /// <summary>« photo.jpg », puis « photo (1).jpg » : rien n'est remplacé.</summary>
    private static (string Path, FileStream Made) Create(string folder, string name)
    {
        for (var tries = 0; ; tries++)
        {
            var other = tries == 0 ? name : $"{Path.GetFileNameWithoutExtension(name)} ({tries}){Path.GetExtension(name)}";
            var path = Path.Combine(folder, other);
            try
            {
                return (path, new(path, FileMode.CreateNew, FileAccess.Write, FileShare.Read | FileShare.Delete));
            }
            catch (IOException) when (Path.Exists(path))
            {
            }
        }
    }

    private static void Distrust(string path)
    {
        try
        {
            File.WriteAllText($"{path}:Zone.Identifier", Mark);
        }
        catch (IOException)
        {
            // Une clé USB ne sait pas garder cette marque.
        }
    }
}
