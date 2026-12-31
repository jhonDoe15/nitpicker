package t;

import java.util.*;

class Twice {
  static <T> T two(Class<T> first, Class<T> second) { return null; }
  <T> T mock(Class<T> kind) { return null; }
  void f(Twice raw) {
    List<String> a = two(List.class, List.class);
    List<String> b = (two(List.class, List.class));
  }
}
