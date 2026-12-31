package s;
public class Os {
  int r; int[] in; Os o;
  static int f(int a) { return a; }
  void a(Integer x, Integer y, int n){ for (int i = 0; i < n; i++) { f(i); if (x == y) { r++; } }
    int k = 0; for (int i = 0; i < n; i++) { if (x == y) { r--; } } }
  void b(Integer x, Integer y, int n){ for (int i = 0; i < n; i++) { if (x == y) { r++; } }
    int k = 0; for (int i = 0; i < n; i++) { if (x == y) { r--; } } }
  void c(Integer x, Integer y, int n){ for (int i = 0; i < n; i++) { if (x == y) { r++; } }
    f(3); if (x == y) { r--; } }
  void d(Integer x, Integer y, int n){ for (int i = 0; i < n; i++) { if (x == y) { r++; } }
    f(3); f(4); if (x == y) { r--; } }
  void e(Integer x, Integer y, int n){ for (int i = 0; i < n; i++) { f(1); if (x == y) { r++; } }
    f(3); f(4); if (x == y) { r--; } }
  void g(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { r = 2;
     r = x == y ? 3 : 4; } }
  void h(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { f(4);
     r = x == y ? 3 : 4; } }
  void i(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { f(4); f(5);
     r = x == y ? 3 : 4; } }
  void j(Integer x, Integer y, int n){ if (n > 2) { if (n > 5) r = x == y ? 1 : 2; } else { f(4); 
     r = x == y ? 3 : 4; } }
  void k(Integer x, Integer y, int n){ if (n > 2) { if (n > 5) r = x == y ? 1 : 2; } else { f(4); f(5); 
     r = x == y ? 3 : 4; } }
  void l(Integer x, Integer y, int n){ if (n > 2) { if (n > 5) if (n > 6) r = x == y ? 1 : 2; } else { f(4); 
     r = x == y ? 3 : 4; } }
  void m(Integer x, Integer y, int n){ if (n > 2) { f(1); r = x == y ? 1 : 2; } else { if (n < 0) return;
     if (n < 1) return;  r = x == y ? 3 : 4; } }
  void n(Integer x, Integer y, int n){ if (n > 2) { f(1); r = x == y ? 1 : 2; } else { if (n < 0) return;
     r = x == y ? 3 : 4; } }
  void o(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { r = o.r; 
     r = x == y ? 3 : 4; } }
  void p(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { r = r + 1; 
     r = x == y ? 3 : 4; } }
  void q(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { r = n / 3; 
     r = x == y ? 3 : 4; } }
  void s(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { in = null; 
     r = x == y ? 3 : 4; } }
  void t(Integer x, Integer y, int n){ if (n > 2) { r = x == y ? 1 : 2; } else { n = in.length; 
     r = x == y ? 3 : 4; } }
  void u(Integer x, Integer y, int[] n){ if (n == null) { r = x == y ? 1 : 2; } else { n[0] = 5; 
     r = x == y ? 3 : 4; } }
  void v(Integer x, Integer y, Object n){ if (n == null) { r = x == y ? 1 : 2; } else { String s = (String) n; 
     r = x == y ? 3 : 4; } }
  void w(Integer x, Integer y, Object n){ if (n == null) { r = x == y ? 1 : 2; } else { synchronized (this) { 
     r = x == y ? 3 : 4; } } }
  static int z;
  void aa(Integer x, Integer y, Object n){ if (n == null) { r = x == y ? 1 : 2; } else { z = 5; 
     r = x == y ? 3 : 4; } }
  void ab(Integer x, Integer y, Object n){ if (n == null) { r = x == y ? 1 : 2; } else { Object e = new int[3]; 
     r = x == y ? 3 : 4; } }
}
class Ot {
  int r; int[] in; Ot o;
  static int f(int a) { return a; }
  void a(Integer x, Integer y, int n){ if (n > 2) { f(2); r = x == y ? 1 : 2; } else { f(1);
     r = x == y ? 3 : 4; } }
  void b(Integer x, Integer y, int n){ if (n > 2) { f(2); r = x == y ? 1 : 2; } else { f(1); f(2);
     r = x == y ? 3 : 4; } }
  void c(Integer x, Integer y, int n){ if (n > 2) { r = 2; f(2); r = x == y ? 1 : 2; } else { r = 5; f(1); f(2);
     r = x == y ? 3 : 4; } }
  void d(Integer x, Integer y, int n){ if (n > 2) { r = 2; f(2); if (n > 3) if (n > 4) r = x == y ? 1 : 2; } else { r = 5; f(1); f(2);
     r = x == y ? 3 : 4; } }
  void e(Integer x, Integer y, int n){ if (n > 2) { r = 2; f(2); if (n > 3) r = x == y ? 1 : 2; } else { r = 5; f(1); f(2);
     r = x == y ? 3 : 4; } }
  void g(Integer x, Integer y, int n){ if (n > 2) { if (n > 3) if (n > 4) if (n > 5) r = x == y ? 1 : 2; } else { f(1); 
     r = x == y ? 3 : 4; } }
  void h(Integer x, Integer y, double n){ if (n > 2) { r = x == y ? 1 : 2; } else { n = n / 3; 
     r = x == y ? 3 : 4; } }
  void i(Integer x, Integer y, int n){ try { if (n > 2) { f(2); r = x == y ? 1 : 2; } else { f(1); f(6);
     r = x == y ? 3 : 4; } } catch (RuntimeException e) { r = x == y ? 5 : 6; } }
  void j(Integer x, Integer y, int n){ try { if (n > 2) { f(1); f(4); f(6); } }
     catch (RuntimeException e) { r = x == y ? 5 : 6; } 
     r = x == y ? 5 : 6; }
  void k(Integer x, Integer y, int n){ if (n > 2 || r > 3 || r < 2) { r = x == y ? 5 : 6; }
     else { r = x == y ? 5 : 6; } }
  void l(Integer x, Integer y, int n){ if (n > 2 && r > 3 && r < 2) { r = x == y ? 5 : 6; }
     else { r = x == y ? 5 : 6; } }
}
