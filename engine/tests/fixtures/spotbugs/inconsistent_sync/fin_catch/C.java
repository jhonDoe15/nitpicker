package fin_catch;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  static void use(int x) { }
  void a() { try { use(1); } catch (RuntimeException e) { use(3); } finally { f = 2; } }
  void b() { f = 3; }
}
