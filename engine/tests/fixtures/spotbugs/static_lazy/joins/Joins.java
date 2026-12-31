package joins;
public class Joins { static Object c; static volatile boolean vv; static boolean z, y; static Object in() { return null; } static void op() {}
  static void a() { if (c != null || z) c = in(); }
  static void b() { if (z || c != null) c = in(); }
  static void c() { if (z || c != null) { op(); c = in(); } }
  static void d() { if (z || c != null) op(); c = in(); }
  static void e() { if (z || c != null) op(); c = null; }
  static void f() { if (c != null || z) op(); c = null; }
  static void g() { if (z || c != null) { op(); } else { c = in(); } }
  static void h() { if (c != null || z) { op(); } else { c = in(); } }
  static void i() { if (c != null) c = in(); }
  static void j() { if (c != null) op(); c = null; }
  static void k() { if (!(z && c == null)) return; c = in(); }
  static void l() { if (!(z && c == null)) c = in(); }
  static void m() { if (z && c != null) c = in(); }
  static void n() { if (z && c != null) return; c = in(); }
  static void o() { if (c != null && z) return; c = in(); }
  static void p() { if (c != null && z) c = in(); }
  static void q() { if (y || c != null || z) return; c = in(); }
  static void r() { if (y && (c != null || z)) return; c = in(); }
  static void s() { if (y && (c != null || z)) c = in(); }
  static void t() { if ((y || c != null) && z) return; c = in(); }
  static void u() { if ((c != null || y) && z) return; c = in(); }
  static void v() { if ((c != null || y) && z) c = in(); }
  static void w() { if ((y || c != null) && z) c = in(); }
  static void x() { while (z || c != null) { c = in(); } }
  static void yy() { while (z || c != null) { op(); } c = in(); }
  static void zz() { if (!(c == null)) return; c = in(); }
  static Object ab() { return z || c != null ? c : (c = in()); }
  static Object ac() { return c != null || z ? c : (c = in()); }
  static void ad() { if (!(c == null || z)) return; c = in(); }
  static void ae() { if (!(c == null || z)) c = in(); }
  static void af() { if (!(z || c == null)) return; c = in(); }
  static void ag() { if (!(z || c == null)) c = in(); }
}
