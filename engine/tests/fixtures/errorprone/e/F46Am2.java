package e;

import static org.junit.Assert.assertThrows;

import java.util.function.Supplier;

public class F46Am2 {
  void take(Object o) {}

  <T extends Runnable & Comparable<T>> void intersection(Supplier<T> s) {
    assertThrows(IllegalStateException.class, () -> s.get().run());
  }
}
