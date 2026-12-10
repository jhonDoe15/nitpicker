package static_read;
public class C {
  private Object f; static Object S;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a() { Object y = f; System.out.println(S); return y; }
}
