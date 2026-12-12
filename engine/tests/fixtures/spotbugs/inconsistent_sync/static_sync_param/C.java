package static_sync_param;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  static synchronized void e(C c) { c.f = null; }
}
