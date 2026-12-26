namespace Messagerie;

/// <summary>Où l'app garde ses données, et à quel serveur elle parle.</summary>
internal static class Place
{
#if DEBUG
    // Une app d'essai ne touche jamais au vrai serveur, ni aux données de l'app installée.
    public static string Server { get; } = Told("MESSAGERIE_SERVER") ?? "http://127.0.0.1:8080";

    /// <summary>Son nom pour Windows.</summary>
    public const string Name = "Messagerie essai";

    public static string Data { get; } = Told("MESSAGERIE_DIR") ?? Under;

    /// <summary>Un essai signe avec la sienne.</summary>
    public static byte[] Key { get; } = Convert.FromBase64String(Told("MESSAGERIE_KEY") ?? "");

    /// <summary>Lancée par Windows, elle n'a que les variables de la personne, et parfois celles d'avant.</summary>
    private static string? Told(string name) =>
        Environment.GetEnvironmentVariable(name) ?? Environment.GetEnvironmentVariable(name, EnvironmentVariableTarget.User);
#else
    public static string Server => "https://messagerie.arthurp.fr";

    public const string Name = "Messagerie";

    public static string Data { get; } = Under;

    /// <summary>La clé publique d'Arthur : elle signe les nouvelles versions. L'autre moitié n'est que chez lui.</summary>
    public static byte[] Key { get; } = Convert.FromBase64String(
        "MIICCgKCAgEAtoKd2DpZajDB6waLR0X+b/rigqiZ23JLB57i93aksAVL9PnAp3YytuGvAXwzyW5kXSnGO5Cf0ZeIc312yPnifYbQVMJFVSI+r8AVSLsQEMFE" +
        "mxAKsBWz0CSzfdQXYVtDW/Qa4cjDK7Qm+vXNl/9yemmc6AACKuAVSx2SaAMmMbvR2HydD5NxFufdhhk39L08c9O4l8z3m4XepniBhbmrkE5mv3d41GceuEHw" +
        "zpO3/oM06zodYhWIOLSampX/WohcCu0aOOvAl+OXEPopQhkN/bR0a9MHYSAzXilOBrb2VkSVXLDBzSoKRtEK5YHjssgMUyG5jZ02xaLDrOdt6OVhYJRosnY+" +
        "7fbkC6lrspXJwH83FcW75VC7VU4IfbZCnfiZdlyh6senfJJmZuisBaWyF149JVi7hsuBSHnC91zP5B6zjmlT+K05JkZmtv2F1rFeWMbMQLuR2cisTfwJnxyc" +
        "aBqv8AhnSL/rSCQT9IwPfPE18NGwobmSFE8MKjJcCZE/AU5B5IwLF9TVcqZCcH4LUX/N3r124IUWrcqNKXKYlSxKcOnne8+8XRYoeLtTvvjf/1qbTN6KpVCF" +
        "8Ele66Jv1FzXcgEkGcPKNcuQ9ssr/HfR0xarjx65mGfYQrlkVM5+uGMTkwVbxrzwo58O1eNdR1tGcuM7/u0mLQEEvlWoiWMCAwEAAQ==");
#endif

    /// <summary>Donnée par `windows/publish.sh`.</summary>
    public static uint Version { get; } = (uint)typeof(Place).Assembly.GetName().Version!.Build;

    private static string Under => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), Name);
}
