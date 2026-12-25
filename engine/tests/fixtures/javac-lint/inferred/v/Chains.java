package v;

import java.util.List;
import java.util.Optional;
import lib.Gone;

class Chains {
  static <T extends List<Gone>> Optional<T> found() {
    return Optional.empty();
  }

  void loop() {
    for (var x : found().get()) {}
  }
}
