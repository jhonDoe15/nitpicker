package priv_uncalled;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized Object a2() { return f; }
  public synchronized void b(Object o) { f = o; }
  private void set(Object o) { f = o; }
}
