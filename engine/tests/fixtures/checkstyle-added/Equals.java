class Equals {
  public boolean equals(Object o) { return true; }
  static class A { public int hashCode() { return 1; } }
  static class B { public boolean equals(Object o) { return true; } public int hashCode() { return 1; } }
  static class C { boolean equals(Object o) { return true; } }
  static class D { protected boolean equals(Object o) { return true; } }
  static class E { public static boolean equals(Object o) { return true; } }
  static class F { public boolean equals(String o) { return true; } }
  static class G { public boolean equals(Object o, int b) { return true; } }
  static class H { public boolean equals(java.lang.Object o) { return true; } }
  static abstract class I { public abstract boolean equals(Object o); }
  static class J { public native boolean equals(Object o); }
  interface K { boolean equals(Object o); }
  interface L { public boolean equals(Object o); int hashCode(); }
  interface L2 { default boolean equals(Object o) { return true; } }
  interface L3 { int hashCode(); }
  static class M { public int hashCode(int a) { return 1; } }
  static class N { public static int hashCode() { return 1; } }
  static class N2 { int hashCode() { return 1; } }
  static class N3 { public abstract int hashCode(); }
  static class N4 { public native int hashCode(); }
  static class N5 { public long hashCode() { return 1; } }
  static class N6 { public int equals(Object o) { return 1; } }
  static class N7 { public boolean equals(final Object o) { return true; } }
  static class N8 { public boolean equals(@A Object o) { return true; } }
  static class N9 { public boolean equals(Object... o) { return true; } }
  static class O1 { public boolean equals(Object[] o) { return true; } }
  static class O2 { public boolean equals(Object o[]) { return true; } }
  static class O3 { public boolean equals() { return true; } }
  static class O4 { public final boolean equals(Object o) { return true; } }
  static class O5 { public synchronized <T> boolean equals(Object o) { return true; } }
  static class O6 { @Override
    public boolean equals(Object o) { return true; } }
  static class O7 { public boolean equals(Object a) { return true; } public boolean equals(Object b) { return true; } }
  static class O8 { public boolean equals(@A java.lang.Object o) { return true; } }
  static class O9 { public boolean equals(Obj.Object o) { return true; } }
  static class P1 { public boolean equals(Object<T> o) { return true; } }
  static class P2 { public boolean equals(T o) { return true; } public int hashCode() { return 1; } }
  static class P3 { public boolean equals(Object o) { return new Object() { public int hashCode() { return 1; } }; } }
  record R(int a) { public boolean equals(Object o) { return true; } }
  record R2(int a) { public int hashCode() { return 1; } }
  enum S { X { public boolean equals(Object o) { return true; } }; public int hashCode() { return 1; } }
  Object q = new Object() { public boolean equals(Object o) { return true; } };
  static class T1 { public boolean equals(Object this2, Object o) { return true; } }
  static class T2 { public boolean equals(T2 this, Object o) { return true; } }
  static class T3 { public int hashCode(T3 this) { return 1; } }
  static class T4 { public boolean
      equals
      (Object o) { return true; } }
  static class T5 { static public boolean equals(Object o) { return true; } }
  static class T6 { private int hashCode() { return 1; } }
}
