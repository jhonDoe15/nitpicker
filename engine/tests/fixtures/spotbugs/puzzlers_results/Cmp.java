import java.util.*;
public class Cmp implements Comparable<Cmp> { int f; Comparator<String> c; Collator d; static class Collator extends java.text.RuleBasedCollator { Collator() throws Exception { super("x"); } }
  void set(int v, Comparator<String> x, Collator y) { f = v; c = x; d = y; }
  public int compareTo(Cmp o) { return Integer.compare(f, o.f); }
  boolean a01(String a, String b) { return c.compare(a, b) == 1; }
  boolean a02(String a, String b) { return c.compare(a, b) == -1; }
  boolean a03(String a, String b) { return c.compare(a, b) != 1; }
  boolean a04(String a, String b) { return 1 == c.compare(a, b); }
  boolean a05(String a, String b) { int r = c.compare(a, b); return r == 1; }
  boolean a06(Comparable<String> a, String b) { return a.compareTo(b) == 1; }
  boolean a07(Comparable<String> a, String b) { return a.compareTo(b) == -1; }
  boolean a08(Cmp a, Cmp b) { return a.compareTo(b) == 1; }
  boolean a09(Collator a, String b) { return a.compare(b, b) == 1; }
  boolean a10(java.text.Collator a, String b) { return a.compare(b, b) == 1; }
  boolean a11(String a, String b) { return String.CASE_INSENSITIVE_ORDER.compare(a, b) == 1; }
  boolean a12(String a, String b) { return a.compareTo(b) == 1; }
  boolean a13(java.time.LocalDate a, java.time.LocalDate b) { return a.compareTo(b) == 1; }
  boolean a14(java.time.LocalDate a, java.time.chrono.ChronoLocalDate b) { return a.compareTo(b) == 1; }
  boolean a15(Enum a, Enum b) { return a.compareTo(b) == 1; }
  <T extends Comparable<T>> boolean a16(T a, T b) { return a.compareTo(b) == 1; }
  int a17(String a, String b) { switch (c.compare(a, b)) { case 1: return 1; case -1: return 2; default: return 0; } }
  boolean a18(String a, String b) { return c.compare(a, b) == 2; }
  boolean a19(String a, String b) { if (c.compare(a, b) == 1) return true; return c.compare(a, b) == -1; }
  static class Two implements Comparator<String> { public int compare(String a, String b) { return a.length() - b.length(); } static int compare(int a, int b) { return a - b; } }
  boolean a20(Two t) { return t.compare("a", "b") == 1; }
  boolean a21() { return Two.compare(1, 2) == 1; }
  int b01(Two t) { return -t.compare("a", "b"); }
  int b02() { return -Two.compare(1, 2); }
  int b03(String a, String b) { return 0 - a.compareTo(b); }
  int b04(String a, String b) { return -(a.compareTo(b)); }
  int b05(String a, String b) { return -(int) a.compareTo(b); }
  int b06(int a, String b) { return -(a + b.compareTo(b)); }
  int b07(boolean q, String b) { return -(q ? 1 : b.compareTo(b)); }
  int b08(String b) { int r = b.compareTo(b); if (r == 0) r = 1; return -r; }
  int b09(String b) { int r = 0; if (r == 0) r = b.compareTo(b); return -r; }
  int b10(java.text.Collator t) { return -t.compare("a", "b"); }
  int b11(double t) { return -Double.compare(t, 0); }
  int b12(byte[] t) { return -Arrays.compare(t, t); }
  int b13(boolean q, String a, String b) { int r = a.compareTo(b); r = -r; return r; }
  void b14(List<String> l) { l.sort((a, b) -> -a.compareTo(b)); }
  int b15(String a, String b) { return a.compareTo(b) * -1; }
  int b16(String a, String b) { int r = a.compareTo(b); if (r != 0) return -r; return 0; }
  int b17(String a, String b) { return
     -a.compareTo(b); }
  int b18(String a, String b) { return -
     a
     .compareTo(b); }
  int b19(Cmp a) { return -compareTo(a); }
  int b20(boolean asc, String a, String b) { int r; if (asc) { r = a.compareTo(b); } else { r = b.compareTo(a); } return -r; }
  int b21(Other o) { return -o.compareTo(3); }
  static class Other { int compareTo(int x) { return x; } boolean compare(int a, int b) { return true; } int compare(Object a, Object b, Object c) { return 1; } }
  int b22(Other o) { return -o.compare(null, null, null); }
  long b23(String a, String b) { return -(long) a.compareTo(b); }
}
