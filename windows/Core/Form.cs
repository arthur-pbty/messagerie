using Messagerie.Native;

namespace Messagerie;

/// <summary>Un formulaire : ce qu'il demande, et ce qui n'allait pas la dernière fois.</summary>
public sealed class Form(Session session, Asked asked = Asked.Other) : Observable
{
    private string? code;

    /// <summary>L'erreur de chaque champ.</summary>
    public string? Name => Of(nameof(Name));

    public string? Id => Of(nameof(Id));

    public string? Code => Of(nameof(Code));

    public string? Password => Of(nameof(Password));

    /// <summary>Celle qui ne vient d'aucun champ en particulier.</summary>
    public string? Failure => Of(nameof(Failure));

    private string? Of(string entry) => code != null && entry == Entry ? Words.Error(code, asked) : null;

    private string Entry => code switch
    {
        "invalid_credentials" when asked == Asked.Password => nameof(Password),
        "invalid_name" => nameof(Name),
        "invalid_account_id" => nameof(Id),
        "invalid_recovery_code" => nameof(Code),
        _ when code?.StartsWith("password_", StringComparison.Ordinal) == true => nameof(Password),
        _ => nameof(Failure),
    };

    private void Show(string? error)
    {
        if (code != null)
        {
            var before = Entry;
            code = null;
            Changed(before);
        }
        if (error == null) return;
        code = error;
        Changed(Entry);
    }

    /// <summary>`true` si le moteur a accepté.</summary>
    public async Task<bool> Submit(Func<Engine, Task> work)
    {
        if (session.Busy) return false;
        Show(null);
        session.Notice = null;
        var error = await session.Submit(work);
        Show(error);
        return error == null;
    }
}
