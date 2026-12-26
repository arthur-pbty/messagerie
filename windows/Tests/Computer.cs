using System.Security.Cryptography;
using System.Collections.Concurrent;
using Messagerie.Native;

namespace Messagerie.Tests;

/// <summary>Le fil de l'écran : tout ce que fait la session y passe, dans l'ordre.</summary>
internal sealed class ScreenThread : SynchronizationContext, IDisposable
{
    private readonly BlockingCollection<Action> work = [];
    private readonly Thread thread;
    private Exception? broken;

    public ScreenThread()
    {
        thread = new(() =>
        {
            SetSynchronizationContext(this);
            foreach (var one in work.GetConsumingEnumerable())
            {
                try
                {
                    one();
                }
                catch (Exception error)
                {
                    broken ??= error;
                }
            }
        })
        { IsBackground = true };
        thread.Start();
    }

    public override void Post(SendOrPostCallback callback, object? state)
    {
        if (!work.IsAddingCompleted) work.Add(() => callback(state));
    }

    public T Do<T>(Func<T> what)
    {
        var done = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        Post(_ =>
        {
            try
            {
                done.SetResult(what());
            }
            catch (Exception error)
            {
                done.SetException(error);
            }
        }, null);
        return done.Task.GetAwaiter().GetResult();
    }

    /// <summary>Ce qui a échoué sans que personne ne l'attende.</summary>
    public void Dispose()
    {
        work.CompleteAdding();
        thread.Join();
        if (broken != null) throw new InvalidOperationException("l'app se serait arrêtée", broken);
    }
}

/// <summary>Un ordinateur neuf avec l'app, contre le serveur d'essai.</summary>
internal sealed class Computer : IDisposable
{
    public const string Password = "trois petits pois verts";
    private static readonly TimeSpan Longest = TimeSpan.FromSeconds(20);
    public static string Server => Environment.GetEnvironmentVariable("MESSAGERIE_SERVER") ?? "http://127.0.0.1:8498";
    private readonly ScreenThread screen = new();
    private readonly string server;

    public string Dir { get; } = Directory.CreateTempSubdirectory("messagerie-").FullName;

    public Session Session { get; private set; }

    public Computer(string? server = null)
    {
        this.server = server ?? Server;
        Session = Start();
    }

    private Session Start()
    {
        var vault = OperatingSystem.IsWindows() ? new Vault(Dir) : new(Dir, Fake.Seal, Fake.Open);
        return screen.Do(() =>
        {
            var session = new Session(Dir, server, "PC d'essai", vault, work => screen.Post(_ => work(), null));
            session.SetActive(true);
            session.Open();
            return session;
        });
    }

    public void Restart()
    {
        Do(session => session.Close());
        Session = Start();
    }

    public void Do(Action<Session> what) => screen.Do(() =>
    {
        what(Session);
        return true;
    });

    public T Get<T>(Func<Session, T> what) => screen.Do(() => what(Session));

    public Task<T> Do<T>(Func<Session, Task<T>> what) => screen.Do(() => what(Session));

    public Task Do(Func<Session, Task> what) => screen.Do(() => what(Session));

    public void Until(string what, Func<Session, bool> seen)
    {
        var end = DateTime.UtcNow + Longest;
        while (!Get(seen))
        {
            var top = Get(session => $"{session.Stage}, {session.Screens[^1]}, {session.Notice}");
            Assert.True(DateTime.UtcNow < end, $"jamais vu : {what}. À la place : {top}");
            Thread.Sleep(20);
        }
    }

    public T Until<T>(string what, Func<Session, T?> found) where T : class
    {
        Until(what, session => found(session) != null);
        return Get(found)!;
    }

    /// <summary>Crée un compte et confirme son code.</summary>
    public async Task<Account> SignUp(string name)
    {
        Until("prête", session => session.Stage == Session.Stages.Ready);
        Assert.Null(await Do(session => session.Submit(engine => engine.Register(name, Password))));
        Assert.Null(await Do(session => session.Attempt(engine => engine.ConfirmCode())));
        return Until("le compte", session => session.Account is { UnconfirmedCode: null } account ? account : null);
    }

    public async Task<string> Invite()
    {
        Invitation? made = null;
        Assert.Null(await Do(session => session.Attempt(async engine => made = await engine.Invite())));
        return made!.Secret;
    }

    /// <summary>Devient ami avec `other`. Rend l'ID de leur discussion.</summary>
    public async Task<string> Befriend(Computer other)
    {
        await SignUp("Léa");
        var secret = await Invite();
        await other.SignUp("Tom");
        other.Do(session => session.OpenLink(secret));
        other.Until("l'invitation", session => session.Invitation is Received.Open);
        other.Do(session => session.Accept());
        return Until("l'ami", session => session.Conversations is [{ } one] ? one.Id : null);
    }

    /// <summary>La discussion ouverte à l'écran, et de quoi y écrire.</summary>
    public (Discussion Discussion, Composer Composer) Talk(string id) => Get(session =>
    {
        var discussion = session.Discuss(id);
        session.Listen(discussion);
        discussion.Load();
        return (discussion, new Composer(session, discussion, id));
    });

    public void Dispose()
    {
        Do(session => session.Close());
        screen.Dispose();
        try
        {
            Directory.Delete(Dir, recursive: true);
        }
        catch (IOException)
        {
            // Windows : le moteur finit de fermer sa base.
        }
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
