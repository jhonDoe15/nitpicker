package v;

import java.util.List;
import lib.Gone;

class Known {
  void known(List<List<Gone>> rows) {
    rows.stream().flatMap(row -> row.stream()).forEach(y -> {});
    for (var x : rows.get(0)) {}
  }
}
