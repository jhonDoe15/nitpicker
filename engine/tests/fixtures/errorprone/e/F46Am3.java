package e;

import static org.junit.Assert.assertThrows;

public class F46Am3 {
  void take(Object o) {}

  <T extends Number & Comparable<T>> void castToIntersection(Object o) {
    assertThrows(IllegalStateException.class, () -> take((T) o));
  }
}
