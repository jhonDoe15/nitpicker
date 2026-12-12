package ctor_only;
public class C {
  private Object f;
  public C(Object o) { f = o; }
  public synchronized Object a() { return f; }
  public synchronized Object a2() { return f; }
  public Object c() { return f; }
}
