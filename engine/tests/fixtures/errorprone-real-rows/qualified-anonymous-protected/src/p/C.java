package p;
public class C extends A {
  void f(C c) {
    Object a = c.new Pub() {};
    Object b = c.new Prot() {};
    Object d = c.new Pkg() {};
  }
}
