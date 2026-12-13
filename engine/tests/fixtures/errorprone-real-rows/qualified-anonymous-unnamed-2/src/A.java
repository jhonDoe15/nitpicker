public class A {
  class Inner { }
  static class B extends A { }
  static class Z extends B { }
  void f(A a, B b, Z z) {
    Object o1 = a.new Inner() {};
    Object o2 = b.new Inner() {};
    Object o3 = z.new Inner() {};
    Object o4 = this.new Inner() {};
    Object o5 = new B().new Inner() {};
    Object o6 = new Inner() {};
  }
}
class Outer { class In2 { } }
class Sub extends Outer { void g(Sub s, Outer o) { Object x = s.new In2() {}; Object y = o.new In2() {}; Object z = new In2() {}; } }
