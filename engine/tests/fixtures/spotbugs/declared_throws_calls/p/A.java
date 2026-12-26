package p;
import java.util.concurrent.Callable;
import java.io.IOException;
public class A {
  A() throws Exception {}
  A(int x) throws Exception { this(); }
  void ex() throws Exception {}
  static void sex() throws Exception {}
  private void pex() throws Exception {}
  void io() throws IOException {}
  void th() throws Throwable {}
  void a() throws Exception { ex(); }
  void b() throws Exception { sex(); }
  void c() throws Exception { pex(); }
  void d(Callable<String> k) throws Exception { k.call(); }
  void e(AutoCloseable r) throws Exception { r.close(); }
  void f() throws Exception { new A(); }
  void g() throws Exception { io(); }
  void h() throws Throwable { th(); }
  void i() throws Throwable { ex(); }
  void j() throws Throwable { th2(); }
  void th2() throws Throwable, Exception {}
  void k() throws Exception { Runnable r = () -> { try { ex(); } catch (Exception x) {} }; }
  void l(AutoCloseable r) throws Exception { try (AutoCloseable s = r) { } }
  void m(B b) throws Exception { b.bex(); }
  void n() throws Exception { if (false) ex(); }
  void o() throws Exception { try { ex(); } catch (Exception x) {} }
  void q(B b) throws Exception { b.gen(); }
  void s(Object o) throws Exception { ((A) o).ex(); }
  void t() throws Exception { this.ex(); }
}
class B { void bex() throws Exception {} <X extends Exception> void gen() throws X {} }
class C extends A {
  C() throws Exception { super(); }
  void ex() throws Exception { super.ex(); }
  void u() throws Exception { super.ex(); }
}
