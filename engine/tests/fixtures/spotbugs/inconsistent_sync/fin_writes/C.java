package fin_writes;
public class C {
  int f;
  synchronized int g1() { return f; }
  synchronized int g2() { return f; }
  synchronized int g3() { return f; }
  synchronized void s(int v) { f = v; }
  static void use(int x) { }
  void a() { try { System.out.print(1); } finally { f = 1; } }
  void b() { try { System.out.print(1); } finally { f = 1; } }
  void c() { try { System.out.print(1); } finally { f = 1; } }
}
