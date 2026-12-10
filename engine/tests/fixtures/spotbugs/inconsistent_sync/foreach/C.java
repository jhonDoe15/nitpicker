package foreach;
public class C {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized void b2(Object o) { f = o; }
  public Object a(int[] t) { Object y = f; for (int x : t) System.out.println(x); return y; }
}

