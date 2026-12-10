package ctor;
public class C {
  private Object f;
  public C(Object o) { f = o; f = o; f = o; Object y = f; }
  public synchronized Object a() { return f; }
  public synchronized void b(Object o) { f = o; }
  public Object c() { return f; }
  public void d(Object o) { f = o; }
}
