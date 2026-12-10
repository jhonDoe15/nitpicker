package p_partial_read;
public class C {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a(Object o) { Object y = f; synchronized (this) { Object z = f; } return y; }
}
