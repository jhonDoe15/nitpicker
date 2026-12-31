package s;
import java.util.*;
public class T {
  static void assertTrue(boolean b){ if(!b) throw new AssertionError(); }
  static void assertFalse(boolean b){ if(b) throw new AssertionError(); }
  static void assertEquals(Object a, Object b){ }
  static void assertNotEquals(Object a, Object b){ }
  void a(P p, Q q){ assertFalse(p.equals(q)); }
  void b(P p, Q q){ assertTrue(p.equals(q)); }
  void c(P p, Q q){ assertEquals(p, q); }
  void d(P p, Q q){ assert !p.equals(q); }
  void e(P p, Q q){ if (p.equals(q)) throw new IllegalStateException(); }
  void f(P p, Q q){ if (!p.equals(q)) throw new IllegalStateException(); }
  void g(P p, Q q){ p.equals(q); }
  void testH(P p, Q q){ p.equals(q); }
  boolean i(P p, Q q){ return p.equals(q) || q.equals(p); }
  boolean j(Object o, Q q){ P p = (P) o; return q.equals(p); }
  boolean k(Object o, Q q){ if (o instanceof P) return q.equals(o); return false; }
  boolean l(Object o, Q q){ if (o instanceof P) { return o.equals(q); } return false; }
  boolean m(Q q){ Object p = new P(); return p.equals(q); }
  boolean n(boolean b, Q q){ Object p = b ? new P() : new PE(); return p.equals(q); }
  P fp; Q fq; List<P> lp = new ArrayList<>(); Map<String,P> mp = new HashMap<>();
  boolean o(){ return fp.equals(fq); }
  boolean p(){ return lp.get(0).equals(fq); }
  boolean q(){ return mp.get("").equals(fq); }
  boolean r(){ for (P x : lp) if (x.equals(fq)) return true; return false; }
  boolean s(){ return lp.equals(mp); }
  boolean t(){ return lp.equals(fp); }
  boolean u(){ return this.equals(fp); }
  boolean v(){ return equals(fp); }
  boolean w(){ return fp.equals(this); }
  boolean x(P p, Q q){ return !p.equals(q); }
  boolean y(P p, Q q){ Runnable z = () -> { if (p.equals(q)) System.out.println(); }; z.run(); return false; }
  boolean z(P p, Q q){ java.util.function.BiPredicate<P,Q> z = P::equals; return z.test(p,q) ; }
}
