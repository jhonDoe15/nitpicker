package probes;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.io.IOException;
import org.junit.Test;

public class ScopedPatterns {
  boolean flag;
  Object shadow;

  void thrower() throws IOException {}

  @Test
  public void patternInThen(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o instanceof Boolean flag) {
        assertTrue(flag);
      }
    }
  }

  @Test
  public void patternInAnd(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o != null && (o instanceof Boolean flag) && flag) {
        assertTrue(true);
      }
      boolean b = o instanceof Boolean flag && takes(flag);
    }
  }

  @Test
  public void patternAssignedInThen(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o instanceof Object shadow) {
        shadow = null;
      }
    }
  }

  @Test
  public void patternThenLambda(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o instanceof Boolean flag) {
        Runnable r = () -> assertTrue(flag);
      }
    }
  }

  static boolean takes(boolean value) {
    return value;
  }
}
