package sync_this_alias;
public class C {
  private Object f;
  public Object a() { C me = this; synchronized (me) { return f; } }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
}
