package p;
public class A {
  static class A2 { class Inner { } }
  static class A1 extends A2 { class Inner extends A2.Inner { } }
  static class B extends A1 { }
  static class C extends B { void f(C c, A1 a1) { Object o = c.new Inner() {}; Object q = a1.new Inner() {}; } }
  static class P { class Q { } }
  static class R extends P { class Q { } }
  static class S extends R { void f(S s) { Object o = s.new Q() {}; Object r = s.new Q() { int z; }; Object t = (s).new Q() {}; } }
  interface I { }
  static class T extends P implements I { void f(T t, P p) { Object o = t.new Q(); Object u = p.new Q() {}; } }
  static class U<V> extends P { void f(U<String> u) { Object o = u.new Q() {}; } }
  static class W extends U<String> { void f(W w, U<?> uw) { Object o = w.new Q() {}; Object q = uw.new Q() {}; } }
}
