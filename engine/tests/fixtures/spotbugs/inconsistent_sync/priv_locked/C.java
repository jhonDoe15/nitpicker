package priv_locked;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { set(o); }
  private void set(Object o) { f = o; }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
