package q_read_nothrow;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  synchronized void t() { f = 0; }
  static void use(int x) { }
  int a(int x) { try { x++; } finally { use(f); } return x; }
}
