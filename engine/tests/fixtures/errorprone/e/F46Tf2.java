package e;

import static e.F46Tf2.Fails.fail;

import java.io.IOException;
import java.util.List;
import org.junit.Test;

public class F46Tf2 {
  static class Fails {
    static void fail(String message) {}

    static void fail(Throwable cause) {}
  }

  static class Base {
    void fail(String message) {}

    void fail(Throwable cause) {}
  }

  static void thrower() throws IOException {}

  @Test
  public void staticOverloads(List<String> names, StringBuilder builder) {
    try {
      thrower();
      fail(switch (names.size()) { case 0 -> "a"; default -> builder.toString(); });
    } catch (IOException expected) {
    }
  }

  public static class Inherited extends Base {
    @Test
    public void instanceOverloads(List<String> names, StringBuilder builder) {
      try {
        thrower();
        fail(switch (names.size()) { case 0 -> "a"; default -> builder.toString(); });
      } catch (IOException expected) {
      }
    }
  }
}
