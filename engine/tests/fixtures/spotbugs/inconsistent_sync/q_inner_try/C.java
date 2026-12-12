package q_inner_try;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  synchronized void t() { f = 0; }
  static void use(int x) { }
  int a(int x) { try { try { if (x > 0) return 1; } finally { use(2); } use(3); } finally { f = x; } return 0; }
}
