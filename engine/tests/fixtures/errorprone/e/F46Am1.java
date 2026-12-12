package e;

import static org.junit.Assert.assertThrows;

import java.util.List;
import java.util.Map;
import java.util.function.Supplier;

public class F46Am1 {
  void take(Object o) {}

  <K, V> void mapValue(Map<K, V> m, K k) {
    assertThrows(IllegalStateException.class, () -> take(m.get(k)));
  }

  <E> void element(List<E> list) {
    assertThrows(IllegalStateException.class, () -> list.get(0).hashCode());
  }

  <T> void listOfVariable(Supplier<List<T>> s) {
    assertThrows(IllegalStateException.class, () -> s.get().size());
  }

  <T> void castToVariable(Object o) {
    assertThrows(IllegalStateException.class, () -> take((T) o));
  }

  <T extends Number> void castNarrows(T t) {
    assertThrows(IllegalStateException.class, () -> take((Integer) t));
  }

  <T extends Number> void castWidens(T t, Supplier<T> s) {
    assertThrows(IllegalStateException.class, () -> take((Number) s.get()));
  }

  static class Box<T> {
    Supplier<T> s;

    void classVariable() {
      assertThrows(IllegalStateException.class, () -> s.get().toString());
    }

    <T> void shadowed(Supplier<T> other) {
      assertThrows(IllegalStateException.class, () -> other.get().toString());
    }
  }
}
