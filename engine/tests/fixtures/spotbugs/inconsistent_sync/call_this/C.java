package call_this;
public class C {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  private void h() {}
  public Object a() { Object y = f; h(); return y; }
}
