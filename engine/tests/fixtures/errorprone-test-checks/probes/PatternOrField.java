package probes;

import static org.junit.Assert.assertTrue;
import static org.junit.Assert.assertEquals;

import java.io.IOException;
import java.io.StringReader;
import org.junit.Test;

public class PatternOrField {
  boolean flag;
  Object shadow;
  Boolean bshadow;
  static boolean sflag;

  void thrower() throws IOException {}

  @Test
  public void patternShadowsField(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o instanceof Boolean shadow) {
        assertTrue(shadow);
      }
    }
  }

  @Test
  public void patternThenField(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o instanceof Boolean bshadow) {
      }
      assertTrue(bshadow);
    }
  }

  @Test
  public void switchPattern(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      switch (o) {
        case Boolean flag -> assertTrue(flag);
        default -> {}
      }
    }
  }

  @Test
  public void patternAssignShadow(Object o) {
    try {
      thrower();
    } catch (IOException expected) {
      assertEquals("a", expected.getMessage());
      if (o instanceof Object shadow) {
        shadow = null;
      }
    }
  }
}
