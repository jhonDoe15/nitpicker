package v;

import java.util.List;
import lib.Gone;

class Bounds {
  <T extends List<Gone>> void nested(List<T> rows) {
    rows.forEach(x -> x.forEach(y -> {}));
  }
}
