package anon_run_unsync;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public Runnable e() { return new Runnable() { public void run() { f = null; } }; }
}
