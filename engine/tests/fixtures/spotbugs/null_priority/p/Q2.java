package p;
public class Q2 {
    X x; boolean c, d; int k; @Nullable X nf; @Nullable X ng;
    int a1(X y) { if (y != null || c) { k++; } return y.foo(); }
    int a2(X y) { if (c || y != null) { k++; } return y.foo(); }
    int a3(X y) { if (y != null || c || d) { k++; } return y.foo(); }
    int a4(X y) { if (y != null || c) { k++; } else { k--; } return y.foo(); }
    int a5(X y) { X z = null; if (c) { z = y; } if (d) { z = null; } return z.foo(); }
    int a6(X y) { if (y == null) { } return y.foo(); }
    int a7(X y) { if (y != null) { } else { k++; } return y.foo(); }
    int a8(X y) { X z = null; if (c) { z = y; } if (d) { k++; } return z.foo(); }
    int a9(X y) { X z = null; if (c) { z = y; } else { k++; } if (d) { k++; } return z.foo(); }
    int a10(X y) { X z = null; if (c) { z = y; } if (d) { k++; } else { z = null; } return z.foo(); }
    int a11(X y) { X z = null; if (c) { z = y; } else if (d) { k++; } return z.foo(); }
    int a12(X y) { X z = null; switch (k) { case 1: z = y; break; case 2: k++; break; } return z.foo(); }
    int a14(X y) { if (y == null) { k++; } else if (c) { k--; } return y.foo(); }
    int a15(X y) { X z = null; for (int i = 0; i < k; i++) { z = y; } return z.foo(); }
    int a16(X y) { X z = null; while (c) { z = y; c = false; } return z.foo(); }
    int a17(X y) { X z = null; do { z = y; } while (c); return z.foo(); }
    int a18(X y) { X z = c ? (d ? null : y) : y; return z.foo(); }
    int a19(X y) { X z = c ? y : (d ? y : null); return z.foo(); }
    int a20(X y) { if (y == null) { k++; } if (c) { return 0; } return y.foo(); }
    int a21(X y, X w) { X z = y; if (z == null) { k++; } return z.foo(); }
    int a22(X y) { X z = c ? y : null; if (d) { k++; } return z.foo(); }
    int a23(X y) { if (y == null || c) { k++; } else { k--; } return y.foo(); }
    int g1() { if (nf != null && c) { return nf.foo(); } return nf.f; }
    int g2() { if (nf != null && c) { return nf.foo(); } return nf.foo(); }
    int g3() { if (nf != null) { k++; } return nf.foo(); }
    int g4() { if (nf != null) { k++; } return nf.f; }
    int g5() { if (nf == null) { k++; } return nf.foo(); }
    int g6() { X y = nf; if (y != null && c) { return y.foo(); } return y.f; }
    int g7() { if (nf != null && c) { return 1; } return nf.f; }
    int g8() { if (nf != null || c) { k++; } return nf.foo(); }
    int g9() { return nf.foo2(nf); }
    int g10() { k = nf.foo(); return nf.foo(); }
    int g11() { X y = nf; return nf.foo() + y.foo(); }
    int g12() { return c ? nf.foo2(x) : 0; }
    int g13() { return nf.foo2(1 + k); }
    int g14() { int[] a = new int[] { nf.foo() }; return a[0]; }
    int g15() { Object o = nf.next; return o.hashCode(); }
    int g16() { return ng.foo() + nf.foo2(ng); }
    String g17() { return "a" + nf.toString(); }
    int g18() { return ((X) nf).foo(); }
}
