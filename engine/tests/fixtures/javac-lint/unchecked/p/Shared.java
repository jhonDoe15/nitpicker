package p;

import java.util.*;

class Shared {
  static class A {} static class B {} interface M {} static class C implements M {} static class D implements M {}
  static <T> List<T> of(T... x) { return null; }
  static <T> void take(T... x) {}
  static <T> void two(T a, T... x) {}
  void f(A a, B b, C c, D d) {
    take(a, b);
    take(c, d);
    take(a, c);
    Object o = of(a, b);
    List<M> lm = of(c, d);
    List<Object> lo = of(a, b);
    two(a, b, c);
    take("x", a);
  }
}
