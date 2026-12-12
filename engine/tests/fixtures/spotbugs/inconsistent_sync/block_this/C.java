package block_this;
public class C {
  private Object f;
  public Object a() { synchronized (this) { return f; } }
  public void b(Object o) { synchronized (this) { f = o; } }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
