package q_switch_break;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  synchronized void t() { f = 0; }
  static void use(int x) { }
  void a(int x) { switch (x) { case 1: try { use(x); break; } finally { f = x; } default: use(0); } }
}
