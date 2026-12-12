package h_ctor_sync;
public class C {
  private Object f;
  public C() { help(); }
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public synchronized void e() { help(); }
  private void help() { f = null; }
}
