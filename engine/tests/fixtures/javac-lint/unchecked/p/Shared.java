package p;

import java.util.*;

class Shared {
  static class A {} static class B {} interface M {} static class C implements M {} static class D implements M {}
  static <T> List<T> of(T... x) { return null; }
  static <T> void take(T... x) {}
  void f(A a, B b, C c, D d) {
    take(a, b);
    take(c, d);
    take(a, c);
    of(a, b);
    of(a);
    take("x", a);
  }
}
