package shapes;
class V<T> { static boolean oneS(String a) { return true; } static boolean os(Object a, String b) { return true; } static boolean io(int a, Object b) { return true; } static boolean ooo(Object a, Object b, Object c) { return true; } static boolean o(Object a) { return true; } static boolean oi(Object b, int a) { return true; } static boolean vv(V a, V b) { return true; } static Boolean box(Object a, Object b) { return true; }
 boolean str(String a) { return true; } boolean so(String a, Object b) { return true; } boolean gen(T a) { return true; } Boolean boxed(Object b) { return true; } static <E> boolean gs(E a, E b) { return true; } static boolean arr(Object[] a, Object b) { return true; } static boolean arrs(Object[] a, Object[] b) { return true; } static boolean va(Object... b) { return true; } static boolean none() { return true; } boolean object(V b) { return true; } static <E extends V> boolean bound(E a, E b) { return true; } private boolean priv(Object b) { return true; }}
class D { String s; Object x, y; int a; V<Object> v; Object[] r; boolean own(Object o) { return a == 3; } final boolean fin(Object o) { return a == 3; } }
class A1 extends D { public boolean equals(Object o) { return V.oneS(s); } }
class A2 extends D { public boolean equals(Object o) { return V.os(o, s); } }
class A3 extends D { public boolean equals(Object o) { return V.io(a, o); } }
class A4 extends D { public boolean equals(Object o) { return V.ooo(x, o, x); } }
class A5 extends D { public boolean equals(Object o) { return V.o(o); } }
class A6 extends D { public boolean equals(Object o) { return V.oi(o, a); } }
class A7 extends D { public boolean equals(Object o) { return V.vv(v, v); } }
class A8 extends D { public boolean equals(Object o) { return V.box(x, o); } }
class A9 extends D { public boolean equals(Object o) { return v.str(s); } }
class B1 extends D { public boolean equals(Object o) { return v.so(s, o); } }
class B2 extends D { public boolean equals(Object o) { return v.gen(o); } }
class B3 extends D { public boolean equals(Object o) { return v.boxed(o); } }
class B4 extends D { public boolean equals(Object o) { return V.gs(x, o); } }
class B5 extends D { public boolean equals(Object o) { return V.arr(r, o); } }
class B6 extends D { public boolean equals(Object o) { return V.arrs(r, r); } }
class B7 extends D { public boolean equals(Object o) { return V.va(x, o); } }
class B8 extends D { public boolean equals(Object o) { return V.none(); } }
class B9 extends D { public boolean equals(Object o) { return v.object(v); } }
class C1 extends D { public boolean equals(Object o) { return V.bound(v, v); } }
class C2 extends D { public boolean equals(Object o) { return own(o); } }
class C3 extends D { public boolean equals(Object o) { return fin(o); } }
class C4 extends D { public boolean equals(Object o) { return priv(o); } private boolean priv(Object b) { return a > 1; } }
class C5 extends D { public boolean equals(Object o) { return super.own(o); } }
class C6 extends D { public boolean equals(Object o) { return s.contentEquals("x"); } }
class C7 extends D { java.util.Set<Object> t; public boolean equals(Object o) { return t.contains(o); } }
class C8 extends D { Boolean t; public boolean equals(Object o) { return t; } }
class C9 extends D { public boolean equals(Object o) { return V.o(o) && own(o); } }
class E1 extends D { public boolean equals(Object o) { return own(x) && own(o); } }
class E2 extends D { public boolean equals(Object o) { return priv(o); } boolean priv(Object b) { return a > 1; } }
class E3 extends D { public boolean equals(Object o) { return priv(o); } static boolean priv(Object b) { return b == null; } }
class E4 extends D { public boolean equals(Object o) { return this.equals(o); } }
class E5 extends D { public boolean equals(Object o) { return equals(o, 1); } boolean equals(Object b, int c) { return a > 1; } }
class E6 extends D { E6 t; public boolean equals(Object o) { return equals(t); } boolean equals(E6 b) { return a > 1; } }
