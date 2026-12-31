package q;
import p.Odd;
public class Off {
  int m1() { int n = Odd.a.hashCode(); Odd.a = "x"; return n; }
  int m2() { int n = Odd.l.size(); Odd.l = new java.util.ArrayList<>(); return n; }
  int m3() { int n = Odd.l.size() + Odd.a.hashCode(); Odd.l = new java.util.ArrayList<>(); Odd.a = ""; return n; }
}
