package p;

import java.util.List;
import lib.Nullable;

class Argued {
  private List<@Nullable Item> held;

  static <T> T first(List<T> list) {
    return list.get(0);
  }

  boolean same(Item search) {
    return first(held) == search;
  }
}
