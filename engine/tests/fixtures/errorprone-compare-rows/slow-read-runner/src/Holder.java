package p;

import java.io.InputStream;

public class Holder extends lib.Base {
  private static class Slow extends InputStream {
    @Override
    public int read() {
      return System.in.hashCode();
    }
  }
}
