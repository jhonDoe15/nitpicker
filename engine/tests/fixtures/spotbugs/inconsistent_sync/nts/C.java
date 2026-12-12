package nts;
@javax.annotation.concurrent.NotThreadSafe
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
