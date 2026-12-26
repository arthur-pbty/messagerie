using System.Net;
using System.Net.Sockets;
using Messagerie.Tests;

namespace Messagerie.Screens;

/// <summary>Le réseau entre l'app et le serveur, qu'un essai peut geler : tout y attend, rien ne se perd.</summary>
internal sealed class Wire : IDisposable
{
    private static readonly Uri Real = new(Computer.Server);
    private readonly TcpListener listener = new(IPAddress.Loopback, 0);
    private volatile bool frozen;

    public Wire()
    {
        listener.Start();
        _ = Accept();
    }

    /// <summary>L'adresse à donner à l'app.</summary>
    public string Server => $"http://{listener.LocalEndpoint}";

    public bool Frozen
    {
        set => frozen = value;
    }

    private async Task Accept()
    {
        while (true) _ = Carry(await listener.AcceptTcpClientAsync());
    }

    private async Task Carry(TcpClient app)
    {
        using (app)
        using (var server = new TcpClient())
        {
            await server.ConnectAsync(Real.Host, Real.Port);
            await Task.WhenAny(Pass(app.GetStream(), server.GetStream()), Pass(server.GetStream(), app.GetStream()));
        }
    }

    private async Task Pass(NetworkStream from, NetworkStream to)
    {
        var some = new byte[64 * 1024];
        while (await from.ReadAsync(some) is > 0 and var read)
        {
            while (frozen) await Task.Delay(20);
            await to.WriteAsync(some.AsMemory(0, read));
        }
    }

    public void Dispose() => listener.Dispose();
}
