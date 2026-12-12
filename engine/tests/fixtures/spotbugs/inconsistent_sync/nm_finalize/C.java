package nm_finalize;
public class C implements java.io.Serializable {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public void finalize() { f = null; }
}
