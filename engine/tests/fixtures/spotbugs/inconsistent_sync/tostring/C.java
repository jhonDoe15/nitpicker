package tostring;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public String toString() { return "" + f; }
  public void d(Object o) { f = o; }
}
