package block_other;
public class C {
  private final Object lock = new Object();
  private Object f;
  public Object a() { synchronized (lock) { return f; } }
  public void b(Object o) { synchronized (lock) { f = o; } }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
