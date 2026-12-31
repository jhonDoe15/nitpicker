package volatiles;
import java.util.concurrent.atomic.*;
class W { static Object in() { return null; } static Object k, z; static final Object fin; static volatile Object x; static volatile AtomicLong al; static volatile Object y = null; static { fin = in(); }
  static void a() { if (k == null || x != null) return; x = new Object(); x.hashCode(); }
  static void b() { if (x != null) return; x = new Object(); x.hashCode(); }
  static void c() { if (x == null) { x = new Object(); x.hashCode(); } }
  static void d() { if (fin == null || x != null) return; x = new Object(); x.hashCode(); }
  static void e() { if (k == null || x != null) return; x = new Object();  }
  static void f() { if (al != null) return; al = new AtomicLong(); al.get();  }
  static void g() { if (fin == null || al != null) return; al = new AtomicLong(); al.get();  }
  static void h() { if (k == null || al != null) return; al = new AtomicLong(); al.get();  }
  static void i() { if (fin == null || y != null) return; y = new Object(); y.hashCode(); }
  static void j() { if (k == null) return; if (x != null) return; x = new Object(); x.hashCode(); }
  static void l() { if (z != null || k == null || x != null) return; x = new Object(); x.hashCode(); }
  static void m() { if (k != null || x != null) return; x = new Object(); x.hashCode(); }
  static void n() { if (k == null) { in(); } if (x == null) { x = new Object(); x.hashCode(); } }
  static void o() { if (x == null) { if (k == null) in(); x = new Object(); x.hashCode(); } }
  static void p() { if (x == null && k == null) { x = new Object(); x.hashCode(); } }
  static void q() { if (k == null && x == null) { x = new Object(); x.hashCode(); } }
  static void r() { if (k == null) { x = new Object(); x.hashCode(); } }
  static void s() { if (k == null) { x = new Object(); x.hashCode(); k = new Object(); } }
  static void t() { if (k == null) { z = new Object(); z.hashCode(); } }
  static Object u() { if (x == null) { synchronized (W.class) { if (x == null) { x = new Object(); } } } return x.hashCode(); }
  static Object v() { if (x == null) { synchronized (W.class) { if (x == null) { Object t = new Object(); x = t; } } } x.hashCode(); return x; }
  static Object w() { if (x == null) { synchronized (W.class) { x = new Object(); x.hashCode(); } } return x; }
  static volatile Object[] arr; static volatile String s;
  static Object aa() { if (arr == null) { arr = new Object[1]; arr[0] = "a"; } return arr; }
  static Object ab() { if (arr == null) { arr = new Object[1]; } return arr; }
  static Object ac() { if (s == null) { s = new String("a"); s.length(); } return s; }
}
