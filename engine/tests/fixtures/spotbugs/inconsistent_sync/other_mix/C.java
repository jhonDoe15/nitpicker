package other_mix;
public class C {
  private final Object lock = new Object();
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public Object a2() { synchronized (lock) { return f; } }
  public void b2(Object o) { synchronized (lock) { f = o; } }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
