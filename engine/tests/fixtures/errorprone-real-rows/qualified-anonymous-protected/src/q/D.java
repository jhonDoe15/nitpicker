package q;
class Base { public class In { } }
public class D extends Base {
  void f(D d) { Object a = d.new In() {}; }
}
