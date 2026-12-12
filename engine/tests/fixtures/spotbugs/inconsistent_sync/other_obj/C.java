package other_obj;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized void e(C other) { Object x = other.f; other.f = x; }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
