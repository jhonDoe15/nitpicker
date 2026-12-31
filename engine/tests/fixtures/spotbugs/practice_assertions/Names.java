public class Names {
 static boolean g; boolean pure1() { return g; }
 boolean add() { return g; }
 boolean address() { return g; }
 boolean adds() { return g; }
 boolean puts() { return g; }
 boolean push() { return g; }
 boolean removed() { return g; }
 boolean settle() { return g; }
 boolean clear() { return g; }
 boolean reset() { return g; }
 boolean write() { return g; }
 boolean writes() { return g; }
 boolean append() { return g; }
 boolean insert() { return g; }
 boolean update() { return g; }
 boolean save() { return g; }
 boolean replace() { return g; }
 boolean poll() { return g; }
 boolean offer() { return g; }
 boolean pop() { return g; }
 boolean addAndGet() { return g; }
 boolean enqueue() { return g; }
 boolean dequeue() { return g; }
 boolean retain() { return g; }
 void m0() { assert add(); }
 void m1() { assert address(); }
 void m2() { assert adds(); }
 void m5() { assert puts(); }
 void m8() { assert push(); }
 void m11() { assert removed(); }
 void m18() { assert settle(); }
 void m21() { assert clear(); }
 void m24() { assert reset(); }
 void m25() { assert write(); }
 void m28() { assert append(); }
 void m29() { assert insert(); }
 void m31() { assert update(); }
 void m39() { assert save(); }
 void m43() { assert replace(); }
 void m51() { assert poll(); }
 void m52() { assert offer(); }
 void m54() { assert pop(); }
 void m103() { assert addAndGet(); }
 void m113() { assert pure1(); }
 void m114() { assert pure1(); }
 void m116() { assert enqueue(); }
 void m117() { assert dequeue(); }
 void m161() { assert retain(); }

 boolean deletedKeys() { return g; }
 void m200() { assert deletedKeys(); }
 static class Up { boolean addUp() { return true; } static boolean addStatic() { return true; } }
 static class Down extends Up {
  boolean addUp() { assert super.addUp(); return true; }
  void lam() { Runnable r = () -> { assert addUp(); int q = 0; assert (q = 1) > 0; }; }
  Object anon = new Object() { void m() { assert addUp(); } };
  static { boolean on = false; assert on = true; Down d = new Down(); assert d.addUp(); }
  { assert addUp(); }
 }
 int i; Object o; long l; float f; short sh; int[] ar; static Object so; static long sl; static boolean sb;
 void t1(Object x) { assert (o = x) != null; }
 void t2() { assert (l = 3) > 0; }
 void t3() { assert (so = "") != null; }
 void t4() { float q; assert (q = 3) > 0; }
 void t5() { short q; assert (q = 3) > 0; }
 void t6() { char q; assert (q = 'a') > 0; }
 void t7() { double q; assert (q = 1.0) > 0; }
 void t8() { assert (this.i = 3) > 0; }
 void t9() { assert (sb = true); }
 void u1() { int q = 3; for (; q > 0; q--) { assert q > 0; } }
 void u2() { int q = 0; for (; q < 9; q++) { assert q > 0; } }
 void u3() { int q = 0; for (; q < 9; q++) { assert g; } }
 void u4() { int q = 0; for (; q < i; q++) { assert q < i; } }
 void u5() { int q = 3; assert q > 0; q--; }
 void u6() { int q = 3; assert g; q++; }
 void u7() { int q = 3; assert g : "x"; q++; }
 void u8() { int q = 3; assert q > 0; q++; }
 void u9() { int q = 3; assert q > 0 : "x"; q++; }
 void v1() { int q = 3; assert q > 0; q = 4; }
 void v2() { int q = 3; assert q > 0; i = 4; }
 void v3() { int q = 3; assert g; i = 4; }
 void v4() { int q = 3; assert q > 0 && g; q++; }
 void v5() { int q = 3; assert g && q > 0; q++; }
 void v6() { assert o != null; i = 4; }
 void v7() { assert o == null; i = 4; }
 void v8() { assert i == 3; i = 4; }
 void v9() { assert i >= 3; i = 4; }
 void w1() { assert i < 3; i = 4; }
 void w2() { assert !g; i = 4; }
 void w3() { assert g || sb; i = 4; }
 void w4() { assert l > 3; i = 4; }
 void w5() { assert i > 0; writes(); }
 void w6() { assert i > 0; int k = i; }
 void w7() { assert false; }
 void w8() { assert i > 0 : new StringBuilder().append("x"); i = 4; }
 void w9() { if (g) { assert i > 0; } i = 4; }
 public void x1(int a) { assert i > 0; if (a > 0) i = 3; }
 public void x2(int a) { assert i > 0; System.out.println(a); }
 public void x3(int a) { assert g; System.out.println(a); }
 public void x4(int a) { assert i < 3 : "x"; System.out.println(a); }
 static boolean ok(Object... x) { return true; }
 static boolean two(Object x, Object y) { return true; }
 public void y1(Object a) { assert ok(a); }
 public void y2(Object[] a) { assert ok(a); }
 public void y3(Object a, Object b) { assert ok(a, b); }
 public void y4(Object a, Object b) {
   assert two(a,
     b) &&
     a != null &&
     b != null;
 }
 public void y5(Object a, Object b) {
   assert a != null
     && two(
     a, b);
 }
 public void y6(Object a, Object b) {
   assert a != null; assert two(a, b); assert b != null
     ;
 }
 void z1() {
   assert (i = 3) > 0
     && writes() && adds()
     && puts()
     && (i = 4) > 0;
 }
 void z2() { assert writes() && adds(); assert puts(); }
 void z3() { assert new Object() { boolean adds() { i = 3; return true; } }.adds(); }
 void z4(java.util.function.BooleanSupplier s) { assert z5(this::adds) ; }
 boolean z5(java.util.function.BooleanSupplier s) { return true; }
 void z6() { assert z5(() -> adds()) ; }
}
