using Messagerie.Native;

namespace Messagerie.Tests;

public class WordsTest
{
    private static long At(string text) => new DateTimeOffset(DateTime.Parse(text)).ToUnixTimeSeconds();

    [Fact]
    public void DaysCountMidnights()
    {
        var now = At("2026-12-25T00:30");
        Assert.Equal("Aujourd'hui", Dates.Day(At("2026-12-25T00:10"), now));
        Assert.Equal("Hier", Dates.Day(At("2026-12-24T23:50"), now));
        Assert.Equal("Mardi", Dates.Day(At("2026-12-22T12:00"), now));
        Assert.Equal("Mardi 1 décembre", Dates.Day(At("2026-12-01T12:00"), now));
        Assert.Equal("31 décembre 2025", Dates.Day(At("2025-12-31T12:00"), now));
        // L'horloge de l'autre appareil avance un peu.
        Assert.Equal("Aujourd'hui", Dates.Day(At("2026-12-26T00:01"), now));
    }

    [Fact]
    public void TheListIsShorter()
    {
        var now = At("2026-12-25T12:00");
        Assert.Equal("09:05", Dates.Short(At("2026-12-25T09:05"), now));
        Assert.Equal("hier", Dates.Short(At("2026-12-24T09:05"), now));
        Assert.Equal("mardi", Dates.Short(At("2026-12-22T09:05"), now));
        Assert.Equal("1 nov.", Dates.Short(At("2026-11-01T09:05"), now));
        Assert.Equal("31/12/2025", Dates.Short(At("2025-12-31T09:05"), now));
    }

    [Fact]
    public void Moments()
    {
        var now = At("2026-12-25T12:00");
        Assert.Equal("aujourd'hui à\u00A020:00", Dates.Moment(At("2026-12-25T20:00"), now));
        Assert.Equal("demain à\u00A08:00", Dates.Moment(At("2026-12-26T08:00"), now));
        Assert.Equal("le lundi 28 décembre à\u00A08:05", Dates.Moment(At("2026-12-28T08:05"), now));
        Assert.Equal("le vendredi 1 janvier 2027 à\u00A00:00", Dates.Moment(At("2027-01-01T00:00"), now));
    }

    [Fact]
    public void Lengths()
    {
        Assert.Equal("45\u00A0s", Dates.Length(45));
        Assert.Equal("12\u00A0min", Dates.Length(12 * 60 + 30));
        Assert.Equal("1\u00A0h\u00A005", Dates.Length(3_600 + 5 * 60));
        Assert.Equal("1\u00A0heure", Dates.Duration(3_600));
        Assert.Equal("7\u00A0jours", Dates.Duration(7 * 86_400));
        Assert.Equal("90\u00A0secondes", Dates.Duration(90));
    }

    [Fact]
    public void LastSeen()
    {
        var now = At("2026-12-25T12:00");
        Assert.Equal("Utilisé à l'instant", Dates.LastSeen(now - 60, now));
        Assert.Equal("Utilisé il y a 1 heure", Dates.LastSeen(now - 3_700, now));
        Assert.Equal("Utilisé hier", Dates.LastSeen(now - 30 * 3_600, now));
        Assert.Equal("Utilisé il y a 3 mois", Dates.LastSeen(now - 100 * 86_400, now));
        // Cette horloge retarde.
        Assert.Equal("Utilisé à l'instant", Dates.LastSeen(now + 60, now));
    }

    [Fact]
    public void WhatRemains()
    {
        Assert.Equal("Encore 9 min 59 s", Dates.Remaining(599));
        Assert.Equal("Encore 10 min", Dates.Remaining(600));
        Assert.Equal("Encore 5 s", Dates.Remaining(5));
    }

    [Fact]
    public void Sizes()
    {
        Assert.Equal("0\u00A0octet", Words.Size(0));
        Assert.Equal("12\u00A0octets", Words.Size(12));
        Assert.Equal("1,2\u00A0Mo", Words.Size(1_258_291));
        Assert.Equal("1\u00A0Mo", Words.Size(1_048_500));
        Assert.Equal("35\u00A0Ko", Words.Size(35 * 1_024));
    }

    [Fact]
    public void EveryErrorSaysSomething()
    {
        Assert.Equal(Words.ErrorCredentialsRecover, Words.Error("invalid_credentials", Asked.Recovery));
        Assert.Equal(Words.ErrorCredentialsPassword, Words.Error("invalid_credentials", Asked.Password));
        Assert.Equal(Words.ErrorCredentialsLogin, Words.Error("invalid_credentials", Asked.Login));
        Assert.Equal(Words.ErrorOther, Words.Error("jamais vu"));
    }

    [Fact]
    public void LinksWithoutTheirPunctuation()
    {
        static string[] Found(string text) => [.. Links.In(text).Select(one => text[one])];
        Assert.Equal(["https://a.fr/b"], Found("Regarde (https://a.fr/b)."));
        Assert.Equal(["https://a.fr/b_(c)"], Found("https://a.fr/b_(c) !"));
        Assert.Equal(["http://a.fr", "https://b.fr?x=1"], Found("http://a.fr, https://b.fr?x=1…"));
        Assert.Empty(Found("xhttps://a.fr https:// javascript:alert(1)"));
        Assert.Equal(["https://a.fr/"], Found("https://a.fr/\u202Egnp.exe"));
    }

    [Fact]
    public void Invitations()
    {
        const string server = "https://messagerie.arthurp.fr";
        Assert.Equal("abc", Links.Invitation($"{server}/#ami/abc", server));
        // Tout le message de l'ami, collé.
        Assert.Equal("abc", Links.Invitation($"Ajoute-moi sur Messagerie. {server}/#ami/abc \n", server));
        Assert.Null(Links.Invitation($"{server}/", server));
        Assert.Null(Links.Invitation($"{server}/#ami/", server));
        Assert.Null(Links.Invitation("https://ailleurs.fr/#ami/abc", server));
        Assert.Null(Links.Invitation($"{server}.ailleurs.fr/#ami/abc", server));
    }

    [Fact]
    public void EachIdHasItsOwnLining()
    {
        var tiles = Lining.Tiles("23ZZ-2222");
        Assert.Equal(Lining.Rows * Lining.Columns, tiles.Length);
        Assert.Equal([false, false, false, false, false], tiles[..5]);
        Assert.Equal([true, false, false, false, false], tiles[5..10]);
        // Z vaut 29, soit 11101.
        Assert.Equal([true, false, true, true, true], tiles[10..15]);
        Assert.NotEqual(tiles, Lining.Tiles("32ZZ-2222"));
    }

    private static CallNow Now(Stage stage, Reason? reason = null, long? since = null) =>
        new("a", "b", false, false, stage, reason, since, true, false, true, true, false, null);

    [Fact]
    public void HowACallGoes()
    {
        Assert.Equal("Appel…", Words.CallStatus(Now(Stage.Calling), "Léa"));
        Assert.Equal("Connexion…", Words.CallStatus(Now(Stage.Connecting), "Léa"));
        Assert.Equal("", Words.CallStatus(Now(Stage.Talking, since: 1), "Léa"));
        Assert.Equal("Connexion coupée. Ça revient…", Words.CallStatus(Now(Stage.Interrupted, since: 1), "Léa"));
        (Reason, string)[] ends =
        [
            // Celui qui appelle n'apprend pas qu'on a refusé.
            (Reason.Declined, "Pas de réponse"), (Reason.NoAnswer, "Pas de réponse"), (Reason.Busy, "Léa est déjà en appel"),
            (Reason.Failed, "L'appel n'a pas pu passer"), (Reason.Lost, "L'appel a été coupé"),
            (Reason.Ended, "Appel terminé"), (Reason.Cancelled, "Appel terminé"), (Reason.Elsewhere, "Appel terminé"),
        ];
        foreach (var (reason, told) in ends) Assert.Equal(told, Words.CallStatus(Now(Stage.Over, reason), "Léa"));
        Assert.All(Enum.GetValues<CallProblem>(), one => Assert.NotEmpty(Words.CallTrouble(one)));
    }
}
