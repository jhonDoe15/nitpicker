package signatures;
interface I { boolean eq(Object a, Object b); boolean equals(Object a, Object b); boolean one(Object a); boolean equalsOne(Object a); static boolean st(Object a, Object b) { return a == b; } int num(Object a, Object b); boolean three(Object a, Object b, Object c); default boolean d(Object a, Object b) { return a == b; } }
class V { boolean eq(Object a, Object b) { return a == b; } boolean equals(Object a, Object b) { return a == b; } static int num(Object a, Object b) { return 1; } static boolean st(Object a, Object b) { return a == b; } static boolean strs(String a, Object b) { return a == b; } static boolean equalsOne(Object b) { return b == null; } boolean equalsTwo(Object b) { return b == null; } boolean equalTo(Object b) { return b == null; } static void nothing(Object a, Object b) {} }
class D { String s; Object x, y; int a; I i; V v; java.util.Comparator<Object> c; }
class A1 extends D { public boolean equals(Object o) { return i.eq(x, o); } }
class A2 extends D { public boolean equals(Object o) { return i.equals(x, o); } }
class A3 extends D { public boolean equals(Object o) { return i.one(o); } }
class A4 extends D { public boolean equals(Object o) { return i.equalsOne(o); } }
class A5 extends D { public boolean equals(Object o) { return I.st(x, o); } }
class A6 extends D { public boolean equals(Object o) { return i.num(x, o) == 0; } }
class A7 extends D { public boolean equals(Object o) { return i.d(x, o); } }
class A8 extends D { public boolean equals(Object o) { return v.eq(x, o); } }
class A9 extends D { public boolean equals(Object o) { return v.equals(x, o); } }
class B1 extends D { public boolean equals(Object o) { return V.num(x, o) == 0; } }
class B2 extends D { public boolean equals(Object o) { return V.st(x, o); } }
class B3 extends D { public boolean equals(Object o) { return V.strs(s, o); } }
class B4 extends D { public boolean equals(Object o) { return V.equalsOne(o); } }
class B5 extends D { public boolean equals(Object o) { return v.equalsTwo(o); } }
class B6 extends D { public boolean equals(Object o) { return v.equalTo(o); } }
class B7 extends D { public boolean equals(Object o) { V.nothing(x, o); return a > 1; } }
class B8 extends D { public boolean equals(Object o) { return i.eq(x, o) && i.eq(y, o); } }
class B9 extends D { public boolean equals(Object o) { return i.eq(x, o) && x.equals(o); } }
class C1 extends D { public boolean equals(Object o) { return c.compare(x, o) == 0; } }
class C2 extends D { public boolean equals(Object o) { return x.equals(o) && V.num(x, o) == 0; } }
class C3 extends D { public boolean equals(Object o) { return super.equals(o); } }
class C4 extends D { public boolean equals(Object o) { return super.hashCode() == o.hashCode(); } }
