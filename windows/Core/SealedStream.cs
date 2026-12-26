using Messagerie.Native;

namespace Messagerie;

/// <summary>Un fichier gardé, déchiffré à mesure qu'on le lit. Jamais écrit en clair sur le disque.</summary>
public sealed class SealedStream(Contents contents) : Stream
{
    private const int Piece = 256 * 1024;

    /// <summary>Le dernier morceau lu : Windows en demande souvent de tout petits, à la suite.</summary>
    private byte[] piece = [];
    private long start;

    public override bool CanRead => true;

    public override bool CanSeek => true;

    public override bool CanWrite => false;

    public override long Length { get; } = contents.Size();

    public override long Position { get; set => field = value >= 0 ? value : throw new IOException(); }

    public override int Read(byte[] buffer, int offset, int count) => Read(buffer.AsSpan(offset, count));

    public override int Read(Span<byte> buffer)
    {
        if (Position >= Length || buffer.IsEmpty) return 0;
        if (Position < start || Position >= start + piece.Length)
        {
            try
            {
                piece = contents.Read(Position, Piece);
            }
            catch (Failure.Refused damaged)
            {
                throw new IOException(damaged.code, damaged);
            }
            start = Position;
        }
        var from = piece.AsSpan((int)(Position - start));
        var count = Math.Min(from.Length, buffer.Length);
        from[..count].CopyTo(buffer);
        Position += count;
        return count;
    }

    public override long Seek(long offset, SeekOrigin origin) => Position = origin switch
    {
        SeekOrigin.Begin => offset,
        SeekOrigin.Current => Position + offset,
        _ => Length + offset,
    };

    public override void Flush()
    {
    }

    public override void SetLength(long value) => throw new NotSupportedException();

    public override void Write(byte[] buffer, int offset, int count) => throw new NotSupportedException();

    protected override void Dispose(bool disposing)
    {
        if (disposing) contents.Dispose();
        base.Dispose(disposing);
    }
}
