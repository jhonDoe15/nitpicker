package inner;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  class I { Object c() { return f; } void d(Object o) { f = o; } }
}
