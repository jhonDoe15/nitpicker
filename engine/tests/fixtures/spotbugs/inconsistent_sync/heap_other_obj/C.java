package heap_other_obj;
public class C {
  private Object f; Object x;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a(C o) { Object y = f; System.out.println(o.x); return y; }
}
