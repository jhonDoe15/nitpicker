package p;
import java.util.*;
import java.util.function.*;
public class T {
  static class Box<X> { Box(X x, Object y) {} }
  static <A, B> B two(Function<A, B> f, Supplier<A> s) { return f.apply(s.get()); }
  static <A> A pick(Supplier<A> s, Function<A, String> f) { f.apply(s.get()); return s.get(); }
  void diamond() {
    Object a = new Box<>("x", new Object() { int k; }) { };
    Object b = new Box<>(new Object() { int k; }, new Object() { }) { };
  }
  void order() {
    Integer r = two(x -> x.length(), () -> "s");
    String q = pick(() -> "z", s -> s + "!");
  }
  void anonParam() {
    var o = new Object() { int n = 1; };
    Function<Object, Integer> f = x -> o.n;
    Consumer<Object> g = x -> { Object h = new Object() { int m = o.n; }; };
  }
}
