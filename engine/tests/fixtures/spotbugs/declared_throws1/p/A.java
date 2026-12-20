package p;
import java.util.concurrent.Callable;
public class A implements Callable<String>, AutoCloseable {
  public String call() throws Exception { return ""; }
  public void close() throws Exception {}
  void a() throws Exception {}
  void b() throws Throwable {}
  void c() throws RuntimeException {}
  void d() { throw new RuntimeException("x"); }
  void e() throws Exception, java.io.IOException {}
  public static void main(String[] args) throws Exception {}
  A() throws Exception {}
  static { }
  protected void finalize() throws Throwable {}
  void f(int x) { if (x > 0) throw new RuntimeException(); else throw new IllegalStateException(); }
  Runnable r = () -> { throw new RuntimeException(); };
  void g() { Callable<String> c = new Callable<String>() { public String call() throws Exception { return ""; } }; }
  abstract static class B { abstract void h() throws Exception; }
  interface I { void i() throws Exception; default void j() throws Throwable {} }
  static class C extends B { void h() throws Exception {} void k() throws Exception {} }
  void l() { RuntimeException e = new RuntimeException(); throw e; }
  void m() { try { } catch (RuntimeException e) { throw e; } }
  void n() throws java.lang.Exception {}
}
