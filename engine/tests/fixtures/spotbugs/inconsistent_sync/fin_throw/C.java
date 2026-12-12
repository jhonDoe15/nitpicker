package fin_throw;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  static void use(int x) { }
  void a() { try { throw new IllegalStateException(); } finally { f = 1; } }
}
