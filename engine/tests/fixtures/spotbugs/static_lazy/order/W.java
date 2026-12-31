package order;
import java.util.*;
class W { int f; final Object mine = new Object(); static final Object L = new Object(); static class Own { Own() {} static Own of() { return null; } void touch() {} } Object im; W(int v) { f = v; } int foo() { return f; } static Object mk() { return new Object(); } static String str() { return "a"; }
 static Object o1; void a1() { Object k = o1; o1 = null; } // objread
 static Object o2; void a2() { if (o2 == null) o2 = "x"; } // isnull-const
 static Object o3; void a3() { if (o3 == null) o3 = mk(); } // isnull-call
 static Object o4; void a4() { if (o4 == null) o4 = new Object(); } // isnull-new
 static String o5; void a5() { if (o5 == null) o5 = str(); } // isnull-str
 static Object o6; void a6(Object x) { if (o6 == null) o6 = x; } // isnull-param
 static Object o7; void a7() { if (o7 == null) { foo(); o7 = new Object(); } } // isnull-foo
 static Object o8; void a8() { if (o8 != null) return; o8 = new Object(); } // return
 static Object o9; Object a9() { if (o9 != null) return o9; o9 = mk(); return o9; } // return-call
 static int[] b1; void b1() { if (b1 == null) b1 = new int[3]; } // newarray
 static Own b2; void b2() { if (b2 == null) b2 = Own.of(); } // own-of
 static Own b3; void b3() { if (b3 == null) { b3 = new Own(); b3.touch(); } } // own-touch
 static Own b4; void b4() { if (b4 == null) { Own x = new Own(); x.touch(); b4 = x; } } // own-local
 static Own b5; void b5() { if (b5 == null) b5 = this.f > 3 ? new Own() : null; } // cond-new
 static Object b6; void b6() { if (f > 3) b6 = new Object(); } // flag
 static Object b7; void b7() { if (f > 3 && b7 == null) b7 = new Object(); } // and
 static Object b8; void b8() { if (b8 == null || f > 3) b8 = new Object(); } // or
 static Object b9; void b9() { Object l = b9; if (l == null) b9 = new Object(); } // via-local
 static long c1; void c1() { c1 = System.currentTimeMillis(); } // millis
 static long c2; void c2(long x) { c2 = x; } // longparam
 static long c3; void c3() { long t = System.currentTimeMillis(); c3 = t; } // millis-local
 static Date c4; void c4() { c4 = new Date(); } // date
 static long c5; void c5() { c5 = System.nanoTime() / 3; } // nano-div
 static Object c6; void c6() { foo(); c6 = this; } // this
 static Object c7; void c7() { c7 = W.L; } // const
 static Object c8; Runnable c8() { return () -> { c8 = this; }; } // lambda-this
 static int c9; void c9() { for (int i = 0; i < 3; i++) c9 = i; } // loopi
 static int d1; void d1() { d1 = 3; d1++; } // write-inc
 static int d2; void d2() { d1 = 3; d2 = d1; } // copy-other
 static int d3; void d3() { if (d1 == 0) d3 = 3; } // other-guard
 static Object d4; void d4() { if (d4 != null) d4 = new Object(); } // notnull-new
 static Object d5; void d5() { if (d5 != null) { d5.hashCode(); d5 = null; } } // notnull-null
 static Object d6; void d6() { d6.hashCode(); d6 = null; } // deref-null
 static boolean d7; void d7() { if (!d7) { foo(); d7 = true; } } // once
 static boolean d8; void d8() { if (d8) return; d8 = true; foo(); } // once2
 static volatile Object d9; void d9() { if (d9 == null) d9 = new Object(); } // volatile
 static volatile int e1; void e1() { e1 = 3; } // volatile-int
 static int[] e2; void e2() { e2 = new int[4]; } // array
 static List<String> e3; void e3() { e3 = new ArrayList<>(); e3.add("x"); } // fill
 static double e4; void e4() { e4 = Math.random(); } // random
 static List<String> e5; void e5() { if (e5 == null) { e5 = new ArrayList<>(); e5.add("x"); } } // lazyfill
 static List<String> e6; static void e6() { if (e6 == null) { e6 = new ArrayList<>(); if (L != null) e6.add("x"); } } // lazyfill-static
 static List<String> e7; static void e7() { if (e7 == null) { e7 = new ArrayList<>(); fill(e7); } } static void fill(List<String> x) { x.add("y"); } // lazyfill-call
 static Object e8; static void e8() { synchronized (L) { if (e8 == null) e8 = new Object(); } } // lazy-lock
 static Object e9; static void e9() { if (e9 == null) { synchronized (L) { e9 = new Object(); } } } // lazy-lock-in
 private static Object f1; private static void f1() { if (f1 == null) f1 = new Object(); } // lazy-priv
 private static Object f2; public static void f2() { if (f2 == null) f2 = new Object(); } // lazy-pubm
 static Class<?> f3; static void f3() { if (f3 == null) f3 = String.class; } // lazy-class
 static Integer f4; static void f4() { if (f4 == null) f4 = 5; } // lazy-integer
 static Object f5; static void f5() throws Exception { if (f5 == null) { try { f5 = Class.forName("x"); } catch (Exception e) { throw e; } } } // lazy-try
 static Object f6; static void f6() { while (f6 == null) f6 = new Object(); } // lazy-while
 static Object f7; static Object f7() { return f7 == null ? f7 = new Object() : f7; } // lazy-ternary
 static Object f8; static void f8() { if (f8 == null) { f8 = new Object(); f8 = new Object(); } } // lazy-twice
 static Object f9; static void f9() { f9 = new Object(); if (f9 == null) f9 = new Object(); } // lazy-after
 static Object g1; static void g1() { if (g1 == null) { g1 = new Object(); } else { g1.hashCode(); } } // lazy-else
 static Map<String,String> g2; static void g2() { if (g2 == null) { g2 = new HashMap<>(); g2.put("a", str()); g2.put("b", "c"); } } // lazy-map2
 static Own g3; static void g3() { if (g3 == null) { g3 = new Own(); g3.touch(); System.gc(); } } // own-static
 static Own g4; static void g4() { if (g4 == null) { g4 = Own.of(); g4.touch(); } } // own-of-touch
 static StringBuilder g5; static void g5() { if (g5 == null) { g5 = new StringBuilder(); g5.append("x"); } } // lazy-sb
 static Object g6; static void g6() { if (g6 == null) { g6 = new Object(); W.L.notifyAll(); } } // lazy-other
}
class W2 { static Object k1; static void k1() { if (k1 == null) k1 = new Object(); } // alone
 static Object k2; static void main(String[] a) { if (k2 == null) k2 = new Object(); } // main
 static Object k3; static { if (k3 == null) k3 = new Object(); } // clinit
 static Object k4; W2() { if (k4 == null) k4 = new Object(); } // ctor
 static Object k5; void init() { if (k5 == null) k5 = new Object(); } // init
 static javax.swing.JButton k6; static void k6() { if (k6 == null) k6 = new javax.swing.JButton(); } // swing
}
