package nullness;

import java.util.*;

class Review {
  int fld, j; int[] arr = new int[1]; Integer ib; Boolean bo; List<Object> list; Object o; static int sf; Review self;
  void c1() { Object p = null; try { self.fld = 1; p = "x"; } catch (RuntimeException e) { } p.hashCode(); }
  void c2() { Object p = null; try { fld /= j; p = "x"; } catch (ArithmeticException e) { } p.hashCode(); }
  void c3() { Object p = null; try { int[] z = {j}; p = "x"; } catch (Error e) { } p.hashCode(); }
  void c4() { Object p = null; try { assert j > 0; p = "x"; } finally { p.hashCode(); } }
  void c5() { Object p = null; try { for (Object v : list) { } p = "x"; } catch (RuntimeException e) { } p.hashCode(); }
  void c6() { Object p = null; try { Integer z = j; p = "x"; } catch (Error e) { } p.hashCode(); }
  void c7() { Object p = null; try { if (bo) { } p = "x"; } catch (Error e) { } p.hashCode(); }
  void c8() { Object p = null; try { int z = sf; p = "x"; } catch (Error e) { } p.hashCode(); }
  void c9() { Object p = null; try { Object z = Review.class; p = "x"; } finally { p.hashCode(); } }
  void c10() { Object p = null; try { int z = (int) ib; p = "x"; } catch (Error e) { } p.hashCode(); }
  void c11() { Object p = null; try { int[] z = new int[ib]; p = "x"; } catch (Error e) { } p.hashCode(); }
  void c12() { Object p = null; try { Object z = (int) o; p = "x"; } catch (Error e) { } p.hashCode(); }
  void c13() { Object p = null; try { if (bo) { } p = "x"; } finally { p.hashCode(); } }
}

class Unboxing {
  Boolean bo; Integer ib;
  void a() { boolean q = (bo); }
  void b() { int x = (ib); }
  void c() { if ((bo)) { } }
  void d() { int y = (ib) + 1; }
  int e() { return (ib); }
  void f() { int[] z = new int[ib]; }
  void g() { int[] z = new int[(ib)]; }
  void h() { assert bo; }
  void i() { assert (bo); }
  void j() { assert bo : ib; }
  void k() { int x; x = (ib); }
  void l() { long w = (ib); }
  void m(int[] a) { int v = a[(ib)]; }
  void n() { boolean q = !(bo); }
  void o() { while ((bo)) { } }
  void p() { int x = ((ib)); }
  void q(int u) { u(((ib))); }
  void u(int v) { }
}

class GuardBindings {
  void u(Object o) { }
  void h1(Object o) { switch (o) { case Integer i when i > 1 -> u(i); default -> {} } }
  void h2(Object o) { switch (o) { case Long l when l > 1 -> { u(l); } default -> {} } }
  void h3(Object o) { switch (o) { case Integer i when i > 1: u(i); break; default: break; } }
}

class Compound {
  int i, j; int[] a = new int[2]; List<Object> list; Object o;
  void t1() { Object p = null; try { i /= j; p = "x"; } finally { p.hashCode(); } }
  void t2() { Object p = null; try { assert i > 0; p = "x"; } finally { p.hashCode(); } }
  void t3() { Object p = null; try { for (int v : a) {} p = "x"; } finally { p.hashCode(); } }
  void t4() { Object p = null; try { for (Object v : list) {} p = "x"; } finally { p.hashCode(); } }
  void t5() { Object p = null; try { i = i / j; p = "x"; } finally { p.hashCode(); } }
  void t6() { Object p = null; try { i %= j; p = "x"; } finally { p.hashCode(); } }
  void t7() { Object p = null; try { i /= j; p = "x"; } catch (ArithmeticException e) { } finally { p.hashCode(); } }
  void t8() { Object p = null; try { i /= j; p = "x"; } catch (ArithmeticException e) { } p.hashCode(); }
  void t9() { Object p = null; try { i /= j; p = "x"; } catch (ArithmeticException e) { p.hashCode(); } }
  void t10() { Object p = null; try { i = i / j; p = "x"; } catch (ArithmeticException e) { p = null; } p.hashCode(); }
  void t11() { Object p = null; try { i /= j; p = "x"; } catch (ArithmeticException e) { p = null; } p.hashCode(); }
  void t12() { Object p = null; try { assert i > 0; p = "x"; } catch (Throwable e) { p = null; } p.hashCode(); }
  void t13() { Object p = null; try { assert i > 0; p = "x"; } catch (AssertionError e) { p = null; } p.hashCode(); }
  void t14() { Object p = null; try { for (int v : a) {} p = "x"; } catch (RuntimeException e) { p = null; } p.hashCode(); }
  void t15() { Object p = null; try { for (int v : a) {} p = "x"; } catch (Error e) { p = null; } p.hashCode(); }
  void t16() { Object p = null; try { for (int v : a) {} p = "x"; } catch (NullPointerException e) { p = null; } p.hashCode(); }
  void t17() { Object p = null; try { for (Object v : list) {} p = "x"; } catch (NullPointerException e) { p = null; } p.hashCode(); }
}
