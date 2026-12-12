package call_other_obj;
public class C {
  private Object f;
  public synchronized Object a() { return f; }
  public synchronized void b(C other, Object o) { other.help(o); }
  private void help(Object o) { f = o; }
  public synchronized Object a2() { return f; }
  public void d(Object o) { f = o; }
}
