package sync_outer_call;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
  private void help(Object o) { f = o; }
  class I { void e(Object o) { synchronized (C.this) { help(o); } } }
}
