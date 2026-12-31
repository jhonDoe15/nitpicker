package p;
import java.util.*;
class H {
  static class Top { public boolean equals(Object o) { return o instanceof Top; } public int hashCode() { return 3; } }
  static class L extends Top {} static class R extends Top { public boolean equals(Object o) { return o instanceof L; } }
  boolean a(L l, R r) { return l.equals(r) || r.equals(l); }
  static class G1 { public boolean equals(Object o) { return o != null && getClass() == o.getClass(); } }
  static class G2 { public boolean equals(Object o) { if (!(o instanceof CharSequence)) return false; return o.toString().equals("a"); } }
  boolean b(G1 l, G2 r, String s) { return l.equals(r) || r.equals(s) || s.equals(r) || r.equals(l); }
  static class G3 { public boolean equals(Object o) { if (o instanceof String) return true; if (o instanceof G1 g) return g == null; return false; } }
  boolean c(G3 l, G1 r, String s) { return l.equals(r) || l.equals(s); }
  static class G4 { public boolean equals(Object o) { return switch (o) { case String s -> true; case G1 g -> true; default -> false; }; } }
  boolean d(G4 l, G1 r, String s) { return l.equals(r) || l.equals(s); }
  static class G5 { public boolean equals(Object o) { return String.class.isInstance(o) || o.getClass() == G1.class || o.getClass().equals(G2.class); } }
  boolean e(G5 l, G1 r, String s, G2 g) { return l.equals(r) || l.equals(s) || l.equals(g); }
  static class G6 { public boolean equals(Object o) { try { G1 g = (G1) o; return g != null; } catch (ClassCastException e) { return false; } } }
  boolean f(G6 l, G1 r) { return l.equals(r); }
  static class G7 { public boolean equals(Object o) { return o instanceof Itf; } } interface Itf {} static final class Im implements Itf {} static class Im2 implements Itf {}
  boolean g(G7 l, Im r, Im2 i, Itf t) { return l.equals(r) || l.equals(i) || l.equals(t) || r.equals(t) || r.equals(i); }
  boolean h(Object o) { return equals("x") || this.equals("x") || o.equals("y") || H.this.equals(3); }
  class Inn { boolean z() { return H.this.equals("x") || equals("y"); } }
  boolean i(Map.Entry<String, String> e, Map<String, String> m, AbstractMap.SimpleEntry<Integer, String> s) { return e.equals(m) || m.equals(e) || e.equals(s) || s.equals("x"); }
  boolean j(String s) { for (int k = 0; k < 3; k++) { if (s.equals(k)) return true; } int n = 0; while (!s.equals(n)) n++; do { n--; } while (s.equals(n)); return s.equals(n); }
  boolean k(String s, Integer i) { if (s.equals(i)) return true; else if (i.equals(s)) return false; return s.equals(i) && i.equals(s); }
  boolean l(String s, Integer i) { try { return s.equals(i); } finally { s.equals(i); } }
  boolean m(String s, Integer i) { synchronized (s) { if (s.equals(i)) return true; } return s.equals(i); }
  void n(String s, Integer i) { assert s.equals(i); if (false) s.equals(i); if (s == null && s.equals(3)) return; Runnable r = () -> { if (s.equals(i)) return; }; }
  static boolean o = "x".equals(3); boolean p = "y".equals(4); { "z".equals(5); } H() {} H(int x) {} static { "q".equals(6L); }
  boolean q(ArrayList<String> a, String[] b, StringBuilder c, char[] d, String e) { return a.equals(b) || e.equals(d) || d.equals(e) || a.toArray().equals(b) || e.toCharArray().equals(d); }
}
