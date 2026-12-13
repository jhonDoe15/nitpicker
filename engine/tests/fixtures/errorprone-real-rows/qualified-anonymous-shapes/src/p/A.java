package p;
public class A {
  class Inner { Inner(){} }
  static class B extends A {}
  static class G<T> { class In { } }
  static class H extends G<String> {}
  void f(B b, H h) {
    Object o = b.new Inner() {};
    Object q = h.new In() {};
    A a = b;
    Object r = a.new Inner() {};
  }
}
