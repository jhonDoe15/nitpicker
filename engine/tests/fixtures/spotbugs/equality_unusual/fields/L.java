package fields;
import java.net.URL;
class D { URL u; String s; Object x; java.util.List<String> l; D d; int a; }
class A1 extends D { public boolean equals(Object o) { return u.equals(o) || s.equals(o); } }
class A2 extends D { public boolean equals(Object o) { return u.equals(o); } }
class A3 extends D { public boolean equals(Object o) { return s.equals(o); } }
class A4 extends D { public boolean equals(Object o) { return s.equals(o) || x.equals(o); } }
class A5 extends D { public boolean equals(Object o) { return x.equals(o); } }
class A6 extends D { public boolean equals(Object o) { return l.equals(o); } }
class A7 extends D { public boolean equals(Object o) { return d.equals(o); } }
class A8 extends D { public boolean equals(Object o) { return x.equals(o) && a > 1; } }
class A9 extends D { public boolean equals(Object o) { if (o == null) return false; return s.equals(o); } }
class B1 extends D { public boolean equals(Object o) { return s.equals(o.toString()); } }
class B2 extends D { public boolean equals(Object o) { return x.equals(o.toString()); } }
class B3 extends D { public boolean equals(Object o) { return u.equals(x) && a > 1; } }
class B4 extends D { public boolean equals(Object o) { return u.equals(o) && s.equals(o); } }
