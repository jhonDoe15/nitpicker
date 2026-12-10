package p;

import java.io.InputStream;

public class Plain {
  private static class Slow extends InputStream {
    @Override
    public int read() {
      return System.in.hashCode();
    }
  }
}
