package v;

import java.util.Set;
import lib.Gone;
import lib.Table;

class Inside {
  void rows(Set<Table<Gone>.Row> rows, Set<Table.Key> keys) {
    for (var x : rows) {}
    rows.forEach(x -> {});
    for (var x : keys) {}
  }
}
