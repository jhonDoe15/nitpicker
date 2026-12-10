package final_nonconst;
public class C {
  private Object f; private final Object k = new Object();
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a() { Object y = f; System.out.println(k); return y; }
}
