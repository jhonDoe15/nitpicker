package lambda;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Runnable c() { return () -> System.out.println(f); }
  public synchronized Runnable d(Object o) { return () -> { f = o; }; }
}
