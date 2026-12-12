package own_none;
public class C {
  Object f;
  public Object c() { return f; }
}
class D {
  synchronized Object a(C c) { synchronized (c) { return c.f; } }
  void b(C c, Object o) { synchronized (c) { c.f = o; } }
  void b2(C c, Object o) { synchronized (c) { c.f = o; } }
  void d(C c, Object o) { c.f = o; }
}
