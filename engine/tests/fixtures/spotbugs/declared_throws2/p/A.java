package p;
import java.util.function.*;
public class A {
  RuntimeException fld = new RuntimeException();
  void a(int x) {
    x++;
    if (x > 2) {
      throw new IllegalStateException();
    }
    if (x > 1) {
      throw new RuntimeException("a");
    }
    throw new RuntimeException("b");
  }
  void b(RuntimeException e) {
    throw e;
  }
  void c() {
    throw fld;
  }
  RuntimeException make() { return new RuntimeException(); }
  void d() {
    throw make();
  }
  void e(Object o) {
    throw (RuntimeException) o;
  }
  void f() {
    int y = 1;
    Runnable r = () -> {
      throw new RuntimeException();
    };
  }
  void g()
      throws Exception {
    int z = 2;
    z++;
  }
  void h() {
    try {
      a(1);
    } catch (IllegalStateException e) {
      throw new RuntimeException(e);
    }
  }
  void i() {
    try { a(1); } catch (Exception e) { throw new RuntimeException(e); }
  }
  void j() {
    RuntimeException r = null;
    try { k(); } catch (RuntimeException e) { r = e; }
    if (r != null) throw r;
  }
  void k() { new RuntimeException(); }
  Object l() { return new RuntimeException(); }
  void m() {
    throw new java.lang.RuntimeException();
  }
  static class R extends RuntimeException {}
  void n() { throw new R(); }
  void o() throws Exception, Throwable {}
  void q() throws Exception {
    throw new RuntimeException();
  }
  void s() {
    class L { void t() { throw new RuntimeException(); } }
  }
  void u() { Supplier<RuntimeException> s = RuntimeException::new; }
}
