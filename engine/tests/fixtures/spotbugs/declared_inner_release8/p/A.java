package p;
import java.util.*;
public class A {
  int f;
  static int sf;
  class I1 { int g() { return 1; } }
  class I2 { int g() { return f; } }
  class I3 { void g() { h(); } }
  class I4 { }
  private class I5 { int g() { return 2; } }
  public class I6 { int x; int g() { return x; } }
  class I7 { int g() { return sf; } }
  class I8 { A out() { return A.this; } }
  class I9 extends ArrayList<String> { }
  class I10 { class Deep { int g() { return 1; } } }
  class I11 { I1 m() { return new I1(); } }
  class I12 implements java.io.Serializable { int g() { return 1; } }
  class I13 { int g() { return sh(); } }
  void h() {}
  static int sh() { return 1; }
  Runnable r = new Runnable() { public void run() { } };
  Runnable r2 = new Runnable() { public void run() { h(); } };
  void m() {
    class L { int g() { return 1; } }
    Object o = new Object() { int q() { return 1; } };
  }
  static void sm() { Object o = new Object() { int q() { return 1; } }; }
  class I14 { final int k; I14(int k) { this.k = k; } int g() { return k; } }
  class I15 { I15() { h(); } }
  class I16 { int g() { return I16.this.hashCode(); } }
  interface Q { class Inner { } }
  enum EE { X; class EI { } }
  class I17 { @Override public String toString() { return "x"; } }
}
class Top { class In { } }
