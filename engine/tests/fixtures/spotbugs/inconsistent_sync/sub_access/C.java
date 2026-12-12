package sub_access;
public class C {
  protected Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
}
class D extends C {
  public void d(Object o) { f = o; }
}
