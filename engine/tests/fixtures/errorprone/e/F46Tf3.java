package e;

import static org.junit.Assert.fail;

import f46.F46FailBase;
import java.io.IOException;
import java.util.List;
import org.junit.Test;

public class F46Tf3 extends F46FailBase {
  static void thrower() throws IOException {}

  @Test
  public void packagePrivateBase(List<String> names, StringBuilder builder) {
    try {
      thrower();
      fail(switch (names.size()) { case 0 -> "a"; default -> builder.toString(); });
    } catch (IOException expected) {
    }
  }
}
