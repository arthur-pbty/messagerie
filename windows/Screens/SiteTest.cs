using Messagerie.Native;
using Messagerie.Tests;

namespace Messagerie.Screens;

/// <summary>L'app face au site, ouvert dans Chrome sur un autre ordinateur. Mené par `web/tests/e2e/windows.spec.ts`.</summary>
public sealed class SiteTest
{
    [Fact]
    public async Task TheyCallEachOther()
    {
        var secret = Environment.GetEnvironmentVariable("MESSAGERIE_LINK");
        Assert.SkipWhen(secret == null, "c'est « windows/run.sh site » qui lance cet essai");
        var me = new Computer();
        await me.SignUp("Léa");
        me.Do(session => session.OpenLink(secret));
        me.Until("l'invitation", session => session.Invitation is Received.Open);
        me.Do(session => session.Accept());
        me.Until("la discussion", session => session.Conversations.Count == 1);
        me.Do(session => session.Close());

        using var desk = Talk.Opened(me, null, null, [CallsTest.Pretend]);
        desk.Click(Words.CallVideo);
        desk.See("Image de Zoé");
        CallsTest.Moves(desk);
        CallsTest.Loud(desk);
        // Le temps que le site ait compté notre son et nos images.
        Thread.Sleep(4_000);
        desk.Click(Words.CallMute);
        Thread.Sleep(3_000);
        desk.Click(Words.CallHangUp);
        desk.See("Appel terminé");
        // Il se ferme tout seul.
        desk.Gone("Appel terminé");
        desk.See("Zoé t'appelle");
        desk.Click(Words.CallAnswer);
        CallsTest.Talking(desk);
        CallsTest.Loud(desk);
        desk.See("Appel terminé");
    }
}
