package q_sync_in_try;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  synchronized void t() { f = 0; }
  static void use(int x) { }
  void a(int x) { try { synchronized (this) { f = x; } } finally { f = 1; } }
}
