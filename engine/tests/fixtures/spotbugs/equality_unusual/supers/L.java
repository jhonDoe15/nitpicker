package supers;
import java.util.*;
class D { String s; Object x, y; List<String> l, k; Comparator<Object> c; int a; }
class A1 extends D { public boolean equals(Object o) { return super.equals(o) && x.equals(o) && y.equals(o); } }
class A2 extends D { public boolean equals(Object o) { return l.equals(o) && x.equals(o); } }
class A3 extends D { public boolean equals(Object o) { return l.equals(o) && k.equals(o); } }
class A4 extends D { public boolean equals(Object o) { return l.equals(o) && x.equals(o) && y.equals(o); } }
class A5 extends D { public boolean equals(Object o) { return c.compare(x, o) == 0 && x.equals(o) && y.equals(o); } }
class A6 extends D { public boolean equals(Object o) { return super.equals(o) && super.equals(x); } }
class A7 extends D { public boolean equals(Object o) { return super.equals(o) && l.equals(o); } }
class A8 extends D { public boolean equals(Object o) { return l.equals(o) && c.compare(x, o) == 0; } }
class A9 extends D { public boolean equals(Object o) { return super.equals(o) && Objects.equals(x, o) && Objects.equals(x, y); } }
class B1 extends D { public boolean equals(Object o) { return l.equals(o) && Objects.equals(x, o); } }
class B2 extends D { public boolean equals(Object o) { return super.equals(o) && super.equals(x) && x.equals(o); } }
class B3 extends D { public boolean equals(Object o) { return super.equals(o) && super.equals(x) && l.equals(o); } }
class B4 extends D { public boolean equals(Object o) { return super.equals(o) && Objects.equals(x, o); } }
class B5 extends D { public boolean equals(Object o) { return c.compare(x, o) == 0; } }
class B6 extends D { public boolean equals(Object o) { return c.compare(x, o) == 0 && c.compare(x, y) == 0 && x.equals(o); } }
