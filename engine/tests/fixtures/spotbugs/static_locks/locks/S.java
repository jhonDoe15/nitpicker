package locks;
import java.util.*;
import java.util.concurrent.*;
class S { static int c; static Object o; static final Object L = new Object(); private final Object mine = new Object(); int f; S(int v) { f = v; }
 synchronized void a1() { synchronized (L) { } c = 1; } // syncm-inner-after
 synchronized void a2() { synchronized (L) { c = 1; } } // syncm-in-L
 synchronized void a3() { synchronized (mine) { } c = 1; } // syncm-mine-after
 void b1() { synchronized (mine) { o = new Object(); } } // mine-new
 void b2() { synchronized (mine) { o = null; } } // mine-null
 synchronized void b3() { o = null; } // syncm-null
 synchronized void b4() { o = new Object(); } // syncm-new
 void b5() { synchronized (mine) { f = 1; o = new Object(); } } // mine-f-new
 synchronized void b6() { if (o == null) o = new Object(); } // syncm-lazy
 synchronized Object b7() { if (o == null) o = new Object(); return o; } // syncm-lazy-ret
 synchronized void b8() { o = this; } // syncm-this
 synchronized void b9() { try { c = 3; } catch (Exception e) { c = 4; } } // try
 static synchronized void c1() { c = 3; } // static-sync
 synchronized void c2() { c++; } // inc
 synchronized void c3() { c += f; } // plus
 synchronized void c4() { S.c = 3; } // qualified
 synchronized void c5() { Tz.c = 3; } // other
 synchronized void c6() { Runnable r = () -> { c = 3; }; } // lambda
 private synchronized void c7() { c = 3; } // private
 synchronized void c8(Object p) { synchronized (p) { c = 2; } c = 3; } // both
 void c9() { synchronized (this) { c = 1; } c = 2; } // out
 static void d1(S s) { synchronized (s) { c = 1; } } // static-method
 S() { synchronized (this) { c = 1; } } // ctor
 synchronized void d2() { if (f > 3) return; c = 3; } // return
 synchronized void d3() { L.notifyAll(); c = 3; } // notify
 void d4() { synchronized (this) { if (f > 2) return; c = 3; } } // block-return
 void d5() { synchronized (this) { while (f > 2) { f--; if (f == 1) continue; c = 3; } } } // block-loop
 void d6() { synchronized (this) { if (f > 2) { c = 3; return; } } } // before-return
 void d7() { synchronized (this) { if (f > 2) { return; } else { c = 3; } } } // else-return
 static Object z1; Runnable d8() { return () -> { z1 = null; }; } // lambda-null
 static Object z2; Runnable d9() { return () -> { if (z2 == null) z2 = new Object(); }; } // lambda-lazy
 static Object z3; Runnable e1() { return () -> { synchronized (this) { z3 = null; } }; } // lambda-sync
 static Object z4; Runnable e2() { return () -> { f = 1; z4 = null; }; } // lambda-inst
 static Object z5; private Runnable e3() { return () -> { f = 1; z5 = this; }; } // lambda-inst2
}
class Tz { static int c; }
class Tu { static Object z; static void a() { if (z == null) z = new ConcurrentHashMap<String, String>(); } // juc-new
}
class Tv { static Object z; static void a() { if (z == null) z = Executors.newCachedThreadPool(); } // juc-call
}
class Tw { static ExecutorService z; static void a() { if (z == null) z = null; if (z == null) z = mk(); } static ExecutorService mk() { return null; } // juc-field
}
class Tx { static Object z; static void a(ExecutorService q) { if (z == null) z = new Object(); } // juc-param
}
class Ty { static Object z; static void a() { TimeUnit q = TimeUnit.DAYS; if (z == null) z = new Object(); } // juc-enum
}
class Ua { static Object z; static void a() { if (z == null) z = new Object(); } ConcurrentMap<String, String> m() { return null; } // juc-return
}
class Ub { static Object z; static void a() { if (z == null) z = new Object(); } private static final long q = 3; static boolean k; static synchronized void w() { k = true; } // x
}
class Uc { static Object z; static void a() { if (z == null) z = new Object(); } void w(Ud u) { u.v = 3; } // othervol
}
class Ud { volatile int v; }
