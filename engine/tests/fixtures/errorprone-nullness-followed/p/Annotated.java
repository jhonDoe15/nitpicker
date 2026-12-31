package p;

import java.util.ArrayList;
import java.util.List;
import lib.Nullable;

class Annotated {
  @Nullable Object held;

  private final List<Item> items = new ArrayList<>();

  static <E extends Item> boolean first(Item search, List<E> elements) {
    return elements.get(0) == search;
  }

  boolean held(Item search) {
    Item next = items.get(0);
    return next == search;
  }
}
