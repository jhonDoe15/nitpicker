package p;
import java.util.*;
class A { String s, t;
 String f1 = s.toLowerCase();
 boolean f2 = s.equals("a");
 A() { }
 A(int i) { s.equals("a"); }
}
class B { static String s;
 static String f1 = s.toLowerCase();
 static { s.equals("a"); }
 boolean x = s.equals("a");
}
class C { String s;
 C() { s.equals("a"); }
 C(int i) { this(); s.toLowerCase(); }
 String f1 = s.toUpperCase();
}
enum D { X("a"); final String v; D(String x) { v = x.toLowerCase(); } boolean m(String x) { return v.equals(x.toLowerCase()); } }
record E(String a) { E { a = a.toLowerCase(); a.equals("b"); } }
interface F { default boolean m(String x) { return x.toLowerCase().equals("a"); } static boolean n(String x) { return x.equalsIgnoreCase("a"); } }
class G { String s; void m() { new Object() { boolean q() { return s.toLowerCase().equals("a"); } }; s.toLowerCase(); }
 int n(String x) { switch (x.toLowerCase()) { case "a" -> { return 1; } default -> { return 2; } } }
 void o(String x) { assert x.toLowerCase().equals("a"); }
 void p(StringBuilder b, String x) { x.toLowerCase(); b.indexOf("a"); }
 boolean q(Object o) { return o instanceof String x && x.toUpperCase().equals("A"); }
 void r(String x) { Optional.of(x).map(String::toLowerCase).filter("a"::equals); x.equals("a"); }
 void s(String x) { x.toLowerCase(); x.toUpperCase(); x.equals("a"); }
 void u(String x) { x.toLowerCase(); int n = switch (x) { case "a" -> 1; default -> 2; }; }
 int y(Object x) { switch (x) { case String z -> { return 1; } default -> { return ((String) x).toLowerCase().length(); } } }
 void z(CharSequence x) { x.toString().toLowerCase(); x.equals("a"); x.toString().indexOf('a'); }
}
