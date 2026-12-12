package anon_lambda;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public Object e() { return new Object() { Runnable r() { return () -> { f = null; }; } }; }
}
