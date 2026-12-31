package nested; import java.io.*; import java.util.*;
class Bo { void nop() { } int f; boolean b; static int g; Object o; Runnable r; List<String> l; void w(int i) throws Exception { }
 void a0() { try { w(1); } catch (Exception e) { } }
 void b0() { try { w(1); } catch (Exception e) { } nop(); }
 void c0() { if (g > 7) { try { w(1); } catch (Exception e) { return; } nop(); } }
 void a1() { try { if (g > 1) w(1); else w(2); } catch (Exception e) { } }
 void b1() { try { if (g > 1) w(1); else w(2); } catch (Exception e) { } nop(); }
 void c1() { if (g > 7) { try { if (g > 1) w(1); else w(2); } catch (Exception e) { return; } nop(); } }
 void a2() { try { if (g > 1) w(1); else w(2); w(3); } catch (Exception e) { } }
 void b2() { try { if (g > 1) w(1); else w(2); w(3); } catch (Exception e) { } nop(); }
 void c2() { if (g > 7) { try { if (g > 1) w(1); else w(2); w(3); } catch (Exception e) { return; } nop(); } }
 void a3() { try { if (g > 1) { if (g > 2) w(1); else w(2); w(3); } } catch (Exception e) { } }
 void b3() { try { if (g > 1) { if (g > 2) w(1); else w(2); w(3); } } catch (Exception e) { } nop(); }
 void c3() { if (g > 7) { try { if (g > 1) { if (g > 2) w(1); else w(2); w(3); } } catch (Exception e) { return; } nop(); } }
 void a4() { try { while (g > 0) w(1); } catch (Exception e) { } }
 void b4() { try { while (g > 0) w(1); } catch (Exception e) { } nop(); }
 void c4() { if (g > 7) { try { while (g > 0) w(1); } catch (Exception e) { return; } nop(); } }
 void a5() { try { while (g > 0) w(1); w(2); } catch (Exception e) { } }
 void b5() { try { while (g > 0) w(1); w(2); } catch (Exception e) { } nop(); }
 void c5() { if (g > 7) { try { while (g > 0) w(1); w(2); } catch (Exception e) { return; } nop(); } }
 void a6() { try { for (int i = 0; i < 3; i++) w(1); } catch (Exception e) { } }
 void b6() { try { for (int i = 0; i < 3; i++) w(1); } catch (Exception e) { } nop(); }
 void c6() { if (g > 7) { try { for (int i = 0; i < 3; i++) w(1); } catch (Exception e) { return; } nop(); } }
 void a7() { try { for (int i = 0; i < 3; i++) w(1); w(2); } catch (Exception e) { } }
 void b7() { try { for (int i = 0; i < 3; i++) w(1); w(2); } catch (Exception e) { } nop(); }
 void c7() { if (g > 7) { try { for (int i = 0; i < 3; i++) w(1); w(2); } catch (Exception e) { return; } nop(); } }
 void a8() { try { do w(1); while (g > 0); } catch (Exception e) { } }
 void b8() { try { do w(1); while (g > 0); } catch (Exception e) { } nop(); }
 void c8() { if (g > 7) { try { do w(1); while (g > 0); } catch (Exception e) { return; } nop(); } }
 void a9() { try { while (true) w(1); } catch (Exception e) { } }
 void b9() { try { while (true) w(1); } catch (Exception e) { } nop(); }

 void a10() { try { while (true) { w(1); if (g > 0) break; } } catch (Exception e) { } }
 void b10() { try { while (true) { w(1); if (g > 0) break; } } catch (Exception e) { } nop(); }
 void c10() { if (g > 7) { try { while (true) { w(1); if (g > 0) break; } } catch (Exception e) { return; } nop(); } }
 void a11() { try { while (true) { w(1); if (g > 0) break; } w(2); } catch (Exception e) { } }
 void b11() { try { while (true) { w(1); if (g > 0) break; } w(2); } catch (Exception e) { } nop(); }
 void c11() { if (g > 7) { try { while (true) { w(1); if (g > 0) break; } w(2); } catch (Exception e) { return; } nop(); } }
 void a12() { try { while (true) { w(1); if (g > 0) return; } } catch (Exception e) { } }
 void b12() { try { while (true) { w(1); if (g > 0) return; } } catch (Exception e) { } nop(); }

 void a13() { try { if (g > 0) throw new Exception(); } catch (Exception e) { } }
 void b13() { try { if (g > 0) throw new Exception(); } catch (Exception e) { } nop(); }
 void c13() { if (g > 7) { try { if (g > 0) throw new Exception(); } catch (Exception e) { return; } nop(); } }
 void a14() { try { if (g > 0) throw new Exception(); w(1); } catch (Exception e) { } }
 void b14() { try { if (g > 0) throw new Exception(); w(1); } catch (Exception e) { } nop(); }
 void c14() { if (g > 7) { try { if (g > 0) throw new Exception(); w(1); } catch (Exception e) { return; } nop(); } }
 void a15() { try { w(1); throw new Exception(); } catch (Exception e) { } }
 void b15() { try { w(1); throw new Exception(); } catch (Exception e) { } nop(); }

 void a16() { try { if (g > 0) { w(1); return; } } catch (Exception e) { } }
 void b16() { try { if (g > 0) { w(1); return; } } catch (Exception e) { } nop(); }
 void c16() { if (g > 7) { try { if (g > 0) { w(1); return; } } catch (Exception e) { return; } nop(); } }
 void a17() { try { if (g > 0) { w(1); return; } w(2); } catch (Exception e) { } }
 void b17() { try { if (g > 0) { w(1); return; } w(2); } catch (Exception e) { } nop(); }
 void c17() { if (g > 7) { try { if (g > 0) { w(1); return; } w(2); } catch (Exception e) { return; } nop(); } }
 void a18() { try { if (g > 0) return; } catch (Exception e) { } }
 void b18() { try { if (g > 0) return; } catch (Exception e) { } nop(); }
 void c18() { if (g > 7) { try { if (g > 0) return; } catch (Exception e) { return; } nop(); } }
 void a19() { try { if (g > 0) w(1); else return; } catch (Exception e) { } }
 void b19() { try { if (g > 0) w(1); else return; } catch (Exception e) { } nop(); }
 void c19() { if (g > 7) { try { if (g > 0) w(1); else return; } catch (Exception e) { return; } nop(); } }
 void a20() { try { if (g > 0) return; else w(1); } catch (Exception e) { } }
 void b20() { try { if (g > 0) return; else w(1); } catch (Exception e) { } nop(); }
 void c20() { if (g > 7) { try { if (g > 0) return; else w(1); } catch (Exception e) { return; } nop(); } }
 void a21() { try { if (g > 0) throw new Exception(); else w(1); } catch (Exception e) { } }
 void b21() { try { if (g > 0) throw new Exception(); else w(1); } catch (Exception e) { } nop(); }
 void c21() { if (g > 7) { try { if (g > 0) throw new Exception(); else w(1); } catch (Exception e) { return; } nop(); } }
 void a22() { try { if (g > 0) w(1); else throw new Exception(); } catch (Exception e) { } }
 void b22() { try { if (g > 0) w(1); else throw new Exception(); } catch (Exception e) { } nop(); }
 void c22() { if (g > 7) { try { if (g > 0) w(1); else throw new Exception(); } catch (Exception e) { return; } nop(); } }
 void a23() { try { f = g > 0 ? 1 : 2; } catch (Exception e) { } }
 void b23() { try { f = g > 0 ? 1 : 2; } catch (Exception e) { } nop(); }
 void c23() { if (g > 7) { try { f = g > 0 ? 1 : 2; } catch (Exception e) { return; } nop(); } }
 void a24() { try { w(g > 0 ? 1 : 2); } catch (Exception e) { } }
 void b24() { try { w(g > 0 ? 1 : 2); } catch (Exception e) { } nop(); }
 void c24() { if (g > 7) { try { w(g > 0 ? 1 : 2); } catch (Exception e) { return; } nop(); } }
 void a25() { try { b = g > 0; } catch (Exception e) { } }
 void b25() { try { b = g > 0; } catch (Exception e) { } nop(); }
 void c25() { if (g > 7) { try { b = g > 0; } catch (Exception e) { return; } nop(); } }
 void a26() { try { b = g > 0; w(1); } catch (Exception e) { } }
 void b26() { try { b = g > 0; w(1); } catch (Exception e) { } nop(); }
 void c26() { if (g > 7) { try { b = g > 0; w(1); } catch (Exception e) { return; } nop(); } }
 void a27() { try { w(1); b = g > 0 && f > 0; } catch (Exception e) { } }
 void b27() { try { w(1); b = g > 0 && f > 0; } catch (Exception e) { } nop(); }
 void c27() { if (g > 7) { try { w(1); b = g > 0 && f > 0; } catch (Exception e) { return; } nop(); } }
 void a28() { try { synchronized (o) { w(1); } } catch (Exception e) { } }
 void b28() { try { synchronized (o) { w(1); } } catch (Exception e) { } nop(); }
 void c28() { if (g > 7) { try { synchronized (o) { w(1); } } catch (Exception e) { return; } nop(); } }
 void a29() { try { synchronized (o) { w(1); } w(2); } catch (Exception e) { } }
 void b29() { try { synchronized (o) { w(1); } w(2); } catch (Exception e) { } nop(); }
 void c29() { if (g > 7) { try { synchronized (o) { w(1); } w(2); } catch (Exception e) { return; } nop(); } }
 void a30() { try { try { w(1); } finally { nop(); } } catch (Exception e) { } }
 void b30() { try { try { w(1); } finally { nop(); } } catch (Exception e) { } nop(); }
 void c30() { if (g > 7) { try { try { w(1); } finally { nop(); } } catch (Exception e) { return; } nop(); } }
 void a31() { try { try { w(1); } finally { nop(); } w(2); } catch (Exception e) { } }
 void b31() { try { try { w(1); } finally { nop(); } w(2); } catch (Exception e) { } nop(); }
 void c31() { if (g > 7) { try { try { w(1); } finally { nop(); } w(2); } catch (Exception e) { return; } nop(); } }
 void a32() { try { try { w(1); } catch (Error e) { nop(); } } catch (Exception e) { } }
 void b32() { try { try { w(1); } catch (Error e) { nop(); } } catch (Exception e) { } nop(); }
 void c32() { if (g > 7) { try { try { w(1); } catch (Error e) { nop(); } } catch (Exception e) { return; } nop(); } }
 void a33() { try { try { w(1); } catch (Error e) { nop(); } w(2); } catch (Exception e) { } }
 void b33() { try { try { w(1); } catch (Error e) { nop(); } w(2); } catch (Exception e) { } nop(); }
 void c33() { if (g > 7) { try { try { w(1); } catch (Error e) { nop(); } w(2); } catch (Exception e) { return; } nop(); } }
 void a34() { try { try { w(1); } catch (Error e) { } } catch (Exception e) { } }
 void b34() { try { try { w(1); } catch (Error e) { } } catch (Exception e) { } nop(); }
 void c34() { if (g > 7) { try { try { w(1); } catch (Error e) { } } catch (Exception e) { return; } nop(); } }
 void a35() { try { try { w(1); } catch (Error e) { throw e; } w(2); } catch (Exception e) { } }
 void b35() { try { try { w(1); } catch (Error e) { throw e; } w(2); } catch (Exception e) { } nop(); }
 void c35() { if (g > 7) { try { try { w(1); } catch (Error e) { throw e; } w(2); } catch (Exception e) { return; } nop(); } }
 void a36() { try { try { w(1); } catch (Error e) { return; } w(2); } catch (Exception e) { } }
 void b36() { try { try { w(1); } catch (Error e) { return; } w(2); } catch (Exception e) { } nop(); }
 void c36() { if (g > 7) { try { try { w(1); } catch (Error e) { return; } w(2); } catch (Exception e) { return; } nop(); } }
 void a37() { try { switch (g) { case 1: w(1); break; default: w(2); } } catch (Exception e) { } }
 void b37() { try { switch (g) { case 1: w(1); break; default: w(2); } } catch (Exception e) { } nop(); }
 void c37() { if (g > 7) { try { switch (g) { case 1: w(1); break; default: w(2); } } catch (Exception e) { return; } nop(); } }
 void a38() { try { switch (g) { case 1: w(1); break; default: w(2); } w(3); } catch (Exception e) { } }
 void b38() { try { switch (g) { case 1: w(1); break; default: w(2); } w(3); } catch (Exception e) { } nop(); }
 void c38() { if (g > 7) { try { switch (g) { case 1: w(1); break; default: w(2); } w(3); } catch (Exception e) { return; } nop(); } }
 void a39() { try { switch (g) { case 1: w(1); } } catch (Exception e) { } }
 void b39() { try { switch (g) { case 1: w(1); } } catch (Exception e) { } nop(); }
 void c39() { if (g > 7) { try { switch (g) { case 1: w(1); } } catch (Exception e) { return; } nop(); } }
 void a40() { try { switch (g) { case 1: w(1); case 2: w(2); } } catch (Exception e) { } }
 void b40() { try { switch (g) { case 1: w(1); case 2: w(2); } } catch (Exception e) { } nop(); }
 void c40() { if (g > 7) { try { switch (g) { case 1: w(1); case 2: w(2); } } catch (Exception e) { return; } nop(); } }
 void a41() { try { switch (g) { case 1: w(1); return; } } catch (Exception e) { } }
 void b41() { try { switch (g) { case 1: w(1); return; } } catch (Exception e) { } nop(); }
 void c41() { if (g > 7) { try { switch (g) { case 1: w(1); return; } } catch (Exception e) { return; } nop(); } }
 void a42() { try { switch (g) { case 1: w(1); return; } w(1); } catch (Exception e) { } }
 void b42() { try { switch (g) { case 1: w(1); return; } w(1); } catch (Exception e) { } nop(); }
 void c42() { if (g > 7) { try { switch (g) { case 1: w(1); return; } w(1); } catch (Exception e) { return; } nop(); } }
 void a43() { try { if (g > 0) { w(1); throw new Exception(); } w(2); } catch (Exception e) { } }
 void b43() { try { if (g > 0) { w(1); throw new Exception(); } w(2); } catch (Exception e) { } nop(); }
 void c43() { if (g > 7) { try { if (g > 0) { w(1); throw new Exception(); } w(2); } catch (Exception e) { return; } nop(); } }
 void a44() { try { for (String s : l) w(1); } catch (Exception e) { } }
 void b44() { try { for (String s : l) w(1); } catch (Exception e) { } nop(); }
 void c44() { if (g > 7) { try { for (String s : l) w(1); } catch (Exception e) { return; } nop(); } }
 void a45() { try { for (String s : l) { if (s == null) continue; w(1); } } catch (Exception e) { } }
 void b45() { try { for (String s : l) { if (s == null) continue; w(1); } } catch (Exception e) { } nop(); }
 void c45() { if (g > 7) { try { for (String s : l) { if (s == null) continue; w(1); } } catch (Exception e) { return; } nop(); } }
 void a46() { try { for (String s : l) { if (s == null) break; w(1); } } catch (Exception e) { } }
 void b46() { try { for (String s : l) { if (s == null) break; w(1); } } catch (Exception e) { } nop(); }
 void c46() { if (g > 7) { try { for (String s : l) { if (s == null) break; w(1); } } catch (Exception e) { return; } nop(); } }
 void a47() { try { a: { w(1); if (g > 0) break a; w(2); } } catch (Exception e) { } }
 void b47() { try { a: { w(1); if (g > 0) break a; w(2); } } catch (Exception e) { } nop(); }
 void c47() { if (g > 7) { try { a: { w(1); if (g > 0) break a; w(2); } } catch (Exception e) { return; } nop(); } }
 void a48() { try { w(1); w(2); return; } catch (Exception e) { } }
 void b48() { try { w(1); w(2); return; } catch (Exception e) { } nop(); }

 void a49() { try { { w(1); } } catch (Exception e) { } }
 void b49() { try { { w(1); } } catch (Exception e) { } nop(); }
 void c49() { if (g > 7) { try { { w(1); } } catch (Exception e) { return; } nop(); } }
 void a50() { try { if (g > 0) w(1); } catch (Exception e) { } }
 void b50() { try { if (g > 0) w(1); } catch (Exception e) { } nop(); }
 void c50() { if (g > 7) { try { if (g > 0) w(1); } catch (Exception e) { return; } nop(); } }
 void a51() { try { if (g > 0 || f > 0) w(1); } catch (Exception e) { } }
 void b51() { try { if (g > 0 || f > 0) w(1); } catch (Exception e) { } nop(); }
 void c51() { if (g > 7) { try { if (g > 0 || f > 0) w(1); } catch (Exception e) { return; } nop(); } }
 void a52() { try { if (g > 0) { w(1); w(2); } else { } } catch (Exception e) { } }
 void b52() { try { if (g > 0) { w(1); w(2); } else { } } catch (Exception e) { } nop(); }
 void c52() { if (g > 7) { try { if (g > 0) { w(1); w(2); } else { } } catch (Exception e) { return; } nop(); } }
 void a53() { try { if (o instanceof String s && s.isEmpty()) w(1); } catch (Exception e) { } }
 void b53() { try { if (o instanceof String s && s.isEmpty()) w(1); } catch (Exception e) { } nop(); }
 void c53() { if (g > 7) { try { if (o instanceof String s && s.isEmpty()) w(1); } catch (Exception e) { return; } nop(); } }
 void a54() { try { while (g > 0) { w(1); if (f > 1) return; } } catch (Exception e) { } }
 void b54() { try { while (g > 0) { w(1); if (f > 1) return; } } catch (Exception e) { } nop(); }
 void c54() { if (g > 7) { try { while (g > 0) { w(1); if (f > 1) return; } } catch (Exception e) { return; } nop(); } }
 void a55() { try { while (g > 0) { w(1); return; } } catch (Exception e) { } }
 void b55() { try { while (g > 0) { w(1); return; } } catch (Exception e) { } nop(); }
 void c55() { if (g > 7) { try { while (g > 0) { w(1); return; } } catch (Exception e) { return; } nop(); } }
 void a56() { try { if (g > 0) { while (true) w(1); } } catch (Exception e) { } }
 void b56() { try { if (g > 0) { while (true) w(1); } } catch (Exception e) { } nop(); }
 void c56() { if (g > 7) { try { if (g > 0) { while (true) w(1); } } catch (Exception e) { return; } nop(); } }
 void a57() { try { r = () -> { }; } catch (Exception e) { } }
 void b57() { try { r = () -> { }; } catch (Exception e) { } nop(); }
 void c57() { if (g > 7) { try { r = () -> { }; } catch (Exception e) { return; } nop(); } }
 void a58() { try { try (InputStream i = new FileInputStream("a")) { w(1); } w(2); } catch (Exception e) { } }
 void b58() { try { try (InputStream i = new FileInputStream("a")) { w(1); } w(2); } catch (Exception e) { } nop(); }
 void c58() { if (g > 7) { try { try (InputStream i = new FileInputStream("a")) { w(1); } w(2); } catch (Exception e) { return; } nop(); } }
 void a59() { try { int q = 0; q++; q++; q++; q++; } catch (Exception e) { } }
 void b59() { try { int q = 0; q++; q++; q++; q++; } catch (Exception e) { } nop(); }
 void c59() { if (g > 7) { try { int q = 0; q++; q++; q++; q++; } catch (Exception e) { return; } nop(); } }
 void a60() { try { System.exit(1); w(1); } catch (Exception e) { } }
 void b60() { try { System.exit(1); w(1); } catch (Exception e) { } nop(); }
 void c60() { if (g > 7) { try { System.exit(1); w(1); } catch (Exception e) { return; } nop(); } }
 void a61() { try { assert g > 0; } catch (Exception e) { } }
 void b61() { try { assert g > 0; } catch (Exception e) { } nop(); }
 void c61() { if (g > 7) { try { assert g > 0; } catch (Exception e) { return; } nop(); } }
 void a62() { try { assert g > 0; w(1); } catch (Exception e) { } }
 void b62() { try { assert g > 0; w(1); } catch (Exception e) { } nop(); }
 void c62() { if (g > 7) { try { assert g > 0; w(1); } catch (Exception e) { return; } nop(); } }
 void h0() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { return; } catch (Exception e) { } }
 void i0() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { return; } catch (Exception e) { } nop(); }
 void h1() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { throw e; } catch (Exception e) { } }
 void i1() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { throw e; } catch (Exception e) { } nop(); }
 void h2() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { nop(); } catch (Exception e) { } }
 void i2() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { nop(); } catch (Exception e) { } nop(); }
 void h3() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) return; nop(); } catch (Exception e) { } }
 void i3() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) return; nop(); } catch (Exception e) { } nop(); }
 void h4() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) nop(); else f--; } catch (Exception e) { } }
 void i4() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) nop(); else f--; } catch (Exception e) { } nop(); }
 void h5() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) return; } catch (Exception e) { } }
 void i5() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) return; } catch (Exception e) { } nop(); }
 void h6() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) throw e; } catch (Exception e) { } }
 void i6() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { if (g > 0) throw e; } catch (Exception e) { } nop(); }
 void h7() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { return; } catch (Exception e) { return; } }
 void i7() { try { w(1); if (g > 99) io(); } catch (IllegalStateException e) { return; } catch (Exception e) { return; } nop(); }
 void h8() { try { w(1); if (g > 99) io(); } catch (Exception e) { } catch (Error e) { nop(); } }
 void i8() { try { w(1); if (g > 99) io(); } catch (Exception e) { } catch (Error e) { nop(); } nop(); }
 void h9() { try { w(1); if (g > 99) io(); } catch (Exception e) { return; } catch (Error e) { nop(); } }
 void i9() { try { w(1); if (g > 99) io(); } catch (Exception e) { return; } catch (Error e) { nop(); } nop(); }
 void h10() { try { w(1); if (g > 99) io(); } catch (java.io.IOException e) { } catch (Exception e) { } }
 void i10() { try { w(1); if (g > 99) io(); } catch (java.io.IOException e) { } catch (Exception e) { } nop(); }
 void io() throws IOException { }
}
