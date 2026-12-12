package nm_main;
public class C implements java.io.Serializable {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public static void main(String[] a) { C c = new C(); c.f = a; System.out.println(c); }
}
