using System.Net;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;

namespace Messagerie.Tests;

/// <summary>Le site, qui propose une nouvelle version de l'app signée par une clé d'essai. Rien d'autre.</summary>
internal sealed class Site : IDisposable
{
    private readonly TcpListener listener = new(IPAddress.Loopback, 0);
    private readonly RSA key = RSA.Create(2048);
    private volatile string announced = "";

    public Site()
    {
        listener.Start();
        _ = Accept();
    }

    /// <summary>L'adresse à donner à l'app.</summary>
    public string Server => $"http://{listener.LocalEndpoint}";

    public byte[] Key => key.ExportRSAPublicKey();

    /// <summary>Ce que le téléchargement rend, quoi que l'annonce promette.</summary>
    public byte[] App { private get; set; } = [];

    /// <summary>Avant de rendre l'app, attend que l'essai le permette.</summary>
    public Task Ready { private get; set; } = Task.CompletedTask;

    public void Publish(int version, byte[] app)
    {
        App = app;
        var text = $"Messagerie pour Windows\n{version}\n{app.Length}\n{Convert.ToHexStringLower(SHA256.HashData(app))}\n";
        var signature = key.SignData(Encoding.UTF8.GetBytes(text), HashAlgorithmName.SHA256, RSASignaturePadding.Pkcs1);
        announced = $"{Convert.ToBase64String(signature)}\n{text}";
    }

    private async Task Accept()
    {
        try
        {
            while (true) _ = Answer(await listener.AcceptTcpClientAsync());
        }
        // L'essai est fini.
        catch (Exception over) when (over is SocketException or ObjectDisposedException)
        {
        }
    }

    private async Task Answer(TcpClient asked)
    {
        using (asked)
        {
            var stream = asked.GetStream();
            using var reader = new StreamReader(stream);
            var path = (await reader.ReadLineAsync())?.Split(' ')[1];
            while (!string.IsNullOrEmpty(await reader.ReadLineAsync()))
            {
            }
            var body = path switch
            {
                "/windows/annonce.txt" when announced != "" => Encoding.UTF8.GetBytes(announced),
                "/windows/Messagerie-installer.exe" => App,
                _ => null,
            };
            var head = $"HTTP/1.1 {(body == null ? "404 Not Found" : "200 OK")}\r\ncontent-length: {body?.Length ?? 0}\r\nconnection: close\r\n\r\n";
            await stream.WriteAsync(Encoding.ASCII.GetBytes(head));
            if (body == null) return;
            if (path!.EndsWith(".exe"))
            {
                // La moitié, puis le reste : l'app doit montrer où elle en est.
                await stream.WriteAsync(body.AsMemory(0, body.Length / 2));
                await stream.FlushAsync();
                await Ready;
                await stream.WriteAsync(body.AsMemory(body.Length / 2));
            }
            else await stream.WriteAsync(body);
        }
    }

    public void Dispose()
    {
        listener.Dispose();
        key.Dispose();
    }
}
