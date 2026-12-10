package fin_returns;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  static void use(int x) { }
  synchronized void t() { f = 0; }
  int a(int x) { try { if (x > 1) return 1; if (x > 2) return 2; return 3; } catch (RuntimeException e) { return 4; } finally { f = x; } }
}
