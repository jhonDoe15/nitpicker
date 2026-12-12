package prim_inc;
public class C {
  private int f;
  public synchronized int a() { return f; }
  public synchronized void b() { f++; }
  public int c() { return f; }
  public void d(int o) { f = o; }
}
