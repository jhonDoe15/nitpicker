package inner_outer_this;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  class I { void e() { synchronized (C.this) { f = null; } } }
}
