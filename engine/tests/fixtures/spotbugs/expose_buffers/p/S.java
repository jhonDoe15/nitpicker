package p;

import java.nio.ByteBuffer;
import java.nio.CharBuffer;

public class S {
  private ByteBuffer buf;
  private CharBuffer cb;
  private static ByteBuffer SBUF;
  public ByteBuffer open;

  public S(byte[] data) {
    buf = ByteBuffer.wrap(data);
  }

  public S(byte[] data, int n) {
    this.buf = ByteBuffer.wrap(data, 0, n);
  }

  public void set(byte[] data) {
    buf = ByteBuffer.wrap(data);
  }

  public void setChars(char[] data) {
    cb = CharBuffer.wrap(data);
  }

  public void setText(String data) {
    cb = CharBuffer.wrap(data);
  }

  public void setBuf(ByteBuffer b) {
    buf = b;
  }

  public void setDup(ByteBuffer b) {
    buf = b.duplicate();
  }

  public void setOpen(byte[] data) {
    open = ByteBuffer.wrap(data);
  }

  public static void setStatic(byte[] data) {
    SBUF = ByteBuffer.wrap(data);
  }

  public void setStaticFromInstance(byte[] data) {
    SBUF = ByteBuffer.wrap(data);
  }

  public void viaLocal(byte[] data) {
    ByteBuffer b = ByteBuffer.wrap(data);
    buf = b;
  }

  void packageSet(byte[] data) {
    buf = ByteBuffer.wrap(data);
  }

  public void copy(byte[] data) {
    buf = ByteBuffer.wrap(data.clone());
  }
}
