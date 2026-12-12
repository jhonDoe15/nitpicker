package locked_other;
public class C {
  private Object f; private Object g;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized void e(Object o) { g = o; }
  public Object a() { Object y = f; synchronized (this) { System.out.println(g); } return y; }
}
