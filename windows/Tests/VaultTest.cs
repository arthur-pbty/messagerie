using System.Security.Cryptography;

namespace Messagerie.Tests;

public sealed class VaultTest : IDisposable
{
    private readonly string dir = Directory.CreateTempSubdirectory("messagerie-").FullName;

    public void Dispose() => Directory.Delete(dir, recursive: true);

    /// <summary>Le vrai coffre sous Windows ; ailleurs, un qui sait aussi dire non.</summary>
    private Vault Vault() => OperatingSystem.IsWindows() ? new(dir) : new(dir, Fake.Seal, Fake.Open);

    [Fact]
    public void TheKeyStays()
    {
        var key = Vault().Key();
        Assert.Equal(32, key.Length);
        Assert.Equal(key, Vault().Key());
        // Ce qui est sur le disque n'est pas la clé.
        Assert.DoesNotContain(Convert.ToHexString(key), Convert.ToHexString(File.ReadAllBytes(Path.Combine(dir, "key"))));
        Assert.Equal(["key"], Directory.GetFiles(dir).Select(Path.GetFileName));
    }

    [Fact]
    public void ADamagedKeyErasesNothing()
    {
        _ = Vault().Key();
        var file = Path.Combine(dir, "key");
        var damaged = File.ReadAllBytes(file);
        damaged[^1] ^= 1;
        File.WriteAllBytes(file, damaged);
        Assert.ThrowsAny<CryptographicException>(() => Vault().Key());
        Assert.Equal(damaged, File.ReadAllBytes(file));
    }

    [Fact]
    public void AForgottenKeyIsReplaced()
    {
        var before = Vault().Key();
        Vault().Forget();
        Assert.NotEqual(before, Vault().Key());
    }

    [Fact]
    public void ACutDuringTheWritingLeavesNoHalfKey()
    {
        File.WriteAllBytes(Path.Combine(dir, "key.new"), [1, 2, 3]);
        var key = Vault().Key();
        Assert.Equal(key, Vault().Key());
    }
}

/// <summary>Un coffre d'essai, pour les systèmes sans celui de Windows.</summary>
internal static class Fake
{
    private static readonly byte[] Secret = new byte[32];

    public static byte[] Seal(byte[] key)
    {
        using var aes = new AesGcm(Secret, 16);
        var (hidden, tag) = (new byte[key.Length], new byte[16]);
        aes.Encrypt(new byte[12], key, hidden, tag);
        return [.. hidden, .. tag];
    }

    public static byte[] Open(byte[] sealedKey)
    {
        using var aes = new AesGcm(Secret, 16);
        var key = new byte[sealedKey.Length - 16];
        aes.Decrypt(new byte[12], sealedKey[..^16], sealedKey[^16..], key);
        return key;
    }
}
