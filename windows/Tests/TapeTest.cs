using System.Text;

namespace Messagerie.Tests;

public class TapeTest
{
    private static float[] Tone(double seconds, float loud) =>
        [.. Enumerable.Range(0, (int)(seconds * Tape.Rate)).Select(at => at % 2 == 0 ? loud : -loud)];

    private static byte[] Read(Tape tape)
    {
        using var all = new MemoryStream();
        using var wav = tape.Wav();
        wav.CopyTo(all);
        return all.ToArray();
    }

    [Fact]
    public void WhatWasHeardIsKeptAsAWav()
    {
        var tape = new Tape();
        // Windows donne le son par petits bouts, qui dépassent parfois.
        Assert.True(tape.Hear([0, 0.5f, -0.5f]));
        Assert.True(tape.Hear([1.7f, -1.7f, float.NaN]));
        var wav = Read(tape);
        Assert.Equal(44 + 12, wav.Length);
        Assert.Equal("RIFF", Encoding.ASCII.GetString(wav, 0, 4));
        Assert.Equal(wav.Length - 8, BitConverter.ToInt32(wav, 4));
        Assert.Equal("WAVEfmt ", Encoding.ASCII.GetString(wav, 8, 8));
        Assert.Equal((16, 1, 1), (BitConverter.ToInt32(wav, 16), BitConverter.ToInt16(wav, 20), BitConverter.ToInt16(wav, 22)));
        Assert.Equal((48_000, 96_000), (BitConverter.ToInt32(wav, 24), BitConverter.ToInt32(wav, 28)));
        Assert.Equal((2, 16), (BitConverter.ToInt16(wav, 32), BitConverter.ToInt16(wav, 34)));
        Assert.Equal("data", Encoding.ASCII.GetString(wav, 36, 4));
        Assert.Equal(12, BitConverter.ToInt32(wav, 40));
        short[] samples = [.. Enumerable.Range(0, 6).Select(at => BitConverter.ToInt16(wav, 44 + at * 2))];
        Assert.Equal([0, 16_384, -16_384, 32_767, -32_767, 0], samples);
        // Terminé, il n'écoute plus.
        Assert.False(tape.Hear([1]));
        Assert.Equal(6.0 / Tape.Rate, tape.Seconds);
    }

    [Fact]
    public void EachTenthOfASecondHasItsLevel()
    {
        var tape = new Tape();
        Assert.Empty(tape.Latest);
        tape.Hear(Tone(0.15, 1));
        tape.Hear(Tone(0.15, 0.25f));
        Assert.Equal([Voice.Level(1), Voice.Level(1), Voice.Level(0.25f)], tape.Latest);
        for (var i = 0; i < 10; i++) tape.Hear(Tone(1, 0));
        Assert.Equal(48, tape.Latest.Count);
        Assert.All(tape.Latest, one => Assert.Equal(0, one));
        Assert.Equal(10.3, tape.Seconds, 3);
        Assert.Equal(48, tape.Bars.Length);
        Assert.Equal(Voice.Level(1), tape.Bars[0]);
    }

    [Fact]
    public void ItStopsAtFifteenMinutes()
    {
        var tape = new Tape();
        var minute = Tone(60, 0.1f);
        for (var i = 0; i < 14; i++) Assert.True(tape.Hear(minute));
        Assert.True(tape.Hear(minute.AsSpan(1)));
        Assert.False(tape.Hear([0.1f, 0.1f]));
        Assert.Equal(Voice.Longest, tape.Seconds);
    }
}
