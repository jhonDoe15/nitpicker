package e;

import static org.junit.Assert.*;

import java.io.IOException;
import java.util.List;
import org.junit.Test;

public class F46Tf1 {
  void thrower() throws IOException {}

  static <T> T pick(T first, T second) {
    return first;
  }

  @Test
  public void onDemand(List<String> names, StringBuilder builder) {
    try {
      thrower();
      fail(String.valueOf(pick(names, builder)));
    } catch (IOException expected) {
    }
    try {
      thrower();
      fail(pick("a", builder).toString());
    } catch (IOException expected) {
    }
    try {
      thrower();
      org.junit.Assert.fail(names.stream().map(name -> name + builder).findFirst().orElse(null));
    } catch (IOException expected) {
    }
  }
}
