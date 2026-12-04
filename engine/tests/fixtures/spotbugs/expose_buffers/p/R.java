package p;

import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.IntBuffer;
import java.nio.LongBuffer;

public class R {
  private byte[] bytes = new byte[4];
  private char[] chars = new char[4];
  private int[] ints = new int[4];
  private long[] longs = new long[4];
  private ByteBuffer buf = ByteBuffer.allocate(4);
  private String text = "x";
  public byte[] open = new byte[4];
  private static byte[] SB = new byte[4];
  private static ByteBuffer SBUF = ByteBuffer.allocate(4);

  public ByteBuffer wrap() {
    return ByteBuffer.wrap(bytes);
  }

  public ByteBuffer wrapRange() {
    return ByteBuffer.wrap(bytes, 0, 2);
  }

  public CharBuffer wrapChars() {
    return CharBuffer.wrap(chars);
  }

  public IntBuffer wrapInts() {
    return IntBuffer.wrap(ints);
  }

  public LongBuffer wrapLongs() {
    return LongBuffer.wrap(longs);
  }

  public CharBuffer wrapText() {
    return CharBuffer.wrap(text);
  }

  public ByteBuffer dup() {
    return buf.duplicate();
  }

  public ByteBuffer slice() {
    return buf.slice();
  }

  public ByteBuffer readOnly() {
    return buf.asReadOnlyBuffer();
  }

  public ByteBuffer whole() {
    return buf;
  }

  public ByteBuffer viaLocal() {
    ByteBuffer b = ByteBuffer.wrap(bytes);
    return b;
  }

  public ByteBuffer openWrap() {
    return ByteBuffer.wrap(open);
  }

  public ByteBuffer staticFromInstance() {
    return ByteBuffer.wrap(SB);
  }

  public static ByteBuffer staticWrap() {
    return ByteBuffer.wrap(SB);
  }

  public static ByteBuffer staticDup() {
    return SBUF.duplicate();
  }

  ByteBuffer packageWrap() {
    return ByteBuffer.wrap(bytes);
  }

  public ByteBuffer twice(boolean f) {
    if (f) {
      return ByteBuffer.wrap(bytes);
    }
    return ByteBuffer.wrap(bytes, 1, 1);
  }

  public ByteBuffer dupThenSlice() {
    return buf.duplicate().slice();
  }

  public ByteBuffer wrapThis() {
    return ByteBuffer.wrap(this.bytes);
  }
}
