package q_catch_throws;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  synchronized void t() { f = 0; }
  static void use(int x) { }
  int a(int x) { try { use(x); return 1; } catch (RuntimeException e) { return 4; } finally { f = x; } }
}
