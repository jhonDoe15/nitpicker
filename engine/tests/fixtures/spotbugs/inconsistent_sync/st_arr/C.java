package st_arr;
public class C {
  private Object f; static int[] S = new int[1];
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized void b2(Object o) { f = o; }
  public Object a() { Object y = f; System.out.println(S[0]); return y; }
}
