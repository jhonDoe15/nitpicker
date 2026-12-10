package nm_writeObject;
public class C implements java.io.Serializable {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  public void writeObject(java.io.ObjectOutputStream s) { Object y = f; }
}
