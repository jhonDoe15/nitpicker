package q;
import p.Odd;
public class Kid extends Odd {
  int m1() { int n = Odd.a.hashCode(); Odd.a = "x"; return n; }
  int m2() { int n = Odd.l.size(); Odd.l = new java.util.ArrayList<>(); return n; }
  int m3() { int n = a.hashCode(); a = "x"; return n; }
  int m4() { int n = p.Own.a.hashCode(); p.Own.a = "x"; return n; }
}
