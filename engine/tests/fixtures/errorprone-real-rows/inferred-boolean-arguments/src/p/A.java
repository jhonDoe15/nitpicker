package p;
import java.util.*;
import java.util.function.*;
public class A {
  static <T> T id(T t) { return t; }
  static <T> List<T> one(T t) { return null; }
  static <T> Map<T, T> two(T t) { return null; }
  static <T, U> Map<T, U> mk(T t, U u) { return null; }
  static <T> void sink(T t) {}
  static <T> void sink2(T t, T u) {}
  static <T extends Object> T idb(T t) { return t; }
  static <T> Optional<T> opt(T t) { return null; }
  static <T> T[] arr(T t) { return null; }
  static <T> Supplier<T> sup(T t) { return null; }
  static <T> List<? extends T> ext(T t) { return null; }
  void f() {
    Object a = id(Boolean.TRUE);
    List<Object> b = one(Boolean.TRUE);
    List<? extends Object> c = one(Boolean.TRUE);
    List<?> d = one(Boolean.TRUE);
    List<Boolean> e = one(Boolean.TRUE);
    Map<Object, Object> m = two(Boolean.TRUE);
    Map<Object, ?> m2 = two(Boolean.TRUE);
    Map<Boolean, Object> m3 = mk(Boolean.TRUE, Boolean.FALSE);
    Map<Object, Boolean> m4 = mk(Boolean.TRUE, Boolean.FALSE);
    sink(Boolean.TRUE);
    sink2(Boolean.TRUE, "x");
    Object g = idb(Boolean.TRUE);
    Optional<Object> h = opt(Boolean.TRUE);
    var i = one(Boolean.TRUE);
    Supplier<Object> k = sup(Boolean.TRUE);
    Object[] l = arr(Boolean.TRUE);
    Collection<Object> n = one(Boolean.TRUE);
    Iterable<Object> o = one(Boolean.TRUE);
    Object p = (Object) one(Boolean.TRUE);
    foo(one(Boolean.TRUE));
    bar(one(Boolean.TRUE));
    baz(one(Boolean.TRUE));
    List<Object> q = (one(Boolean.TRUE));
  }
  void foo(List<Object> l) {}
  void bar(List<? extends Object> l) {}
  void baz(Collection<Object>... l) {}
  List<Object> r() { return one(Boolean.TRUE); }
  List<?> s() { return one(Boolean.TRUE); }
  Supplier<List<Object>> t() { return () -> one(Boolean.TRUE); }
}
