package r_other_block;
public class C {
  private final Object lock = new Object();
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a() { Object y = f; synchronized (lock) { System.out.println(); } return y; }
}
