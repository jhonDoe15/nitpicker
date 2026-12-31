package blocks; import java.io.*; import java.util.*;
class Bo { void nop() { } int f; boolean b; static int g; Object o; Runnable r; List<String> l; void w(int i) throws Exception { }
 void a0() { try { if (o != null) w(1); } catch (Exception e) { } }
 void b0() { try { if (o != null) w(1); } catch (Exception e) { } nop(); }
 void c0() { if (g > 7) { try { if (o != null) w(1); } catch (Exception e) { return; } nop(); } }
 void a1() { try { if (o == null) w(1); } catch (Exception e) { } }
 void b1() { try { if (o == null) w(1); } catch (Exception e) { } nop(); }
 void c1() { if (g > 7) { try { if (o == null) w(1); } catch (Exception e) { return; } nop(); } }
 void a2() { try { if (o == null) return; w(1); } catch (Exception e) { } }
 void b2() { try { if (o == null) return; w(1); } catch (Exception e) { } nop(); }
 void c2() { if (g > 7) { try { if (o == null) return; w(1); } catch (Exception e) { return; } nop(); } }
 void a3() { try { if (o == null) throw new Exception(); w(1); } catch (Exception e) { } }
 void b3() { try { if (o == null) throw new Exception(); w(1); } catch (Exception e) { } nop(); }
 void c3() { if (g > 7) { try { if (o == null) throw new Exception(); w(1); } catch (Exception e) { return; } nop(); } }
 void a4() { try { if (o != null) w(1); else w(2); } catch (Exception e) { } }
 void b4() { try { if (o != null) w(1); else w(2); } catch (Exception e) { } nop(); }
 void c4() { if (g > 7) { try { if (o != null) w(1); else w(2); } catch (Exception e) { return; } nop(); } }
 void a5() { try { if (o != null) { w(1); throw new Exception(); } } catch (Exception e) { } }
 void b5() { try { if (o != null) { w(1); throw new Exception(); } } catch (Exception e) { } nop(); }
 void c5() { if (g > 7) { try { if (o != null) { w(1); throw new Exception(); } } catch (Exception e) { return; } nop(); } }
 void a6() { try { while (o != null) w(1); } catch (Exception e) { } }
 void b6() { try { while (o != null) w(1); } catch (Exception e) { } nop(); }
 void c6() { if (g > 7) { try { while (o != null) w(1); } catch (Exception e) { return; } nop(); } }
 void a7() { try { w(1); while (true) w(2); } catch (Exception e) { } }
 void b7() { try { w(1); while (true) w(2); } catch (Exception e) { } nop(); }

 void a8() { try { for (;;) { w(1); } } catch (Exception e) { } }
 void b8() { try { for (;;) { w(1); } } catch (Exception e) { } nop(); }

 void a9() { try { for (;;) { if (o == null) break; w(1); } } catch (Exception e) { } }
 void b9() { try { for (;;) { if (o == null) break; w(1); } } catch (Exception e) { } nop(); }
 void c9() { if (g > 7) { try { for (;;) { if (o == null) break; w(1); } } catch (Exception e) { return; } nop(); } }
 void a10() { try { while (true) { w(1); if (o == null) return; } } catch (Exception e) { } }
 void b10() { try { while (true) { w(1); if (o == null) return; } } catch (Exception e) { } nop(); }

 void a11() { try { while (true) { w(1); if (o == null) break; } } catch (Exception e) { } }
 void b11() { try { while (true) { w(1); if (o == null) break; } } catch (Exception e) { } nop(); }
 void c11() { if (g > 7) { try { while (true) { w(1); if (o == null) break; } } catch (Exception e) { return; } nop(); } }
 void a12() { try { w(1); while (true) { w(1); if (o == null) throw new Exception(); } } catch (Exception e) { } }
 void b12() { try { w(1); while (true) { w(1); if (o == null) throw new Exception(); } } catch (Exception e) { } nop(); }

 void a13() { try { o = o == null ? l : o; } catch (Exception e) { } }
 void b13() { try { o = o == null ? l : o; } catch (Exception e) { } nop(); }
 void c13() { if (g > 7) { try { o = o == null ? l : o; } catch (Exception e) { return; } nop(); } }
 void a14() { try { a: { w(1); if (o == null) break a; w(2); } } catch (Exception e) { } }
 void b14() { try { a: { w(1); if (o == null) break a; w(2); } } catch (Exception e) { } nop(); }
 void c14() { if (g > 7) { try { a: { w(1); if (o == null) break a; w(2); } } catch (Exception e) { return; } nop(); } }
 void a15() { try { if (o != null && l != null) w(1); } catch (Exception e) { } }
 void b15() { try { if (o != null && l != null) w(1); } catch (Exception e) { } nop(); }
 void c15() { if (g > 7) { try { if (o != null && l != null) w(1); } catch (Exception e) { return; } nop(); } }
 void a16() { try { if (o != null || l != null) w(1); } catch (Exception e) { } }
 void b16() { try { if (o != null || l != null) w(1); } catch (Exception e) { } nop(); }
 void c16() { if (g > 7) { try { if (o != null || l != null) w(1); } catch (Exception e) { return; } nop(); } }
 void a17() { try { if (o != null) { w(1); return; } } catch (Exception e) { } }
 void b17() { try { if (o != null) { w(1); return; } } catch (Exception e) { } nop(); }
 void c17() { if (g > 7) { try { if (o != null) { w(1); return; } } catch (Exception e) { return; } nop(); } }
 void a18() { try { if (o == null) return; else w(1); } catch (Exception e) { } }
 void b18() { try { if (o == null) return; else w(1); } catch (Exception e) { } nop(); }
 void c18() { if (g > 7) { try { if (o == null) return; else w(1); } catch (Exception e) { return; } nop(); } }
 void a19() { try { if (l == o) w(1); } catch (Exception e) { } }
 void b19() { try { if (l == o) w(1); } catch (Exception e) { } nop(); }
 void c19() { if (g > 7) { try { if (l == o) w(1); } catch (Exception e) { return; } nop(); } }
 void a20() { try { b = o == null; } catch (Exception e) { } }
 void b20() { try { b = o == null; } catch (Exception e) { } nop(); }
 void c20() { if (g > 7) { try { b = o == null; } catch (Exception e) { return; } nop(); } }
 void a21() { try { if (o != null) { } } catch (Exception e) { } }
 void b21() { try { if (o != null) { } } catch (Exception e) { } nop(); }
 void c21() { if (g > 7) { try { if (o != null) { } } catch (Exception e) { return; } nop(); } }
 void a22() { try { Object z = o; if (z != null) w(2); } catch (Exception e) { } }
 void b22() { try { Object z = o; if (z != null) w(2); } catch (Exception e) { } nop(); }
 void c22() { if (g > 7) { try { Object z = o; if (z != null) w(2); } catch (Exception e) { return; } nop(); } }
 void a23() { try { l.forEach(x -> { }); l.clear(); l.add("a" + g); } catch (Exception e) { } }
 void b23() { try { l.forEach(x -> { }); l.clear(); l.add("a" + g); } catch (Exception e) { } nop(); }
 void c23() { if (g > 7) { try { l.forEach(x -> { }); l.clear(); l.add("a" + g); } catch (Exception e) { return; } nop(); } }
 void a24() { try { w(1); w(2); w(3); w(4); } catch (Exception e) { } }
 void b24() { try { w(1); w(2); w(3); w(4); } catch (Exception e) { } nop(); }
 void c24() { if (g > 7) { try { w(1); w(2); w(3); w(4); } catch (Exception e) { return; } nop(); } }
 void a25() { try { synchronized (o) { } } catch (Exception e) { } }
 void b25() { try { synchronized (o) { } } catch (Exception e) { } nop(); }
 void c25() { if (g > 7) { try { synchronized (o) { } } catch (Exception e) { return; } nop(); } }
 void a26() { try { try { w(1); return; } catch (Error e) { return; } } catch (Exception e) { } }
 void b26() { try { try { w(1); return; } catch (Error e) { return; } } catch (Exception e) { } nop(); }

 void a27() { try { try { w(1); throw new Error(); } catch (Error e) { w(2); } } catch (Exception e) { } }
 void b27() { try { try { w(1); throw new Error(); } catch (Error e) { w(2); } } catch (Exception e) { } nop(); }
 void c27() { if (g > 7) { try { try { w(1); throw new Error(); } catch (Error e) { w(2); } } catch (Exception e) { return; } nop(); } }
 void h0() { try { w(1); io(); } catch (IllegalStateException e) { return; } catch (Exception e) { } }
 void i0() { try { w(1); io(); } catch (IllegalStateException e) { return; } catch (Exception e) { } nop(); }
 void h1() { try { w(1); io(); } catch (IllegalStateException e) { throw e; } catch (Exception e) { } }
 void i1() { try { w(1); io(); } catch (IllegalStateException e) { throw e; } catch (Exception e) { } nop(); }
 void h2() { try { w(1); io(); } catch (IllegalStateException e) { nop(); } catch (Exception e) { } }
 void i2() { try { w(1); io(); } catch (IllegalStateException e) { nop(); } catch (Exception e) { } nop(); }
 void h3() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) return; nop(); } catch (Exception e) { } }
 void i3() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) return; nop(); } catch (Exception e) { } nop(); }
 void h4() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) nop(); else f--; } catch (Exception e) { } }
 void i4() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) nop(); else f--; } catch (Exception e) { } nop(); }
 void h5() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) return; } catch (Exception e) { } }
 void i5() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) return; } catch (Exception e) { } nop(); }
 void h6() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) throw e; } catch (Exception e) { } }
 void i6() { try { w(1); io(); } catch (IllegalStateException e) { if (g > 0) throw e; } catch (Exception e) { } nop(); }
 void h7() { try { w(1); io(); } catch (IllegalStateException e) { return; } catch (Exception e) { return; } }
 void i7() { try { w(1); io(); } catch (IllegalStateException e) { return; } catch (Exception e) { return; } nop(); }
 void h8() { try { w(1); io(); } catch (Exception e) { } catch (Error e) { nop(); } }
 void i8() { try { w(1); io(); } catch (Exception e) { } catch (Error e) { nop(); } nop(); }
 void h9() { try { w(1); io(); } catch (Exception e) { return; } catch (Error e) { nop(); } }
 void i9() { try { w(1); io(); } catch (Exception e) { return; } catch (Error e) { nop(); } nop(); }
 void h10() { try { w(1); io(); } catch (java.io.IOException e) { } catch (Exception e) { } }
 void i10() { try { w(1); io(); } catch (java.io.IOException e) { } catch (Exception e) { } nop(); }
 void h11() { try { w(1); io(); } catch (IllegalStateException e) { while (true) nop(); } catch (Exception e) { } }
 void i11() { try { w(1); io(); } catch (IllegalStateException e) { while (true) nop(); } catch (Exception e) { } nop(); }
 void p0() { if (o != null) try { w(1); } catch (Exception e) { } }
 void q0() { if (o != null) try { w(1); } catch (Exception e) { return; } }
 void p1() { if (g > 0) try { w(1); } catch (Exception e) { } else f--; }
 void q1() { if (g > 0) try { w(1); } catch (Exception e) { return; } else f--; }
 void p2() { while (g > 0) { try { w(1); } catch (Exception e) { } } }
 void q2() { while (g > 0) { try { w(1); } catch (Exception e) { return; } } }
 void p3() { while (g > 0) { try { w(1); } catch (Exception e) { } nop(); } }
 void q3() { while (g > 0) { try { w(1); } catch (Exception e) { return; } nop(); } }
 void p4() { while (g > 0) { nop(); try { w(1); } catch (Exception e) { } if (g > 9) break; } }
 void q4() { while (g > 0) { nop(); try { w(1); } catch (Exception e) { return; } if (g > 9) break; } }
 void p5() { for (String q : l) { try { w(1); } catch (Exception e) { } } }
 void q5() { for (String q : l) { try { w(1); } catch (Exception e) { return; } } }
 void p6() { do { try { w(1); } catch (Exception e) { } } while (g > 0); }
 void q6() { do { try { w(1); } catch (Exception e) { return; } } while (g > 0); }
 void p7() { synchronized (o) { try { w(1); } catch (Exception e) { } } }
 void q7() { synchronized (o) { try { w(1); } catch (Exception e) { return; } } }
 void p8() { try { try { w(1); } catch (Exception e) { } } finally { nop(); } }
 void q8() { try { try { w(1); } catch (Exception e) { return; } } finally { nop(); } }
 void p9() { try { try { w(1); } catch (Exception e) { } } catch (Error e) { nop(); } }
 void q9() { try { try { w(1); } catch (Exception e) { return; } } catch (Error e) { nop(); } }
 void p10() { switch (g) { case 1: try { w(1); } catch (Exception e) { } case 2: nop(); } }
 void q10() { switch (g) { case 1: try { w(1); } catch (Exception e) { return; } case 2: nop(); } }
 void p11() { switch (g) { case 1: try { w(1); } catch (Exception e) { } break; case 2: nop(); } }
 void q11() { switch (g) { case 1: try { w(1); } catch (Exception e) { return; } break; case 2: nop(); } }
 void p12() { switch (g) { case 1 -> { try { w(1); } catch (Exception e) { } } case 2 -> nop(); default -> f--; } }
 void q12() { switch (g) { case 1 -> { try { w(1); } catch (Exception e) { return; } } case 2 -> nop(); default -> f--; } }
 void p13() { if (g > 0) { try { w(1); } catch (Exception e) { } } g = 3; }
 void q13() { if (g > 0) { try { w(1); } catch (Exception e) { return; } } g = 3; }
 void p14() { { try { w(1); } catch (Exception e) { } } }
 void q14() { { try { w(1); } catch (Exception e) { return; } } }
 void p15() { a: { if (g > 0) { try { w(1); } catch (Exception e) { } break a; } nop(); } }
 void q15() { a: { if (g > 0) { try { w(1); } catch (Exception e) { return; } break a; } nop(); } }
 void io() throws IOException { }
}
