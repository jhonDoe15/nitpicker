package sync_partial;
public class C {
  private Object f;
  public Object a(Object o) { Object y = f; synchronized (this) { f = o; } return y; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
}
