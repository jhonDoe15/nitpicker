package p;
import java.util.*;
class N {
  static void assertFalse(boolean b) {} static void assertTrue(boolean b) {} static void fail() {} static void assertNotEquals(Object a, Object b) {}
  static class Pt { int x; public boolean equals(Object o) { return o instanceof Pt p && p.x == x; } public int hashCode() { return x; } }
  void t1(Pt a) { assertFalse(a.equals("x") || a.equals(3)); }
  void t2(Pt a) { boolean r = a.equals("x"); assertFalse(r); }
  void t3(Pt a) { if (a.equals("x")) fail(); }
  void t4(Pt a, List<Pt> l) { assertFalse(l.contains("x")); }
  void t5(Pt a, List<Pt> l) { assertTrue(!l.contains("x") && !a.equals("y")); }
  void t6(Pt a, int[] b) { assertFalse(b.equals(new int[1])); assertTrue(b.equals(b)); assertTrue(a.equals(a)); }
  boolean t7(int[] b) { return b.equals(b); }
  boolean t8(List<Object> a) { return a.containsAll(a); }
  void t9(List<String> a) { a.removeAll(a); }
}
interface Shape { } record Circle(int r) implements Shape { } record Sq(int r) implements Shape { }
class Use { boolean eq(Circle c, Sq s) { return c.equals(s) || Objects.equals(s, c); } boolean in(Set<Circle> c, Sq s, Map<Circle, Sq> m) { return c.contains(s) || m.containsKey(s) || m.containsValue(new Circle(1)); } }
