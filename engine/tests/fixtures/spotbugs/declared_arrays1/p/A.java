package p;
import java.util.*;
public class A {
  int[] a() { return null; }
  int[] b(boolean x) {
    if (x) {
      return new int[0];
    }
    return null;
  }
  String[] c(boolean x) {
    if (x) return null;
    if (!x) return null;
    return new String[1];
  }
  Object d() { return null; }
  List<String> e() { return null; }
  int[][] f() { return null; }
  static String[] g() { return null; }
  private String[] h() { return null; }
  String[] i() { String[] r = null; return r; }
  String[] j(boolean x) { return x ? null : new String[0]; }
  String[] k() { throw new IllegalStateException(); }
  Object[] l() {
    try { return m(); } catch (Exception e) { return null; }
  }
  Object[] m() { return new Object[0]; }
  Runnable n() { return () -> {}; }
  java.util.function.Supplier<int[]> o() { return () -> null; }
  abstract static class B { abstract int[] q(); }
  interface I { default int[] r() { return null; } }
  String[] s() {
    String[] x = null;
    return
        x;
  }
  public String[] toArrayIsh() { return null; }
  E2[] values2() { return null; }
  enum E2 { X }
  byte[] t() { return null; }
  Integer[] u() { return (Integer[]) null; }
}
