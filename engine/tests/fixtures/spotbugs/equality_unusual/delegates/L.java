package delegates;
import java.util.*;
class D { String s; Object x, y; Comparator<Object> c; int a; static boolean eq(Object a, Object b) { return a == b; } static boolean three(Object a, Object b, Object c) { return a == b; } }
class A1 extends D { public boolean equals(Object o) { return Objects.equals(x, o) && Objects.equals(y, o); } }
class A2 extends D { public boolean equals(Object o) { return Objects.equals(x, o); } }
class A3 extends D { public boolean equals(Object o) { return x.equals(o) && Objects.equals(y, o); } }
class A4 extends D { public boolean equals(Object o) { return Objects.equals(y, o) && x.equals(o); } }
class A5 extends D { public boolean equals(Object o) { return x.equals(y) && y.equals(x); } }
class A6 extends D { public boolean equals(Object o) { return x.equals(o) && y.equals(x); } }
class A7 extends D { public boolean equals(Object o) { return x.equals(o) && y.equals(o) && s.equals(o); } }
class A8 extends D { public boolean equals(Object o) { return c.compare(x, o) == 0 && c.compare(y, o) == 0; } }
class A9 extends D { public boolean equals(Object o) { return super.equals(o) && x.equals(o); } }
class B1 extends D { public boolean equals(Object o) { return eq(x, o) && eq(y, o); } }
class B2 extends D { public boolean equals(Object o) { return x.equals(o) && s.equalsIgnoreCase("x"); } }
class B3 extends D { public boolean equals(Object o) { return x.equals(o) && c.compare(y, o) == 0; } }
class B4 extends D { public boolean equals(Object o) { x.equals(o); y.equals(o); return a > 1; } }
class B5 extends D { public boolean equals(Object o) { switch (o.toString()) { case "a": return a > 1; case "b": return a > 2; } return x.equals(o); } }
class B6 extends D { public boolean equals(Object o) { switch (o.toString()) { case "a": return a > 1; default: return a > 7; } } }
class B7 extends D { public boolean equals(Object o) { switch (o.toString()) { case "a": return a > 1; case "b": return a > 5; default: return a > 7; } } }
