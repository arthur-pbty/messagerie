namespace Messagerie;

/// <summary>Où l'app garde ses données, et à quel serveur elle parle.</summary>
internal static class Place
{
#if DEBUG
    // Une app d'essai ne touche jamais au vrai serveur, ni aux données de l'app installée.
    public static string Server { get; } = Environment.GetEnvironmentVariable("MESSAGERIE_SERVER") ?? "http://127.0.0.1:8080";

    /// <summary>Son nom pour Windows.</summary>
    public const string Name = "Messagerie essai";

    public static string Data { get; } = Environment.GetEnvironmentVariable("MESSAGERIE_DIR") ?? Under;
#else
    public static string Server => "https://messagerie.arthurp.fr";

    public const string Name = "Messagerie";

    public static string Data { get; } = Under;
#endif

    private static string Under => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), Name);
}
