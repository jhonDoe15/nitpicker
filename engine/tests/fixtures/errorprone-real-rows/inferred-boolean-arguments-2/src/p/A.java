package p;
import java.util.*;
import java.util.function.*;
public class A {
  static <T> List<List<T>> nest(T t) { return null; }
  static <T> Map<String, T> mp(T t) { return null; }
  static <T> List<T>[] la(T t) { return null; }
  static <T> T[][] aa(T t) { return null; }
  static <T> Function<T, T> fn(T t) { return null; }
  static <T> void two(T t, List<T> l) {}
  static <T> void three(T t, Supplier<T> s) {}
  static <T> T pick(T a, int i) { return a; }
  static <T> Comparable<T> cmp(T t) { return null; }
  Object fld;
  List<Object> lf = Collections.singletonList(Boolean.TRUE);
  void f() {
    List<List<Object>> a = nest(Boolean.TRUE);
    List<? extends List<Object>> b = nest(Boolean.TRUE);
    Map<String, Object> c = mp(Boolean.TRUE);
    Map<String, ? extends Object> d = mp(Boolean.TRUE);
    List<Object>[] e = la(Boolean.TRUE);
    Object[][] g = aa(Boolean.TRUE);
    Function<Object, Object> h = fn(Boolean.TRUE);
    two(Boolean.TRUE, new ArrayList<Object>());
    three(Boolean.TRUE, () -> "x");
    Object i = pick(Boolean.TRUE, 1);
    Number n = pick(Boolean.TRUE ? 1 : 2, 1);
    Comparable<Object> j = cmp(Boolean.TRUE);
    Object k = Arrays.asList(Boolean.TRUE, "a");
    List<Object> l = Arrays.asList(Boolean.TRUE);
    List<Object> m = Collections.singletonList(Boolean.TRUE);
    List<Object> o = new ArrayList<>(Collections.singletonList(Boolean.TRUE));
    Optional<Object> q = Optional.of(Boolean.TRUE);
    Optional<Object> r = Optional.ofNullable(Boolean.TRUE);
    Set<Object> s = Set.of(Boolean.TRUE);
    Map<String, Object> t = Map.of("a", Boolean.TRUE);
    Map<String, Object> u = new HashMap<>(Map.of("a", Boolean.TRUE));
    fld = id2(Boolean.TRUE);
    Object[] v = new Object[] { id2(Boolean.TRUE) };
    List<Object> w = true ? one(Boolean.TRUE) : null;
  }
  static <T> T id2(T t) { return t; }
  static <T> List<T> one(T t) { return null; }
}
