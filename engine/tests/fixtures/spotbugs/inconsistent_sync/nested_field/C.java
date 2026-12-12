package nested_field;
public class C {
  static class In {
    private Object f;
    synchronized void b(Object o) { f = o; }
    synchronized Object a2() { return f; }
    synchronized Object a3() { return f; }
    void d(Object o) { f = o; }
  }
  class Inner {
    private Object g;
    synchronized void b(Object o) { g = o; }
    synchronized Object a2() { return g; }
    synchronized Object a3() { return g; }
    void d(Object o) { g = o; }
  }
}
