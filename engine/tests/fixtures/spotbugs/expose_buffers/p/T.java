package p;

import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.DoubleBuffer;
import java.nio.FloatBuffer;
import java.nio.ShortBuffer;

public class T {
  private final byte[] fixed = {1, 2};
  protected byte[] shared = new byte[2];
  private short[] shorts = new short[2];
  private float[] floats = new float[2];
  private double[] doubles = new double[2];
  private static final byte[] CONST = {1};
  private static ByteBuffer held;
  private ByteBuffer kept;

  public ByteBuffer fixedWrap() {
    return ByteBuffer.wrap(fixed);
  }

  public ByteBuffer sharedWrap() {
    return ByteBuffer.wrap(shared);
  }

  public ShortBuffer shortsWrap() {
    return ShortBuffer.wrap(shorts);
  }

  public FloatBuffer floatsWrap() {
    return FloatBuffer.wrap(floats);
  }

  public DoubleBuffer doublesWrap() {
    return DoubleBuffer.wrap(doubles);
  }

  public static ByteBuffer constWrap() {
    return ByteBuffer.wrap(CONST);
  }

  protected ByteBuffer protectedWrap() {
    return ByteBuffer.wrap(shared);
  }

  public synchronized ByteBuffer lockedWrap() {
    return ByteBuffer.wrap(shared);
  }

  public static synchronized void store(byte[] data) {
    held = ByteBuffer.wrap(data);
  }

  public synchronized void keep(byte[] data) {
    kept = ByteBuffer.wrap(data);
  }

  public void keepChars(char[] data, CharBuffer[] out) {
    out[0] = CharBuffer.wrap(data);
  }

  public static class In {
    private byte[] b = new byte[1];

    public ByteBuffer wrap() {
      return ByteBuffer.wrap(b);
    }
  }

  public enum E {
    A;
    private final byte[] b = new byte[1];

    public ByteBuffer wrap() {
      return ByteBuffer.wrap(b);
    }
  }

  public record Rec(byte[] data) {
    public ByteBuffer wrap() {
      return ByteBuffer.wrap(data);
    }
  }
}
