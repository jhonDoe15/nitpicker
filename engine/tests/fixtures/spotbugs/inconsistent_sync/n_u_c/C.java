package n_u_c;
public class C {
  private Object f; private Object g;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized void b2(Object o) { f = o; }
  public Object u() { return f; }
  public Object c() { Object y = f; System.out.println(g); return y; }
}
