package v;

import java.util.List;
import lib.Gone;

class Streams {
  <T extends List<Gone>> void flat(List<T> rows) {
    rows.stream().flatMap(List::stream).forEach(y -> {});
  }
}
