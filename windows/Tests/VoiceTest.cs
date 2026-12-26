namespace Messagerie.Tests;

public class VoiceTest
{
    [Fact]
    public void AVoiceFitsInFewBars()
    {
        Assert.Equal(new byte[Voice.Bars], Voice.Summarized([]));
        Assert.Equal(Enumerable.Repeat((byte)7, Voice.Bars), Voice.Summarized([7]));
        var levels = Enumerable.Range(0, Voice.Bars * 10).Select(one => (byte)(one % 10 == 3 ? one / 10 : 0)).ToArray();
        Assert.Equal(Enumerable.Range(0, Voice.Bars).Select(one => (byte)one), Voice.Summarized(levels));
        Assert.Equal(Voice.Bars, Voice.Summarized([.. Enumerable.Repeat((byte)1, 100)]).Length);
    }

    /// <summary>Les mêmes barres que sur Android et sur le site.</summary>
    [Theory]
    [InlineData(0, 0)]
    [InlineData(0.25, 110)]
    [InlineData(1, 219)]
    // Un micro saturé, ou cassé.
    [InlineData(1.5, 255)]
    [InlineData(9, 255)]
    [InlineData(double.NaN, 0)]
    public void ALevelStaysWithinBounds(double peak, int level) => Assert.Equal(level, Voice.Level((float)peak));

    [Theory]
    [InlineData(0, "0:00")]
    [InlineData(9.6, "0:09")]
    [InlineData(-1, "0:00")]
    [InlineData(double.NaN, "0:00")]
    [InlineData(65, "1:05")]
    [InlineData(900, "15:00")]
    [InlineData(3_725, "1:02:05")]
    public void AClock(double seconds, string shown) => Assert.Equal(shown, Voice.Clock(seconds));
}
