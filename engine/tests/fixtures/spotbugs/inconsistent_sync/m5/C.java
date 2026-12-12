package m5;
public class C {
  private Object f; private Object g;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized void b2(Object o) { f = o; }
  public Runnable a() { Object y = f; return () -> System.out.println(g); }
}
