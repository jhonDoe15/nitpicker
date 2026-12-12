package r_nongetter;
public class C {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public void a() { Object y = f; System.out.println(y); }
}
