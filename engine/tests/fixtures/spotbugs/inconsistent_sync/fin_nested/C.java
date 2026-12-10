package fin_nested;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  static void use(int x) { }
  synchronized void t() { f = 0; }
  synchronized void t2() { f = 0; }
  void a() { try { use(1); } finally { try { use(2); } finally { f = 4; } } }
}
