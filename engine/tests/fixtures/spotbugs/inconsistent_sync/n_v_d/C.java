package n_v_d;
public class C {
  private Object f; private Object g;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized void b2(Object o) { f = o; }
  public Object c() { return f; }
  public Object v() { Object y = f; System.out.println(g); return y; }
}
