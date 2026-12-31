package p;

import java.util.List;
import lib.Nullable;

class Bounded<E extends @Nullable Item> {
  boolean first(Item search, List<E> elements) {
    return elements.get(0) == search;
  }
}
