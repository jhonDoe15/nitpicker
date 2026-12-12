package priv_chain;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { one(o); }
  private void one(Object o) { two(o); }
  private void two(Object o) { f = o; }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
