package t;

import java.util.*;
import java.util.function.*;
class Tokens {
  static <T> T mock(Class<T> c) { return null; }
  static <T> T two(String s, Class<T> c) { return null; }
  List<String> field;
  void take(List<String> x) {}
  void takeRaw(List x) {}
  <E> void gen(E e) {}
  void f(boolean b, int k) {
    List<String> a = mock(List.class);
    List<?> w = mock(List.class);
    List r = mock(List.class);
    Object o = mock(List.class);
    Map<String, List<String>> m = two("x", Map.class);
    field = mock(List.class);
    field = (mock(List.class));
    List<String> c = b ? mock(List.class) : null;
    mock(List.class);
    mock(List.class).size();
    take(mock(List.class));
    takeRaw(mock(List.class));
    gen(mock(List.class));
    Supplier<List<String>> s = () -> mock(List.class);
    List<String> sw = switch (k) { case 0 -> mock(List.class); default -> null; };
    for (Object x : mock(List.class)) {}
    ArrayList<String> arr = mock(ArrayList.class);
    Collection<String> sup = mock(ArrayList.class);
    Iterable<? extends Number> wc = mock(List.class);
    String[] none = mock(String[].class);
  }
  List<String> ret() { return mock(List.class); }
}
