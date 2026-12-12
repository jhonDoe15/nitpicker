package p_partial_small;
public class C {
  private Object f;
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a(Object o) { Object y = f; synchronized (this) { f = o; } return y; }
}
