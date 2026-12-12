package pub_from_sync;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { set(o); }
  public void set(Object o) { f = o; }
  public Object c() { return f; }
}
