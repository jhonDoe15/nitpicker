package fin_locked;
public class C {
  int f;
  synchronized void a() { try { System.out.print(1); } finally { f++; } }
  synchronized int r() { return f; }
  void w() { f = 1; }
}
