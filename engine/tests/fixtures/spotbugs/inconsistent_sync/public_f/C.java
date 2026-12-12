package public_f;
public class C {
  public Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
