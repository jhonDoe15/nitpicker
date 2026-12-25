package v;

import java.util.List;
import java.util.function.Consumer;
import lib.Gone;

class Captured<G extends Gone> {
  static <T> void any(T value, Consumer<T> taken) {}

  void variable(G value) {
    any(value, x -> {});
  }
}
