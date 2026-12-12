package priv_ctor_only;
public class C {
  private Object f;
  public C(Object o) { init(o); }
  private void init(Object o) { f = o; }
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
