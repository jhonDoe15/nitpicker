package p;
public class Own { public static Object a; public static String s; public static java.util.List<String> l; int n; Object h;
 int m1() { int n = a.hashCode(); a = "x"; return n; }
 int m2() { int n = s.length(); s = "x"; return n; }
 int m3() { int n = s.length(); a = "x"; s = "x"; return n; }
 int m4() { int n = Odd.a.hashCode(); Odd.a = "x"; return n; }
 int m5() { int n = Odd.l.size(); Odd.l = new java.util.ArrayList<>(); return n; }
 int m6() { int n = s.length() + s.length(); s = "x"; return n; }
 int m7() { int n = 1; n += a.hashCode() + s.length(); a = "x"; s = "x"; return n; }
 int m8() { int n = 1; n += s.length(); s = "x"; return n; }
 int m9() { h = a; s.length(); a = "x"; s = "x"; return n; }
 void w() { a.hashCode(); a = "x"; }
 void w2() { l.size(); l = null; }
 void w3() { l.size(); l = new java.util.ArrayList<>(); }
 void w4() { if (a != null) a = "x"; }
 void w5() { if (a != null) { a.hashCode(); a = "x"; } }
 void w6() { Object b = a; b.hashCode(); a = "x"; }
}
