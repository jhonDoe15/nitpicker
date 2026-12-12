package probes;

import static org.junit.Assert.assertTrue;
import static org.junit.Assert.assertEquals;

import java.io.IOException;
import java.io.StringReader;
import org.junit.Test;

public class BooleanVariables {
  boolean flag;
  Object shadow;
  Boolean bshadow;
  static boolean sflag;

  void thrower() throws IOException {}

  @Test
  public void patternBoolean(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o instanceof Boolean b) {
        assertTrue(b);
      }
    }
  }

  @Test
  public void catchParameter() {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      assertTrue(expected == null);
    }
  }

  @Test
  public void localBoolean() {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      boolean ok = true;
      assertTrue(ok);
    }
  }

  @Test
  public void parameterBoolean(boolean given) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      assertTrue(given);
    }
  }

  @Test
  public void staticField() {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      assertTrue(sflag);
    }
  }

  @Test
  public void lambdaParam() {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      java.util.function.Predicate<Boolean> p = v -> { assertTrue(v); return true; };
    }
  }

  @Test
  public void forEachVar(java.util.List<Boolean> list) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      for (Boolean each : list) {
        assertTrue(each);
      }
    }
  }


  @Test
  public void fieldThenPattern(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      assertTrue(flag);
      if (o instanceof Boolean flag) {
      }
    }
  }
}
