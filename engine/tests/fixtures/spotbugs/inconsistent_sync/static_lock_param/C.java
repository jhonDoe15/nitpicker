package static_lock_param;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  static void e(C c) { synchronized (c) { c.f = null; } }
  static void e2(C c) { synchronized (c) { c.f = null; } }
}
