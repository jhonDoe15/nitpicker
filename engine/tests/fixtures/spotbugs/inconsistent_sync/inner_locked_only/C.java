package inner_locked_only;
public class C {
  Object f;
  public void d(Object o) { f = o; }
  class I {
    void a() { synchronized (C.this) { f = null; } }
    Object b() { synchronized (C.this) { return f; } }
    Object b2() { synchronized (C.this) { return f; } }
  }
}
