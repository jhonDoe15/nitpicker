package v;

import java.io.Serializable;
import java.util.Collection;
import java.util.List;
import lib.Gone;

class Variables {
  <T extends List<Gone>> void bound(T rows) {
    for (var x : rows) {}
  }

  <T extends List<Gone>> void each(T rows) {
    rows.forEach(x -> {});
  }

  <T extends Serializable & Collection<Gone>> void second(T rows) {
    for (var x : rows) {}
  }
}
