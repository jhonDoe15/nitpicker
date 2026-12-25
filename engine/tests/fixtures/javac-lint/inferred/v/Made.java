package v;

import java.util.List;
import lib.Gone;

class Made {
  static <T extends List<Gone>> T of() {
    return null;
  }

  void made() {
    for (var x : of()) {}
  }

  void called() {
    of().forEach(x -> {});
  }
}
