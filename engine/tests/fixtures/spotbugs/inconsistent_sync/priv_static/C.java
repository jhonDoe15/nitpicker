package priv_static;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { help(this, o); }
  private static void help(C c, Object o) { c.f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
}
