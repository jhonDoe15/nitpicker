package v;

import java.util.List;
import java.util.function.Consumer;
import lib.Gone;

class Lower {
  <T> void any(T value, Consumer<T> then) {}

  void elements(List<? super Gone> lower, List<? extends Gone> upper) {
    any(lower.get(0), x -> {});
    any(upper.get(0), x -> {});
  }
}
