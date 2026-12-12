package p;
public class Q1 {
    X x; boolean c; int k; @Nullable X nf; @Nullable static X sn; @Nullable int[] narr;
    int c1(X y) { X z = c ? null : y; return z.foo(); }
    int c2(X y) { X z = c ? y : null; X.use(null); return z.foo(); }
    int c3(X y) { X z; if (c) { z = y; } else { z = null; } return z.foo(); }
    int c4(X y) { X z; if (c) { z = null; } else { z = y; } return z.foo(); }
    int c5(X y) { X z = null; if (c) { z = y; } else { k++; } return z.foo(); }
    int c6(X y) { X z = null; if (!c) { k++; } else { z = y; } return z.foo(); }
    int c7(X y) { X z = null; if (!c) { z = y; } return z.foo(); }
    int c10(X y) { X z = c ? y : null; k++; return z.foo(); }
    int c11(boolean b) { Object m = b ? null : "x"; return m.hashCode(); }
    int c12(X y) { X z = y; if (c) z = null; return z.foo(); }
    int c13(X y) { X z = y; if (c) { z = null; k++; } return z.foo(); }
    int c14(X y) { X z = y; if (c) { k++; } else { z = null; } return z.foo(); }
    int c15(X y) { X z = c ? null : y; k++; return z.foo(); }
    int c16(X y) { X z = c ? new X() : null; return z.foo(); }
    int c17(X y) { X z = c ? null : new X(); return z.foo(); }
    int c18(X y) { X z = null; if (c) { z = new X(); } else { k++; } return z.foo(); }
    int c19(X y) { X z; if (c) { z = new X(); } else { z = null; } return z.foo(); }
    int c20(X y) { X z; if (c) { z = null; } else { z = new X(); } return z.foo(); }
    int f1() { return nf.foo2(x); }
    int f3() { return nf.hashCode(); }
    int f4() { return nf.f; }
    int f6() { return this.nf.foo2(null); }
    int f7() { return (nf).foo(); }
    int f8() { Object o = nf; return o.hashCode(); }
    int f9() { if (k > 0) { k++; } return nf.foo(); }
    int f10() { return sn.foo2(x); }
    int f11() { return narr[k]; }
    boolean f12() { return nf.equals(null); }
    int f13() { int j = k; return nf.foo() + j; }
    int f14() { X.use(nf); X.use(null); return nf.foo(); }
    int f15() { nf.next = x; return 0; }
    int t1(X y) { if (y == null) { k++; } try { return y.foo(); } catch (IllegalStateException e) { return 0; } }
    int t2(X y) { if (y == null) { k++; } try { return y.foo(); } finally { k++; } }
    int t3(X y) { if (y == null) { k++; } try { k++; } catch (RuntimeException e) { return 0; } return y.foo(); }
    int t4(X y) { try { if (y == null) { k++; } return y.foo(); } catch (RuntimeException e) { return 0; } }
    int t5(X y) { if (y == null) { k++; } try { return y.foo(); } catch (Exception e) { return 0; } }
    int t6(X y) { if (y == null) { k++; } try { return y.foo(); } catch (Error e) { return 0; } }
    int t7(X y) { if (y == null) { k++; } try { X.use(null); } catch (RuntimeException e) { return y.foo(); } return 0; }
    int s1(X y) { if (y == null || k > 2) { k++; } return y.foo(); }
    int s2(X y) { if (y == null && k > 2) { k++; } return y.foo(); }
    int s3(X y) { if (y == null && c) { return 0; } return y.foo(); }
    int s4(X y) { if (c && y == null) { return 0; } return y.foo(); }
    int s5(X y) { if (y != null || c) { k++; } return y.foo(); }
    int s7(X y) { boolean b = y == null && c; return y.foo(); }
    int s8(X y) { if (y != null && c) { k++; } return y.foo(); }
    int s9(X y) { if (y == null) { if (c) { k++; } } return y.foo(); }
    int s10(X y) { if (!(y != null)) { k++; } return y.foo(); }
    int s11(X y) { while (y == null && c) { k++; } return y.foo(); }
    int s12(X y) { int j = (y == null && c) ? 1 : 2; return y.foo(); }
}
