package p;
import java.util.*;
interface G<T extends Number> {
  void z(List<T> l) throws Exception;
  <U> void w(U u) throws Exception;
  void x(T t) throws Exception;
  void arr(T[] a) throws Exception;
  T ret() throws Exception;
  void thr() throws Throwable;
}
class H implements G<Integer> {
  public void z(List<Integer> l) throws Exception {}
  public void w(Object u) throws Exception {}
  public void x(Integer t) throws Exception {}
  public void arr(Integer[] a) throws Exception {}
  public Integer ret() throws Exception { return 1; }
  public void thr() throws Exception {}
}
public class A {
  void o1() throws Throwable, Exception {}
  void o2() throws java.io.IOException, Exception {}
  void o3() throws Exception, Exception2 {}
  static class Exception2 extends Exception {}
  void t1() {
    throw new RuntimeException(
        "x");
  }
  A()
      throws Exception {
    super();
  }
  A(int x)
      throws Exception {
    int y = x;
  }
  A(long x) throws Exception {
    this((int) x);
  }
  void t2(boolean b) {
    try {
      if (b) return;
    } finally {
      throw new RuntimeException();
    }
  }
  void t3(boolean b) {
    throw b ? new RuntimeException() : new IllegalStateException();
  }
  <X extends RuntimeException> void t4(X x) { throw x; }
  void t5() {
    try { t3(true); } catch (IllegalStateException | IllegalArgumentException e) { throw e; }
  }
  void t6() { var e = new RuntimeException(); throw e; }
  static { if (Math.random() > 1) throw new RuntimeException(); }
  void t7()
      throws Exception {
  }
  void t8() throws Exception {
    try {
      t3(true);
    } catch (RuntimeException e) {
    }
  }
  void t9() { try { t3(true); } catch (RuntimeException e) { throw e; } }
  void t10(Exception e) { throw (RuntimeException) e; }
  enum E { A; void q() throws Exception {} }
  record R(int a) { void q() throws Exception {} }
}
