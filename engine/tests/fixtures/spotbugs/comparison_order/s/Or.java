package s;
import java.util.*;
public class Or {
  static class P {} static final class Q {}
  int r;
  void a(Boolean x, Boolean y, int n){ for (int i = 0; i < n; i++) { if (x == y) { r++; } }
    if (x == y) { r--; } }
  void b(P x, Q y, int n){ for (int i = 0; i < n; i++) { if (x.equals(y)) { r++; } }
    if (x.equals(y)) { r--; } }
  void c(List<P> x, Q y, int n){ for (int i = 0; i < n; i++) { if (x.contains(y)) { r++; } }
    if (x.contains(y)) { r--; } }
  void d(P x, int n){ for (int i = 0; i < n; i++) { if (x.equals(null)) { r++; } }
    if (x.equals(null)) { r--; } }
  void e(List<P> x, int n){ for (int i = 0; i < n; i++) { if (x.containsAll(x)) { r++; } }
    if (x.containsAll(x)) { r--; } }
  void f(List<P> x, int n){ for (int i = 0; i < n; i++) { if (r > 0) { x.removeAll(x); } }
    if (r > 0) { x.removeAll(x); } }
  void g(Integer x, Integer y, int n){ for (int i = 0; i < n; i++) { if (x == y) { r++; } }
    if (x == y) { r--; } }
  void h(P x, Object y, int n){ if (n > 0) { if (x.equals(null)) { r--; }
     } else { r = x.equals(null) ? 1 : 2; } 
    r = x.equals(null) ? 5 : 6; }
  void i(Integer x, Integer y, int n){ if (n > 0) { if (x == y) { r--; }
     } else { r = x == y ? 1 : 2; } 
    r = x == y ? 5 : 6; }
  void j(Integer x, Integer y, int n){ while (n-- > 0) { if (x == y) { r--; continue; }
     r = n; } 
    r = x == y ? 5 : 6; }
  void k(Integer x, Integer y, int n){ do { if (x == y) { r--; continue; }
     r = n; } while (n-- > 0);
    r = x == y ? 5 : 6; }
  void l(Integer x, Integer y, List<P> n){ for (P p : n) { if (x == y) { r--; continue; }
     r = p.hashCode(); }
    r = x == y ? 5 : 6; }
  void m(Integer x, Integer y, int n){ try { r = x == y ? 8 : n / 0;
     } catch (RuntimeException e) { r = x == y ? 1 : 3; }
    r = x == y ? 5 : 6; }
  void n(Integer x, Integer y, int n){ switch (n) { case 1: r = x == y ? 8 : 1; break;
     case 2: r = x == y ? 9 : 1; break;
     default: r = x == y ? 5 : 6; } }
  void o(List<P> x, Q y, int n){ if (n > 0) { x.contains(y);
     } else { x.contains(y); }
    x.contains(y); }
  void p(P x, Q y, int n){ if (n > 0) { x.equals(y);
     } else { x.equals(y); }
    x.equals(y); }
  void q(P x, Q y, int n){ while (n-- > 0) { if (n > 2) { x.equals(y); return; } 
      if (n > 1) { x.equals(y); }
      }
  }
  void s(Integer x, Integer y, int n){ if (n > 1 && r > 2) { r = 2; } else if (x == y) { r = 6; }
      else if (n > 1) { r = x == y ? 1: 4; } else { r = x == y ? 9 : 3; } }
}
