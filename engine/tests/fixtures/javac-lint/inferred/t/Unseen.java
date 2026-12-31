package t;

import java.util.*;

class Unseen {
  static class Factory<T, A> {}
  static class Made<E> { Made<E> and(E e) { return this; } }
  static <A> A as(Factory<?, A> factory) { return null; }
  static <A> A named(String name, Factory<?, A> factory) { return null; }
  Factory<List, Made<Object>> lists;
  @SuppressWarnings("unused")
  void f() {
    Made<Object> a = as(lists);
    as(lists).and("x");
    named("y", lists).and(1);
  }
}
