using System.Runtime.InteropServices.WindowsRuntime;
using Messagerie.Native;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;
using Windows.UI.ViewManagement;

namespace Messagerie;

/// <summary>Une image à l'endroit : quatre octets par point, le bleu d'abord.</summary>
internal sealed record Pixels(byte[] Bytes, uint Width, uint Height);

internal static class Images
{
    /// <summary>Le côté le plus long d'une photo envoyée.</summary>
    public const uint LargestSide = 2_560;
    private const double Quality = 0.85;

    /// <summary>Au-delà, une app trafiquée veut remplir la mémoire.</summary>
    private const long MostPixels = 24_000_000;

    /// <summary>Au-delà, elle remplirait la mémoire : elle s'enregistre.</summary>
    private const long Heaviest = 40 * 1024 * 1024;

    /// <summary>Une image animée garde plusieurs images entières en mémoire. Au-delà, elle ne bouge pas.</summary>
    private const long MostMovingPixels = 2_100_000;

    /// <summary>Quelques couleurs floues, le temps que l'image arrive.</summary>
    private const uint PreviewSide = 24;
    private const double PreviewQuality = 0.6;
    private const uint LargestPreviewSide = 64;

    /// <summary>Celles qu'on vient de voir : en remontant, elles sont là tout de suite.</summary>
    private const int MostKept = 24;
    private static readonly List<(string File, ImageSource Image)> kept = [];

    /// <summary>L'image à l'endroit, de `side` points de côté au plus.</summary>
    public static async Task<Pixels> Read(BitmapDecoder decoder, uint side)
    {
        var scale = Math.Min(1, (double)side / Math.Max(decoder.PixelWidth, decoder.PixelHeight));
        uint Scaled(uint length) => Math.Max(1, (uint)Math.Round(length * scale));
        var transform = new BitmapTransform
        {
            ScaledWidth = Scaled(decoder.PixelWidth),
            ScaledHeight = Scaled(decoder.PixelHeight),
            InterpolationMode = BitmapInterpolationMode.Fant,
        };
        var read = await decoder.GetPixelDataAsync(
            BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, transform, ExifOrientationMode.RespectExifOrientation,
            ColorManagementMode.ColorManageToSRgb);
        var (width, height) = (transform.ScaledWidth, transform.ScaledHeight);
        return decoder.OrientedPixelWidth == decoder.PixelWidth
            ? new(read.DetachPixelData(), width, height)
            : new(read.DetachPixelData(), height, width);
    }

    /// <summary>Redessinée : ce que l'appareil y avait noté, comme le lieu, n'y est plus.</summary>
    public static async Task<byte[]> Jpeg(Pixels image, double quality = Quality)
    {
        // Un JPEG n'est jamais transparent : sans fond blanc, il serait noir.
        var bytes = image.Bytes;
        for (var at = 0; at < bytes.Length; at += 4)
        {
            var missing = (byte)(255 - bytes[at + 3]);
            if (missing == 0) continue;
            for (var part = at; part < at + 3; part++) bytes[part] = (byte)Math.Min(255, bytes[part] + missing);
        }
        using var stream = new InMemoryRandomAccessStream();
        var encoder = await BitmapEncoder.CreateAsync(
            BitmapEncoder.JpegEncoderId, stream,
            new BitmapPropertySet { ["ImageQuality"] = new((float)quality, Windows.Foundation.PropertyType.Single) });
        encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore, image.Width, image.Height, 96, 96, bytes);
        await encoder.FlushAsync();
        stream.Seek(0);
        var all = new byte[stream.Size];
        await stream.AsStreamForRead().ReadExactlyAsync(all);
        return all;
    }

    public static async Task<string> Preview(BitmapDecoder decoder) =>
        Convert.ToBase64String(await Jpeg(await Read(decoder, PreviewSide), PreviewQuality)).TrimEnd('=').Replace('+', '-').Replace('/', '_');

    /// <summary>L'aperçu reçu. `null` s'il est piégé ou abîmé.</summary>
    public static async Task<ImageSource?> Blurred(string preview)
    {
        if (preview.Length == 0) return null;
        try
        {
            var padded = preview.Replace('-', '+').Replace('_', '/').PadRight((preview.Length + 3) / 4 * 4, '=');
            using var stream = new MemoryStream(Convert.FromBase64String(padded)).AsRandomAccessStream();
            var decoder = await BitmapDecoder.CreateAsync(BitmapDecoder.JpegDecoderId, stream);
            return Math.Max(decoder.PixelWidth, decoder.PixelHeight) > LargestPreviewSide ? null : Paint(await Read(decoder, PreviewSide));
        }
        catch (Exception)
        {
            return null;
        }
    }

    /// <summary>Une image reçue, qu'on referme. `null` : piégée, abîmée, ou d'un autre genre que ce qu'en dit l'ami.</summary>
    public static async Task<ImageSource?> Drawn(Contents contents, FileKind.Image kind, uint side)
    {
        using var opened = new SealedStream(contents);
        if (opened.Length > Heaviest) return null;
        var genre = kind.Format switch
        {
            ImageFormat.Png => BitmapDecoder.PngDecoderId,
            ImageFormat.Gif => BitmapDecoder.GifDecoderId,
            ImageFormat.Webp => BitmapDecoder.WebpDecoderId,
            _ => BitmapDecoder.JpegDecoderId,
        };
        // L'image peut encore bouger une fois le fichier refermé.
        var stream = new InMemoryRandomAccessStream();
        var moves = false;
        try
        {
            var into = stream.AsStreamForWrite();
            await opened.CopyToAsync(into);
            await into.FlushAsync();
            stream.Seek(0);
            var decoder = await BitmapDecoder.CreateAsync(genre, stream);
            var points = await Largest(decoder, kind.Format);
            if (points > MostPixels) return null;
            if (kind.Format != ImageFormat.Gif || decoder.FrameCount < 2 || points > MostMovingPixels) return Paint(await Read(decoder, side));
            stream.Seek(0);
            // La personne a peut-être coupé les animations de son ordinateur.
            var moving = new BitmapImage { AutoPlay = new UISettings().AnimationsEnabled };
            await moving.SetSourceAsync(stream);
            moves = true;
            return moving;
        }
        catch (Exception)
        {
            // Windows a mille façons de dire qu'une image est abîmée. Aucune ne doit fermer l'app.
            return null;
        }
        finally
        {
            if (!moves) stream.Dispose();
        }
    }

    /// <summary>Les points de la plus grande. Une image animée en a plusieurs, posées sur un écran qui a sa propre taille.</summary>
    private static async Task<long> Largest(BitmapDecoder decoder, ImageFormat format)
    {
        var most = (long)decoder.PixelWidth * decoder.PixelHeight;
        if (format != ImageFormat.Gif) return most;
        const string Width = "/logscrdesc/Width", Height = "/logscrdesc/Height";
        var screen = await decoder.BitmapContainerProperties.GetPropertiesAsync([Width, Height]);
        most = Math.Max(most, (long)(ushort)screen[Width].Value * (ushort)screen[Height].Value);
        for (var i = 1u; i < decoder.FrameCount && most <= MostPixels; i++)
        {
            var one = await decoder.GetFrameAsync(i);
            most = Math.Max(most, (long)one.PixelWidth * one.PixelHeight);
        }
        return most;
    }

    private static WriteableBitmap Paint(Pixels image)
    {
        var made = new WriteableBitmap((int)image.Width, (int)image.Height);
        using var on = made.PixelBuffer.AsStream();
        on.Write(image.Bytes);
        return made;
    }

    public static ImageSource? Kept(string file) => kept.FirstOrDefault(one => one.File == file).Image;

    public static void Keep(string file, ImageSource image)
    {
        kept.RemoveAll(one => one.File == file);
        kept.Add((file, image));
        if (kept.Count > MostKept) kept.RemoveAt(0);
    }

    /// <summary>Le compte n'est plus là.</summary>
    public static void Forget() => kept.Clear();
}
