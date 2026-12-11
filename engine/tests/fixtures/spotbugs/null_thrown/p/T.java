package p;
public class T {
    void a1(Object o) { if (o == null) throw new NullPointerException(); }
    void a2(Object o) { if (o == null) throw new NullPointerException("o"); }
    void a3(Object o, Object q) { if (o == null || q == null) throw new NullPointerException(); }
    void a4(Object o) { throw new NullPointerException(); }
    void a5(Object o, int i) { if (i > 0) throw new NullPointerException(); }
    void a6(Object o) { if (o == null) { System.out.println(); throw new NullPointerException(); } }
    void a7(Object o) { if (o == null) throw new IllegalStateException(); }
    void a8(Object o) { NullPointerException e = new NullPointerException(); if (o == null) throw e; }
    void a9(Object o) { if (o != null) return; throw new NullPointerException(); }
    void a10(Object o) { if (o == null) { throw new java.lang.NullPointerException(); } else { o.hashCode(); } }
    private void a11(Object o) { if (o == null) throw new NullPointerException(); }
    static void a12(Object o) { if (o == null) throw new NullPointerException(); }
    final void a13(Object o) { if (o == null) throw new NullPointerException(); }
    void a14(Object o) { try { if (o == null) throw new NullPointerException(); } catch (RuntimeException e) { } }
    void a15(Object o, Object q) { if (o == null) throw new NullPointerException(); q.hashCode(); }
    void c1() { a1(null); }
    void c2() { a2(null); }
    void c3() { a3(null, "x"); }
    void c3b() { a3("x", null); }
    void c4() { a4(null); }
    void c5() { a5(null, 1); }
    void c6() { a6(null); }
    void c7() { a7(null); }
    void c8() { a8(null); }
    void c9() { a9(null); }
    void c10() { a10(null); }
    void c11() { a11(null); }
    void c12() { a12(null); }
    void c13() { a13(null); }
    void c14() { a14(null); }
    void c15() { a15(null, "x"); }
    void c15b() { a15("x", null); }
}
