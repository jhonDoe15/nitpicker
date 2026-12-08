package e;

import static org.junit.Assert.assertThrows;

import java.util.function.Supplier;

public class F46Am5<T> {
  interface Box<X> {
    X get();
  }

  Box<? extends T> wbox;

  void field() {
    assertThrows(RuntimeException.class, () -> wbox.get().toString());
  }

  <U> void parameter(Supplier<? super U> s) {
    assertThrows(RuntimeException.class, () -> s.get().toString());
  }
}
