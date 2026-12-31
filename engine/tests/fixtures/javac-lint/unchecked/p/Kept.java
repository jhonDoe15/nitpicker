package p;

import java.util.*;

class Kept {
  interface M {}
  interface N {}
  static class C implements M, N {}
  static class D implements M, N {}
  static class P {}
  static <T> void take(T... x) {}
  static <T> void two(T a, T... x) {}
  static <T> void list(List<T> l, T... x) {}
  void f(C c, D d, boolean b, List<? super P> l) {
    two(d, c);
    take(b ? c : d, c);
    list(l, new P());
    take((M & N) c);
  }
}
