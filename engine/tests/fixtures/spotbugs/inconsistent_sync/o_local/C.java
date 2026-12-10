package o_local;
public class C {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a() { Object l = new Object(); Object y = f; synchronized (l) { System.out.println(); } return y; }
}
