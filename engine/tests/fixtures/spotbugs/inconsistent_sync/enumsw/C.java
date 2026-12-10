package enumsw;
public class C {
  private Object f;
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public synchronized Object a3() { return f; }
  public synchronized Object a4() { return f; }
  public synchronized void b2(Object o) { f = o; }
  public Object a(E e) { Object y = f; switch (e) { case X: return null; default: return y; } }
}
enum E { X, Y }
