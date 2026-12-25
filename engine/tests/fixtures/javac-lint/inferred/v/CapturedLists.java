package v;

import java.util.List;
import java.util.function.Consumer;
import lib.Gone;

class CapturedLists {
  static <T> void any(T value, Consumer<T> taken) {}

  void lists(List<? extends Gone> upper, List<? super Gone> lower) {
    any(upper, x -> {});
    any(lower, x -> {});
    any(lower.get(0), x -> {});
  }
}
