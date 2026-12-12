package two_fields;
public class C {
  private Object f;
  private Object g;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; g = o; }
  public synchronized Object a2() { return g; }
  public Object c() { return f; }
  public void d(Object o) { f = o; g = o; }
}
