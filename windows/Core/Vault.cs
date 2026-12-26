using System.Security.Cryptography;

namespace Messagerie;

/// <summary>
/// La clé qui chiffre les données de l'app. Windows la scelle avec le mot de passe du compte
/// Windows : copier les fichiers de l'app sur un autre ordinateur ne sert à rien.
/// </summary>
public sealed class Vault(string dir, Func<byte[], byte[]> seal, Func<byte[], byte[]> open)
{
    private const int KeyLength = 32;
    private readonly string file = Path.Combine(dir, "key");

    [System.Runtime.Versioning.SupportedOSPlatform("windows")]
    public Vault(string dir) : this(
        dir,
        key => ProtectedData.Protect(key, null, DataProtectionScope.CurrentUser),
        kept => ProtectedData.Unprotect(kept, null, DataProtectionScope.CurrentUser))
    {
    }

    /// <summary>
    /// Rend la clé, ou en fait une. Une clé que Windows ne sait plus lire reste là : c'est
    /// peut-être passager, et l'effacer perdrait tout.
    /// </summary>
    public byte[] Key()
    {
        if (!File.Exists(file)) return Renew();
        var key = open(File.ReadAllBytes(file));
        return key.Length == KeyLength ? key : throw new CryptographicException("cette clé n'est pas la nôtre");
    }

    /// <summary>Efface la clé : ce qu'elle ouvrait est perdu.</summary>
    public void Forget() => File.Delete(file);

    private byte[] Renew()
    {
        var key = RandomNumberGenerator.GetBytes(KeyLength);
        // En deux temps : une coupure ne laisse jamais une moitié de clé.
        var draft = file + ".new";
        using (var stream = File.Create(draft))
        {
            stream.Write(seal(key));
            stream.Flush(flushToDisk: true);
        }
        File.Move(draft, file, overwrite: true);
        return key;
    }
}
