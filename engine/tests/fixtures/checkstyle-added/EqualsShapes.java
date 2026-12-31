class EqualsShapes {
  interface A { default int hashCode() { return 1; } }
  interface B { static boolean equals(Object o) { return true; } default int hashCode() { return 1; } }
  interface C { boolean equals(Object o); default int hashCode() { return 1; } }
  static class D { public boolean equals(Object o) { return true; } public native int hashCode(); }
  static class E { public boolean equals(Object o) { return true; } public abstract int hashCode(); }
  static class F { public boolean equals(Object o) { return true; } public int hashCode(F this) { return 1; } }
  static class G { public <T> boolean equals(Object o) { return true; } }
  static class H { public boolean equals(lang.Object o) { return true; } }
  static class I { public boolean equals(@A java . lang . Object o) { return true; } }
  static class J { public boolean equals(java.lang.@A Object o) { return true; } }
  static class K { public boolean equals(x.java.lang.Object o) { return true; } }
  static class L { public boolean Equals(Object o) { return true; } public int hashcode() { return 1; } }
  static class M { public boolean equals(Object o) { return true; } class N { public int hashCode() { return 1; } } }
  static class O { public boolean equals(Object @A ... o) { return true; } }
  static class P { public boolean equals(Object o)[] { return null; } }
  static class Q { public int hashCode()[] { return null; } }
  static class R { public int hashCode() { return 1; }  public boolean equals(Object a) { return true; } public boolean equals(String b) { return true; } }
  static class S { public boolean equals(final @A Object o) { return true; } }
  static class T { public synchronized int hashCode() throws E { return 1; } }
  @interface U { boolean equals(); int hashCode(); }
  static class V { V() { class W { public int hashCode() { return 1; } } } }
  static class X { public int[] hashCode() { return 1; } }
  static class Y { public boolean equals(java.lang.Object<T> o) { return true; } }
}
