package priv_unlocked;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized Object a2() { return f; }
  public synchronized void b(Object o) { f = o; }
  public void d(Object o) { set(o); }
  private void set(Object o) { f = o; }
}
