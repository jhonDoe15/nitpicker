package array_len;
public class C {
  private Object f; private int[] arr = new int[2];
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public Object a() { Object y = f; System.out.println(arr.length); return y; }
}
