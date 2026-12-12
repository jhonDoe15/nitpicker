package fin_labeled;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  static void use(int x) { }
  synchronized void t() { f = 0; }
  void a(int[][] xs) { outer: for (int[] row : xs) { for (int x : row) { try { if (x > 0) continue outer; if (x < 0) break; } finally { f = x; } } } }
}
