package inherited;
public class C extends B {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a() { Object y = f; System.out.println(g); return y; }
}
