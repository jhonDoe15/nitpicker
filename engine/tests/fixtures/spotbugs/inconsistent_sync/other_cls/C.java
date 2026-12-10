package other_cls;
public class C {
  Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public synchronized Object a2() { return f; }
}
class D {
  void d(C c, Object o) { c.f = o; }
}
