package order;
class V { int f; boolean one(Object b) { return true; } static boolean two(Object a, Object b) { return true; } V in; static int compare(Object a, Object b) { return 1; } int compareTo(Object b) { return 1; } }
class D { Object x; int a; V v; java.util.Comparator<Object> c; Comparable<Object> p; V[] r; }
class A1 extends D { public boolean equals(Object o) { return v.one(x); } }
class A2 extends D { public boolean equals(Object o) { return V.two(x, x); } }
class A3 extends D { public boolean equals(Object o) { return v.in.one(o); } }
class A5 extends D { public boolean equals(Object o) { return V.compare(this, o) == 0; } }
class A6 extends D { public boolean equals(Object o) { return c.compare(this, this) == 0; } }
class A7 extends D { public boolean equals(Object o) { return c.compare(this, x) == 0; } }
class A8 extends D { public boolean equals(Object o) { return p.compareTo(o) == 0; } }
class A9 extends D { public boolean equals(Object o) { return c.compare(this, o) == 0 && c.compare(o, this) == 0; } }
class B1 extends D { public boolean equals(Object o) { return V.two(o, x); } }
class B2 extends D { public boolean equals(Object o) { return V.two(o, this); } }
class B3 extends D { public boolean equals(Object o) { Object q = o; return v.one(q); } }
class B4 extends D { public boolean equals(Object o) { return v.one(o.toString()); } }
class B5 extends D { public boolean equals(Object o) { return V.two(x.toString(), o); } }
class B6 extends D { public boolean equals(Object o) { return v.one(null); } }
class B7 extends D { public boolean equals(Object o) { return V.two(o, o); } }
class B8 extends D { public boolean equals(Object o) { return v != null && v.one(o); } }
class B9 extends D { public boolean equals(Object o) { V q = new V(); return q.one(o); } }
class C1 extends D { public boolean equals(Object o) { return (v == null ? new V() : v).one(o); } }
class C2 extends D { public boolean equals(Object o) { return c.compare(this, o) == 0 && x.equals(o); } }
class C3 extends D { static Object s; public boolean equals(Object o) { return V.two(s, o); } }
class C5 extends D { public boolean equals(Object o) { return V.two((String) x, o); } }
class C6 extends D { public boolean equals(Object o) { return ((V) x).one(o); } }
