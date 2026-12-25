package v;

import java.util.List;
import java.util.function.Consumer;
import lib.Gone;

class Wild {
  void lists(Consumer<List<? extends Gone>> taken) {}

  void calls() {
    lists(x -> {});
  }
}
