package s;
import java.util.*;
import java.util.concurrent.*;
class P { } class Q { } final class F { }
interface I { } interface J { } class CI implements I { } class CJ implements J { }
interface A1 { } interface A2 { } interface A12 extends A1, A2 { } class CA1 implements A1 { } class CA2 implements A2 { }
interface B1 { } interface B2 { } interface B1S extends B1 { } class CB1 implements B1S { } class CB2 implements B2 { }
interface C1 { } interface C2 { } enum EC implements C1 { X } class CC2 implements C2 { }
interface D1 { } interface D2 { } class DD { D1 d = new D1() { }; } class CD2 implements D2 { }
interface F1 { } abstract class AF1 implements F1 { } 
interface G1 { } interface G2 { void run(); } class LG { G2 g = () -> { }; } class CG1 implements G1 { }
class H1 { } interface H2 { } class H3 extends H1 { } class H4 extends H3 implements H2 { }
class K1 { } interface K2 { } interface K3 extends K2 { } class K4 extends K1 implements K3 { }
class L1 { } class L2 extends L1 { L1 l = new L1() { }; }
class M {
  boolean a1(A1 a, A2 b){ return a.equals(b); }
  boolean a2(B1 a, B2 b){ return a.equals(b); }
  boolean a3(C1 a, C2 b){ return a.equals(b); }
  boolean a4(D1 a, D2 b){ return a.equals(b); }
  boolean a5(F1 a, I b){ return a.equals(b); }
  boolean a6(G1 a, G2 b){ return a.equals(b); }
  boolean a7(H1 a, H2 b){ return a.equals(b); }
  boolean a8(K1 a, K2 b){ return a.equals(b); }
  boolean a9(K1 a, G2 b){ return a.equals(b); }
  boolean a10(K1 a, F1 b){ return a.equals(b); }
  boolean b1(P p, Q q, P p2){ return p.equals(q) || p2.equals(q); }
  boolean b2(P p, Q q){ boolean a = p.equals(q);
     return a || p.equals(q); }
  boolean b3(P p, Q q, P p2){ return p.equals(q)
     || q.equals(p); }
  boolean b4(List<P> p, P q){ boolean z = p.get(0).equals("x");
     return z || p.get(1).equals("y"); }
  boolean b5(List<? extends P> p, String q){ return p.equals(q); }
  boolean b6(List<? super P> p, String q){ return p.equals(q); }
  boolean b7(List<?> p, String q){ return p.equals(q); }
  <T> boolean b8(List<T> p, String q){ return p.equals(q); }
  <T extends P> boolean b9(List<T> p, String q){ return p.equals(q); }
  boolean b10(List<List<?>> p, String q){ return p.equals(q); }
  boolean b11(List<String[]> p, String q){ return p.equals(q); }
  boolean b12(Map<int[],Map.Entry<P,Q>> p, String q){ return p.equals(q); }
  boolean b13(List p, String q){ return p.equals(q); }
  boolean b14(Class<P> p, String q){ return p.equals(q); }
  boolean b15(List<P>[] p, String q){ return p.equals(q); }
  <T> boolean b16(T p, String q){ return p.equals(q); }
  <T extends Comparable<T>> boolean b17(T p, Q q){ return p.equals(q); }
  <T extends P> boolean b18(T p, Q q){ return p.equals(q); }
  <T extends F> boolean b19(T p, Q q){ return q.equals(p); }
  boolean b20(Object p, Q q){ if (p instanceof F) return false; return p.equals(q); }
  void b21(P p, Q q){ assertFalse(p.equals(q)); }
  void b22(P p, Q q){ assertFalse("x", p.equals(q)); }
  void b23(P p, Q q){ assertFalse(!p.equals(q)); }
  void b24(P p, Q q){ assertFalse(p.equals(q) || q.equals(p)); }
  void b25(P p, Q q){ boolean z = p.equals(q); assertFalse(z); }
  void b26(P p, Q q){ assertFalse(p.equals(q), "msg"); }
  void b27(P p, Q q){ assertFalse(Objects.equals(p, q)); }
  void b28(P p, Q q){ assertFalse(p.equals(q), 3); }
  void b29(P p, Q q){ if (p.equals(q)) fail(); }
  void b30(int[] p, int[] q){ assertFalse(p.equals(q)); }
  void b31(P p, Q q){ is(p.equals(q)).isFalse(); }
  void b32(P p, Q q){ org(p.equals(q)); }
  static void assertFalse(boolean b){ } static void assertFalse(String s, boolean b){ } static void assertFalse(boolean b, String s){ } static void assertFalse(boolean b, int s){ } static void fail(){ } static M is(boolean b){ return null; } void isFalse(){ } void org(boolean b){ }
  static void assertEquals(P a, Q b){ } static void assertEquals(Object a, Object b, String c){ } static boolean assertEquals(Object a, Object b){ return true; }
  void assertEquals(Object a, Object b, int c){ } static void assertEquals(String c, Object a, Object b){ }
  void c1(P p, Q q){ assertEquals(p, q); }
  void c2(P p, Q q){ assertEquals((Object) p, q); }
  void c3(P p, Q q){ assertEquals(p, q, ""); }
  void c4(P p, Q q){ assertEquals(p, q, 1); }
  void c5(P p, Q q){ assertEquals("", p, q); }
  boolean d1(P p, Q q){ return p == null ? q == null : p.equals(q); }
  boolean d2(P p){ Q q = null; return p.equals(q); }
  boolean d3(P p, Object o){ return p.equals(o) ; }
  boolean d4(boolean b, P p, Q q){ Object o = b ? p : q; return p.equals(o); }
  boolean d5(boolean b, String s, Integer q){ Object o = b ? "x" : "y"; return q.equals(o); }
  boolean d6(boolean b, Integer q){ return q.equals(b ? "x" : "y"); }
  boolean d7(boolean b, Integer q){ return q.equals("x" + b); }
  boolean d8(Integer q){ Object o = 5; return "5".equals(o); }
  boolean d9(Object[] q){ return "5".equals(q[0]); }
  boolean d10(Integer[] q){ return "5".equals(q[0]); }
  boolean d11(int[] q){ return "5".equals(q[0]); }
  boolean d12(String s){ switch (s) { case "a": return true; default: return false; } }
  boolean d13(P p, Q q){ try { return p.equals(q); } finally { System.out.println(); } }
  boolean d14(P p, Q q){ return p.equals((Object) q); }
  boolean d15(P p, Q q){ return ((Object) p).equals(q); }
  boolean d16(String s, Object o){ return s.equals(o.getClass()); }
  boolean d17(String s, StringBuffer o){ return s.contentEquals(o) && s.equals(o); }
  boolean d18(Long s){ return s.equals(0); }
  boolean d19(Short s, short t){ return s.equals(t) || s.equals(1); }
  boolean d20(P s){ return super.equals(s); }
}
class MB extends P { boolean d20(Q s){ return super.equals(s); } boolean d21(Q s){ return this.equals(s); } }
