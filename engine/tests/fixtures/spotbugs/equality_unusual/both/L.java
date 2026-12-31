package both;
interface I { int num(Object a, Object b); boolean eq(Object a, Object b); boolean three(Object a, Object b, Object c); }
class V { static V K = new V(); static int num(Object a, Object b) { return 1; } int inum(Object a, Object b) { return 1; } boolean one(Object b) { return true; } static boolean io(int a, Object b) { return true; } static boolean so(String a, Object b) { return true; } static boolean vo(V a, Object b) { return true; } V me() { return this; } int hash(Object o) { return 1; } }
class D { Object x; int a; I i; V v; java.util.Comparator<Object> c; Class<?> k; String s; static boolean dio(int a, Object b) { return true; } int sink(Object o) { return 1; } }
class A1 extends D { public boolean equals(Object o) { return V.num(this, o) == 0; } }
class A2 extends D { public boolean equals(Object o) { return i.eq(this, o); } }
class A3 extends D { public boolean equals(Object o) { return v.inum(this, o) == 0; } }
class A4 extends D { public boolean equals(Object o) { return c.compare(o, this) == 0; } }
class A5 extends D { public boolean equals(Object o) { return i.three(this, o, x); } }
class A6 extends D { public boolean equals(Object o) { return i.num(this, x) == 0; } }
class A7 extends D { public boolean equals(Object o) { return i.num(this, o) == 0; } }
class A8 extends D { public boolean equals(Object o) { return k.isInstance(o); } }
class A9 extends D { public boolean equals(Object o) { return String.class.isInstance(o); } }
class B1 extends D { public boolean equals(Object o) { return V.K.one(o); } }
class B2 extends D { public boolean equals(Object o) { return new V().one(o); } }
class B3 extends D { public boolean equals(Object o) { return v.me().one(o); } }
class B5 extends D { public boolean equals(Object o) { return v.hash(o) == 1; } }
class B6 extends D { public boolean equals(Object o) { return V.io(3, o); } }
class B7 extends D { public boolean equals(Object o) { return V.io(a, o); } }
class B8 extends D { public boolean equals(Object o) { return D.dio(a, o); } }
class B9 extends D { public boolean equals(Object o) { return dio(3, o); } }
class C1 extends D { static boolean my(int a, Object b) { return true; } public boolean equals(Object o) { return my(a, o); } }
class C2 extends D { static boolean my(String a, Object b) { return true; } public boolean equals(Object o) { return my(s, o); } }
class C3 extends D { static boolean my(String a, Object b) { return true; } public boolean equals(Object o) { return my("a", o); } }
class C4 extends D { public boolean equals(Object o) { return V.so("a", o); } }
class C5 extends D { static boolean my(Object a, Object b) { return true; } public boolean equals(Object o) { return my("a", o); } }
class C6 extends D { static boolean my(D a, Object b) { return true; } public boolean equals(Object o) { return my(this, o); } }
class C7 extends D { public boolean equals(Object o) { return V.num(this, o) == 0 && x.equals(o); } }
class C8 extends D { public boolean equals(Object o) { return V.num(this, o) == 0 && x.equals(o) && s.equals(o); } }
class C9 extends D { public boolean equals(Object o) { return V.num(this, o) == 0 && V.num(this, o) == 1; } }
class E1 extends D { public boolean equals(Object o) { return sink(this) == 1 && sink(o) == 1; } }
class E2 extends D { public boolean equals(Object o) { return new V().inum(this, o) == 0; } }
class E3 extends D { public boolean equals(Object o) { return "a".equals(o); } }
class E4 extends D { static java.util.Set<Object> S; public boolean equals(Object o) { return S.contains(o); } }
class E5 extends D { public boolean equals(Object o) { return V.vo(v, o); } }
