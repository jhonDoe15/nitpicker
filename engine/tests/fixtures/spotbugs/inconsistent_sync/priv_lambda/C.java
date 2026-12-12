package priv_lambda;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public synchronized Runnable e() { return () -> help(); }
  private void help() { f = null; }
}
