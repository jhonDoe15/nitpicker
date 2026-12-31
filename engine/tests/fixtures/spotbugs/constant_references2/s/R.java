package s;
class K { static final Integer A = 1000; final Integer inst; K(Integer i){ inst = i; } }
class R {
  static final Integer OWN = 1000; private final Integer mine; private final Integer other; static Integer plain = 3; private final int prim = 3; private static final int SP = 1000;
  R(Integer g, Integer h){ mine = g; other = h; }
  boolean a1(){ return K.A == mine; }
  boolean a2(){ return mine == other; }
  boolean a3(Integer x, boolean b){ Integer y = b ? mine : other; return x == y; }
  boolean a4(Integer x, boolean b){ Integer y = b ? mine : K.A; return x == y; }
  boolean a5(Integer x, boolean b){ Integer y = b ? K.A : mine; return x == y; }
  boolean a6(Integer x, boolean b){ Integer y; if (b) y = K.A; else y = OWN; return x == y; }
  boolean a7(Integer x, boolean b){ return x == (b ? K.A : OWN); }
  boolean a8(){ Integer z = plain; return z == K.A; }
  boolean a9(){ return plain == mine; }
  boolean a10(K k){ return k.inst == mine; }
  boolean a11(){ Integer z = mine; return z == plain; }
  boolean a12(Integer x){ Integer y = null; if (x > 2) y = K.A; return x == y; }
  boolean a13(Integer x){ for (Integer y = K.A; x > 3; ) { if (x == y) return true; } return false; }
  boolean a14(Object x){ return x == mine; }
  boolean a15(Long x){ return (Object) x == mine; }
  boolean a16(String x){ return (Object) x == mine; }
  boolean a17(Object x){ return x == K.A && x.equals(K.A); }
  Runnable a18(Integer x){ return () -> { if (x == K.A) System.out.println(); if (mine == x) System.out.println(1); }; }
  boolean a19(Integer x){ final Integer q = K.A; return new Object(){ boolean z(){ return q == x; } }.z(); }
  boolean a20(){ return OWN == OWN; }
  boolean a21(){ return K.A == K.A || mine == mine; }
  boolean a22(Integer x){ boolean r = x == K.A; r |= x == K.A; return r; }
}
interface Q { Integer Z = 5; default boolean m(Integer a){ return a == Z; } }
enum EN { X(3); static final Integer S = 9; final Integer v; EN(Integer v){ this.v = v;  } boolean t(Integer o){ return o == v; } }
