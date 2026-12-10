package q_twr;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  synchronized void t() { f = 0; }
  static void use(int x) { }
  void a() throws Exception { try (java.io.StringReader r = new java.io.StringReader("")) { r.read(); } finally { f = 1; } }
}
