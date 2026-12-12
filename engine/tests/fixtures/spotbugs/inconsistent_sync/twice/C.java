package twice;
public class C {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized Object a5() { return f; }
  public synchronized void b2(Object o) { f = o; }
  public Object a() { Object y = f; Object z = f; return y == z ? y : z; }
}
