package p;
import java.util.function.Supplier;
public class A {
  class Inner { Inner(int x){} Inner(){} }
  static class B extends A {}
  <T extends B> void f(T t) { Object o = t.new Inner() {}; }
  void g(B b) {
    Object o = b.new Inner(1) {};
    Object o2 = b.new Inner() { int z; };
    class Loc extends A {}
    Loc l = new Loc();
    Object o3 = l.new Inner() {};
    Object o4 = new B().new Inner() {};
    Object o5 = ((A) b).new Inner() {};
    Object o6 = (b).new Inner() {};
  }
  void k(java.util.List<B> l) { Object o = l.get(0).new Inner() {}; }
  static class C<T> extends A { class CI {} }
  static class D extends C<String> {}
  void m(D d, C<String> c) { Object o = d.new CI() {}; Object o2 = c.new CI() {}; Object o3 = d.new Inner() {}; }
  interface I { }
  static class E extends B implements I { void x(E e) { Object o = e.new Inner() {}; } }
}
