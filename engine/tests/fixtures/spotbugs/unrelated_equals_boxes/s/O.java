package s;
import java.util.*;
class P { } class Q { }
class O {
  static O o(){ return null; }
  void assertEquals(Object a, Object b){ }
  boolean b1(List<P> p){ boolean z = p.get(0).equals("x");
     return z || p.get(1).equals("x"); }
  boolean b2(List<P> p){ boolean z = "x".equals(p.get(0));
     return z || "y".equals(p.get(0)); }
  boolean b3(P p){ boolean z = p.equals("x");
     return z || p.equals("y"); }
  boolean b4(P p){ boolean z = p.equals(new Q());
     return z || p.equals(new Q()); }
  boolean b5(P p){ boolean z = p.equals(3);
     return z || p.equals(3); }
  boolean b6(P p){ boolean z = p.equals(3);
     return z || p.equals(4); }
  boolean b7(P p){ boolean z = new Q().equals(p);
     return z || new Q().equals(p); }
  boolean b8(P p, int a, int b){ boolean z = p.equals(a);
     return z || p.equals(b); }
  P g(){ return null; } Q h(){ return null; } static P sg(){ return null; }
  boolean b9(){ boolean z = g().equals(h());
     return z || g().equals(h()); }
  boolean b10(P p){ boolean z = p.equals("x");
     return z || "x".equals(p); }
  boolean b11(P p, String s){ boolean z = p.equals(s);
     return z || p.equals("x"); }
  boolean b12(P p, String[] s){ boolean z = p.equals(s[0]);
     return z || p.equals(s[1]); }
  boolean b13(P p, Q q){ boolean z = Objects.equals(p, q);
     return z || p.equals(q); }
  void c1(P p, Q q){ assertEquals(p, q); }
  void c2(P p, Q q){ new O(){ void assertEquals(Object a, Object b){ } void m(){ assertEquals(p, q); } }; }
  void c3(P p, Q q){ this.assertFalse(p.equals(q)); } void assertFalse(boolean b){ }
  void c4(P p, Q q){ if (true) assertFalse(p.equals(q)); else System.out.println(p.equals(q)); }
  boolean c5(P p, Q q, List<P> l){ return l.contains(q) || Collections.singletonList(p).equals(q) || p.equals(l); }
  static final P SP = new P(); static final String STR = "z"; final P ip = new P();
  boolean d1(Q q){ return SP.equals(q); }
  boolean d2(Q q){ return STR.equals(q); }
  boolean d3(Q q){ return ip.equals(q); }
  boolean d4(Q q){ return this.ip.equals(q); }
  boolean d5(O o, Q q){ return o.ip.equals(q); }
  boolean d6(Q q){ return g().equals(q); }
  boolean d7(Q q){ return sg().equals(q); }
  boolean d8(Q q){ return q.equals(sg()); }
  boolean d9(Q q){ return q.equals(ip); }
  boolean d10(P... q){ return new Q().equals(q); }
  boolean d11(Map<String,P> q){ return q.get("a").equals("a"); }
  boolean d12(Map<String,P> q){ return "a".equals(q.get("a")); }
  boolean d13(Map<String,P> q){ return Objects.equals("a", q.get("a")); }
  boolean d14(List<P> q){ return Objects.equals("a", q.get(0)); }
  boolean d15(List<P> q){ return "a".equals(q.get(0)); }
  boolean d16(List<Integer> q){ return "a".equals(q.get(0)); }
  boolean d17(Iterator<P> q){ return "a".equals(q.next()); }
  boolean d18(Map.Entry<String,P> q){ return "a".equals(q.getValue()); }
  boolean d19(Optional<P> q){ return "a".equals(q.get()); }
  boolean d20(Map<String,Map<String,P>> q){ return "a".equals(q.get("a").get("b")); }
  boolean d21(Map<String,P> q){ for (Map.Entry<String,P> e : q.entrySet()) if ("a".equals(e.getValue())) return true; return false; }
  boolean d22(Class<P> q) throws Exception { return "a".equals(q.newInstance()); }
  boolean d23(P[] q){ return "a".equals(q.clone()); }
  boolean d24(P q){ return "a".equals(q.hashCode()); }
  boolean d25(List<P> q){ return "a".equals(q.size()); }
}
