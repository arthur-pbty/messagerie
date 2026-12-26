using Messagerie.Native;

namespace Messagerie.Tests;

public class FormTest
{
    private static async Task<Form> Refused(Computer pc, Asked asked, string code)
    {
        pc.Until("prête", session => session.Stage == Session.Stages.Ready);
        var form = pc.Get(session => new Form(session, asked));
        Assert.False(await pc.Do(_ => form.Submit(_ => throw new Failure.Refused(code))));
        return form;
    }

    [Fact]
    public async Task EachErrorGoesUnderItsField()
    {
        using var pc = new Computer();
        Assert.Equal(Words.Error("invalid_name"), (await Refused(pc, Asked.Other, "invalid_name")).Name);
        Assert.Equal(Words.Error("invalid_account_id"), (await Refused(pc, Asked.Login, "invalid_account_id")).Id);
        Assert.Equal(Words.Error("invalid_recovery_code"), (await Refused(pc, Asked.Recovery, "invalid_recovery_code")).Code);
        Assert.Equal(Words.Error("password_too_short"), (await Refused(pc, Asked.Other, "password_too_short")).Password);
        Assert.Equal(Words.ErrorCredentialsPassword, (await Refused(pc, Asked.Password, "invalid_credentials")).Password);

        // On ne sait pas lequel des deux est faux : l'erreur est celle du formulaire.
        var login = await Refused(pc, Asked.Login, "invalid_credentials");
        Assert.Equal((Words.ErrorCredentialsLogin, null, null), (login.Failure, login.Id, login.Password));
    }

    [Fact]
    public async Task ANewTryForgetsTheError()
    {
        using var pc = new Computer();
        var form = await Refused(pc, Asked.Other, "invalid_name");
        pc.Do(session => session.Notice = "Ancienne nouvelle");
        var seen = new List<string?>();
        pc.Do(_ => form.PropertyChanged += (_, change) => { if (change.PropertyName == nameof(Form.Name)) seen.Add(form.Name); });
        // La même erreur doit se faire entendre une seconde fois.
        Assert.False(await pc.Do(_ => form.Submit(_ => throw new Failure.Refused("invalid_name"))));
        Assert.Equal([null, Words.Error("invalid_name")], seen);
        Assert.Null(pc.Get(session => session.Notice));
        Assert.True(await pc.Do(_ => form.Submit(_ => Task.CompletedTask)));
        Assert.Null(form.Name);
    }

    [Fact]
    public async Task OnlyOneAtATime()
    {
        using var pc = new Computer();
        pc.Until("prête", session => session.Stage == Session.Stages.Ready);
        var form = pc.Get(session => new Form(session));
        var held = new TaskCompletionSource();
        var first = pc.Do(_ => form.Submit(_ => held.Task));
        Assert.True(pc.Get(session => session.Busy));
        Assert.False(await pc.Do(_ => form.Submit(_ => throw new Failure.Refused("server"))));
        Assert.Null(form.Failure);
        held.SetResult();
        Assert.True(await first);
        Assert.False(pc.Get(session => session.Busy));
    }
}
