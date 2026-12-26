namespace Messagerie.Tests;

public class MomentsTest
{
    private static (string, string)[] At(string now) =>
        [.. Moments.Near(DateTime.Parse(now)).Select(one => (one.Name, one.At.ToString("yyyy-MM-ddTHH:mm")))];

    [Fact]
    public void SuggestsNearAndUsefulTimes()
    {
        // Vendredi.
        Assert.Equal(
            [(Words.Tonight, "2026-12-25T20:00"), (Words.Tomorrow, "2026-12-26T08:00"), (Words.Monday, "2026-12-28T08:00")],
            At("2026-12-25T19:30:59"));
        Assert.Equal([Words.Tomorrow, Words.Monday], At("2026-12-25T19:31").Select(one => one.Item1));
        Assert.Equal(
            [(Words.ThisMorning, "2026-12-25T08:00"), (Words.Tonight, "2026-12-25T20:00"), (Words.Monday, "2026-12-28T08:00")],
            At("2026-12-25T04:59"));
        // Dimanche, lundi est déjà « demain ».
        Assert.Equal([Words.Tonight, Words.Tomorrow], At("2026-12-27T10:00").Select(one => one.Item1));
        Assert.Equal((Words.NextMonday, "2027-01-04T08:00"), At("2026-12-28T10:00")[^1]);
    }

    [Theory]
    [InlineData("👍", true)]
    [InlineData("❤️", true)]
    [InlineData("👨‍👩‍👧", true)]
    [InlineData("1️⃣", true)]
    [InlineData("🇫🇷", true)]
    [InlineData("👩🏼", true)]
    [InlineData("", false)]
    [InlineData("a", false)]
    [InlineData("ok", false)]
    [InlineData("👍👍", false)]
    [InlineData("👍 ", false)]
    [InlineData("1", false)]
    [InlineData("é", false)]
    public void OneEmojiAndOnlyOne(string text, bool one) => Assert.Equal(one, Emojis.IsOne(text));
}
